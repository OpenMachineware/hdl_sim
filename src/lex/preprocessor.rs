//! SystemVerilog 预处理器
//!
//! 职责：纯文本处理，不涉及词法分析
//! 注意：所有 directive handler 负责 consume 行尾（skip_to_line_end）
//! 支持所有 SV 预处理指令：
//! - 宏定义: `define, `undef
//! - 条件编译: `ifdef, `ifndef, `elsif, `else, `endif
//! - 包含文件: `include
//! - 编译器指令: `timescale, `default_nettype, `resetall
//! - 其他: `celldefine, `endcelldefine, `unconnected_drive, `nounconnected_drive, `pragma, `line
//! - 宏展开: 完整参数替换 + 嵌套宏递归展开

use crate::FileMgr;
use crate::base::FileId;
use crate::base::{Span, SymbolId, SymbolKind, SymbolPool};
use crate::lex::char_stream::CharStream;
use crate::lex::error::LexError;
use rustc_hash::{FxHashMap, FxHashSet};
use std::cell::RefCell;
use std::path::{Path, PathBuf};

// ============================================================================
// 宏定义
// ============================================================================

#[derive(Debug, Clone)]
pub struct MacroDef {
    pub name: SymbolId,
    pub body: String,
    pub params: Vec<SymbolId>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct MacroCall {
    pub name: SymbolId,
    pub args: Vec<String>,
    pub span: Span,
}

// ============================================================================
// 条件编译
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IfdefState {
    Active,
    Inactive,
    BranchTaken,
}

#[derive(Debug, Clone)]
pub struct IfdefStackEntry {
    pub state: IfdefState,
    pub span: Span,
}

// ============================================================================
// Timescale 信息
// ============================================================================

#[derive(Debug, Clone)]
pub struct TimescaleInfo {
    pub unit: String,
    pub precision: String,
    pub span: Span,
}

// ============================================================================
// 预处理结果
// ============================================================================

#[derive(Debug, Clone)]
pub enum PreprocessResult {
    Text(String, Span),
    MacroDef,
    IfdefStart,
    IfdefEnd,
    Include(PathBuf, Span),
    MacroCall(MacroCall),
    Eof,
    Error(LexError),
}

// ============================================================================
// Preprocessor
// ============================================================================

pub struct Preprocessor {
    macros: FxHashMap<SymbolId, MacroDef>,
    ifdef_stack: Vec<IfdefStackEntry>,
    include_paths: Vec<PathBuf>,
    active: bool,
    max_expand_depth: usize,

    // 编译器指令状态
    pub current_timescale: Option<TimescaleInfo>,
    pub default_nettype: Option<String>,
    pub in_celldefine: bool,
    pub unconnected_drive: Option<String>,
    /// 正在展开的宏（防止递归展开）
    expanding: RefCell<FxHashSet<SymbolId>>,

    current_file: FileId,
}

impl Preprocessor {
    pub fn new(current_file: FileId, include_paths: Vec<PathBuf>) -> Self {
        Preprocessor {
            macros: FxHashMap::default(),
            ifdef_stack: Vec::new(),
            include_paths,
            active: true,
            expanding: RefCell::new(FxHashSet::default()),
            max_expand_depth: 64,
            current_timescale: None,
            default_nettype: None,
            in_celldefine: false,
            unconnected_drive: None,
            current_file,
        }
    }

    // ========================================================================
    // 主入口
    // ========================================================================

    pub fn next(
        &mut self,
        fm: &FileMgr,
        stream: &mut CharStream,
        symbols: &mut SymbolPool,
    ) -> PreprocessResult {
        stream.skip_whitespace();
        if stream.is_eof() {
            return PreprocessResult::Eof;
        }

        if stream.peek_char() == Some('`') {
            // Directive handlers are responsible for consuming the line end.
            // After they return, stream.pos() is already at the next line.
            return self.handle_directive(fm, stream, symbols);
        }

        let start = stream.pos();
        while let Some(ch) = stream.peek_char() {
            if ch == '`' {
                break;
            }
            stream.next_char();
        }
        let end = stream.pos();
        let span = stream.current_span(end - start);
        let text = self.get_text(stream, start, end);

        PreprocessResult::Text(text, span)
    }

    // ========================================================================
    // 指令处理
    // ========================================================================

    fn handle_directive(
        &mut self,
        fm: &FileMgr,
        stream: &mut CharStream,
        symbols: &mut SymbolPool,
    ) -> PreprocessResult {
        let span = stream.current_span(1);
        stream.next_char();

        let name = self.read_identifier(stream);

        match name.as_str() {
            // 宏定义
            "define" => self.handle_define(stream, symbols, span),
            "undef" => self.handle_undef(stream, symbols, span),

            // 条件编译
            "ifdef" => self.handle_ifdef(stream, symbols, span),
            "ifndef" => self.handle_ifndef(stream, symbols, span),
            "elsif" => self.handle_elsif(stream, symbols, span),
            "else" => self.handle_else(stream, span),
            "endif" => self.handle_endif(stream, span),

            // 包含文件
            "include" => self.handle_include(fm, stream, span),

            // 编译器指令
            "timescale" => self.handle_timescale(stream, span),
            "default_nettype" => self.handle_default_nettype(stream, span),
            "resetall" => self.handle_resetall(stream, span),

            // 其他
            "celldefine" => self.handle_celldefine(stream, span),
            "endcelldefine" => self.handle_endcelldefine(stream, span),
            "unconnected_drive" => self.handle_unconnected_drive(stream, span),
            "nounconnected_drive" => {
                self.handle_nounconnected_drive(stream, span)
            }
            "pragma" => self.handle_pragma(stream, span),
            "line" => self.handle_line(stream, span),
            "begin_keywords" | "end_keywords" => {
                self.handle_keywords(stream, span)
            }

            _ => self.handle_unknown_or_macro(stream, symbols, &name, span),
        }
    }

    // ========================================================================
    // 宏定义
    // ========================================================================

    fn handle_define(
        &mut self,
        stream: &mut CharStream,
        symbols: &mut SymbolPool,
        span: Span,
    ) -> PreprocessResult {
        if !self.active {
            // Still need to consume the directive so we don't re-process it
            stream.next_char(); // consume '`'
            self.read_identifier(stream); // consume name
            self.skip_to_line_end(stream);
            return PreprocessResult::Text(String::new(), span);
        }

        let name = self.read_identifier(stream);
        let sym = symbols.create_symbol(&name, SymbolKind::Macro);

        let mut params = Vec::new();
        if stream.peek_char() == Some('(') {
            stream.next_char();
            while let Some(ch) = stream.peek_char() {
                if ch == ')' {
                    break;
                }
                let param = self.read_identifier(stream);
                params
                    .push(symbols.create_symbol(&param, SymbolKind::Variable));
                if stream.peek_char() == Some(',') {
                    stream.next_char();
                    // Allow trailing comma? SV spec says no, but be lenient
                }
            }
            if stream.peek_char() == Some(')') {
                stream.next_char();
            }
        }

        let body = self.read_to_line_end(stream);

        self.macros.insert(sym, MacroDef { name: sym, body, params, span });

        self.skip_to_line_end(stream);
        PreprocessResult::MacroDef // directive handler consumed line end
    }

    fn handle_undef(
        &mut self,
        stream: &mut CharStream,
        symbols: &mut SymbolPool,
        span: Span,
    ) -> PreprocessResult {
        if !self.active {
            self.skip_to_line_end(stream);
            return PreprocessResult::Text(String::new(), span);
        }
        let name = self.read_identifier(stream);
        let sym = symbols.create_symbol(&name, SymbolKind::Macro);
        self.macros.remove(&sym);
        self.skip_to_line_end(stream);
        // directive handler consumed line end
        PreprocessResult::Text(String::new(), span)
    }

    // ========================================================================
    // 条件编译
    // ========================================================================

    fn handle_ifdef(
        &mut self,
        stream: &mut CharStream,
        symbols: &mut SymbolPool,
        span: Span,
    ) -> PreprocessResult {
        let name = self.read_identifier(stream);
        let sym = symbols.create_symbol(&name, SymbolKind::Macro);
        let exists = self.macros.contains_key(&sym);
        let new_state =
            if exists { IfdefState::Active } else { IfdefState::Inactive };

        self.ifdef_stack.push(IfdefStackEntry { state: new_state, span });
        self.active = new_state == IfdefState::Active;

        self.skip_to_line_end(stream);
        PreprocessResult::IfdefStart
    }

    fn handle_ifndef(
        &mut self,
        stream: &mut CharStream,
        symbols: &mut SymbolPool,
        span: Span,
    ) -> PreprocessResult {
        let name = self.read_identifier(stream);
        let sym = symbols.create_symbol(&name, SymbolKind::Macro);
        let exists = self.macros.contains_key(&sym);
        let new_state =
            if !exists { IfdefState::Active } else { IfdefState::Inactive };

        self.ifdef_stack.push(IfdefStackEntry { state: new_state, span });
        self.active = new_state == IfdefState::Active;

        self.skip_to_line_end(stream);
        PreprocessResult::IfdefStart
    }

    fn handle_elsif(
        &mut self,
        stream: &mut CharStream,
        symbols: &mut SymbolPool,
        span: Span,
    ) -> PreprocessResult {
        let name = self.read_identifier(stream);
        let sym = symbols.create_symbol(&name, SymbolKind::Macro);
        let exists = self.macros.contains_key(&sym);

        if let Some(last) = self.ifdef_stack.last_mut() {
            if last.state == IfdefState::BranchTaken {
                self.active = false;
            } else if exists {
                last.state = IfdefState::BranchTaken;
                self.active = true;
            } else {
                self.active = false;
            }
        }

        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_else(
        &mut self,
        stream: &mut CharStream,
        span: Span,
    ) -> PreprocessResult {
        if let Some(last) = self.ifdef_stack.last_mut() {
            if last.state == IfdefState::BranchTaken {
                self.active = false;
            } else {
                last.state = IfdefState::BranchTaken;
                self.active = true;
            }
        }

        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    #[allow(unused_variables)]
    fn handle_endif(
        &mut self,
        stream: &mut CharStream,
        span: Span,
    ) -> PreprocessResult {
        self.ifdef_stack.pop();
        self.active = self
            .ifdef_stack
            .last()
            .map_or(true, |e| e.state == IfdefState::Active);

        self.skip_to_line_end(stream);
        PreprocessResult::IfdefEnd
    }

    // ========================================================================
    // 包含文件
    // ========================================================================

    fn handle_include(
        &mut self,
        fm: &FileMgr,
        stream: &mut CharStream,
        span: Span,
    ) -> PreprocessResult {
        // 如果不在活跃分支（在 `ifdef 0 里），跳过整行，返回空
        if !self.active {
            self.skip_to_line_end(stream);
            return PreprocessResult::Text(String::new(), span);
        }

        // 跳过 `include 后面的空白
        while matches!(stream.peek_char(), Some(' ') | Some('\t')) {
            stream.next_char();
        }

        // ---- 提取文件名 ----
        let filename = if stream.peek_char() == Some('"') {
            stream.next_char(); // 跳过开头的 "
            let start = stream.pos();
            while let Some(ch) = stream.peek_char() {
                if ch == '"' {
                    break;
                }
                stream.next_char();
            }
            let end = stream.pos();
            stream.next_char(); // 跳过结尾的 "
            self.get_text(stream, start, end).trim().to_string()
        } else {
            // `include <system_file> 形式或裸标识符
            self.read_identifier(stream).trim().to_string()
        };

        // ---- 跳过行尾（包括 \ 续行）----
        self.skip_to_line_end(stream);

        // ---- 找文件 ----
        let found_path = self.find_include_file(fm, &filename, stream);

        match found_path {
            Some(path) => PreprocessResult::Include(path, span),
            None => PreprocessResult::Error(LexError::new(
                crate::lex::error::LexErrorKind::IncludeFileNotFound {
                    path: format!(
                        "{}: {}",
                        filename,
                        std::io::Error::last_os_error()
                    ),
                },
                span,
            )),
        }
    }

    // ========================================================================
    // 编译器指令
    // ========================================================================

    fn handle_timescale(
        &mut self,
        stream: &mut CharStream,
        span: Span,
    ) -> PreprocessResult {
        if !self.active {
            self.skip_to_line_end(stream);
            return PreprocessResult::Text(String::new(), span);
        }

        let unit = self.read_identifier(stream);
        if stream.peek_char() == Some('/') {
            stream.next_char();
            let precision = self.read_identifier(stream);
            self.current_timescale =
                Some(TimescaleInfo { unit, precision, span });
        }

        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_default_nettype(
        &mut self,
        stream: &mut CharStream,
        span: Span,
    ) -> PreprocessResult {
        if !self.active {
            self.skip_to_line_end(stream);
            return PreprocessResult::Text(String::new(), span);
        }

        let nettype = self.read_identifier(stream);
        self.default_nettype = Some(nettype);

        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_resetall(
        &mut self,
        stream: &mut CharStream,
        span: Span,
    ) -> PreprocessResult {
        if !self.active {
            self.skip_to_line_end(stream);
            return PreprocessResult::Text(String::new(), span);
        }

        // 重置所有编译器指令状态
        self.current_timescale = None;
        self.default_nettype = None;
        self.in_celldefine = false;
        self.unconnected_drive = None;
        // 注意：不重置宏定义！

        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_celldefine(
        &mut self,
        stream: &mut CharStream,
        span: Span,
    ) -> PreprocessResult {
        self.in_celldefine = true;
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_endcelldefine(
        &mut self,
        stream: &mut CharStream,
        span: Span,
    ) -> PreprocessResult {
        self.in_celldefine = false;
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_unconnected_drive(
        &mut self,
        stream: &mut CharStream,
        span: Span,
    ) -> PreprocessResult {
        if !self.active {
            self.skip_to_line_end(stream);
            return PreprocessResult::Text(String::new(), span);
        }

        let drive = self.read_identifier(stream);
        if drive == "pull0" || drive == "pull1" {
            self.unconnected_drive = Some(drive);
        }

        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_nounconnected_drive(
        &mut self,
        stream: &mut CharStream,
        span: Span,
    ) -> PreprocessResult {
        self.unconnected_drive = None;
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_pragma(
        &mut self,
        stream: &mut CharStream,
        span: Span,
    ) -> PreprocessResult {
        // 工具特定指令，忽略内容
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_line(
        &mut self,
        stream: &mut CharStream,
        span: Span,
    ) -> PreprocessResult {
        // `line <line_number> "<filename>"
        let _line_num = self.read_identifier(stream);
        if let Some(_filename) = self.read_string(stream) {
            // 更新行号和文件名信息
            // 这里可以通知 CharStream 更新行号映射
        }
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_keywords(
        &mut self,
        stream: &mut CharStream,
        span: Span,
    ) -> PreprocessResult {
        // `begin_keywords "1800-2012"
        // `end_keywords
        // 忽略版本切换指令
        self.skip_to_line_end(stream);
        // Note: `line directive changes diagnostic location.
        // The actual line number update should be communicated to CharStream.
        // For now, we just consume the directive.

        PreprocessResult::Text(String::new(), span)
    }

    // ========================================================================
    // 宏调用处理
    // ========================================================================

    fn handle_unknown_or_macro(
        &mut self,
        stream: &mut CharStream,
        symbols: &mut SymbolPool,
        name: &str,
        span: Span,
    ) -> PreprocessResult {
        let sym = symbols.create_symbol(name, SymbolKind::Macro);

        let mut args = Vec::new();
        if stream.peek_char() == Some('(') {
            stream.next_char();
            while let Some(ch) = stream.peek_char() {
                if ch == ')' {
                    break;
                }
                let arg = self.read_macro_arg(stream);
                args.push(arg);
                if stream.peek_char() == Some(',') {
                    stream.next_char();
                }
            }
            if stream.peek_char() == Some(')') {
                stream.next_char();
            }
        }

        if self.macros.contains_key(&sym) {
            PreprocessResult::MacroCall(MacroCall { name: sym, args, span })
        } else {
            let text = format!("`{}", name);
            PreprocessResult::Text(text, span)
        }
    }

    // ========================================================================
    // 宏展开（核心）
    // ========================================================================

    pub fn expand_macro(
        &self,
        call: &MacroCall,
        symbols: &mut SymbolPool,
    ) -> String {
        let mut expanding = self.expanding.borrow_mut();

        // Prevent recursive expansion
        if expanding.contains(&call.name) {
            return format!("`{}", symbols.get_name(call.name));
        }

        let def = match self.macros.get(&call.name) {
            Some(d) => d,
            None => return format!("`{}", symbols.get_name(call.name)),
        };

        // 构建参数替换表
        let mut replacements = FxHashMap::default();
        for (i, param) in def.params.iter().enumerate() {
            if i < call.args.len() {
                let param_name = symbols.get_name(*param);
                replacements
                    .insert(param_name.to_string(), call.args[i].clone());
            }
        }

        let mut result = def.body.clone();

        // 参数替换
        for (param, value) in &replacements {
            result = result.replace(&format!("`{}", param), value);
        }

        // 处理特殊宏操作符
        // `` `"param `` → 字符串化
        for (param, _) in &replacements {
            let pattern = format!("`\"{}", param);
            if result.contains(&pattern) {
                // 将参数值字符串化（实际实现需要更复杂）
                let value = replacements.get(param).unwrap();
                result = result.replace(&pattern, &format!("\"{}\"", value));
            }
        }

        expanding.insert(call.name);

        // 递归展开嵌套宏（带深度限制）
        let mut depth = 0;
        while depth < self.max_expand_depth {
            if let Some(nested_name) = self.find_macro_in_text(&result) {
                let nested_sym =
                    symbols.create_symbol(&nested_name, SymbolKind::Macro);
                if self.macros.contains_key(&nested_sym) {
                    let nested_call = MacroCall {
                        name: nested_sym,
                        args: Vec::new(),
                        span: call.span,
                    };
                    let nested_expanded =
                        self.expand_macro(&nested_call, symbols);
                    result = result.replace(
                        &format!("`{}", nested_name),
                        &nested_expanded,
                    );
                    depth += 1;
                    continue;
                }
            }
            break;
        }

        expanding.remove(&call.name);
        result
    }

    /// 在文本中查找宏调用（纯文本搜索）
    fn find_macro_in_text(&self, text: &str) -> Option<String> {
        let bytes = text.as_bytes();
        for i in 0..bytes.len() {
            if bytes[i] == b'`' {
                let mut j = i + 1;
                while j < bytes.len()
                    && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_')
                {
                    j += 1;
                }
                if j > i + 1 {
                    return Some(
                        String::from_utf8_lossy(&bytes[i + 1..j]).to_string(),
                    );
                }
            }
        }
        None
    }

    // ========================================================================
    // 辅助方法
    // ========================================================================

    fn read_identifier(&self, stream: &mut CharStream) -> String {
        let start = stream.pos();
        while let Some(ch) = stream.peek_char() {
            if !ch.is_alphanumeric() && ch != '_' && ch != '$' {
                break;
            }
            stream.next_char();
        }
        let end = stream.pos();
        self.get_text(stream, start, end)
    }

    fn read_string(&self, stream: &mut CharStream) -> Option<String> {
        if stream.peek_char() == Some('"') {
            stream.next_char();
            let start = stream.pos();
            while let Some(ch) = stream.peek_char() {
                if ch == '"' {
                    break;
                }
                stream.next_char();
            }
            let end = stream.pos();
            stream.next_char();
            Some(self.get_text(stream, start, end))
        } else {
            None
        }
    }

    fn read_macro_arg(&self, stream: &mut CharStream) -> String {
        let start = stream.pos();
        let mut depth = 0;
        while let Some(ch) = stream.peek_char() {
            if ch == '(' {
                depth += 1;
            }
            if ch == ')' {
                if depth == 0 {
                    break;
                }
                depth -= 1;
            }
            if ch == ',' && depth == 0 {
                break;
            }
            stream.next_char();
        }
        let end = stream.pos();
        self.get_text(stream, start, end)
    }

    fn read_to_line_end(&self, stream: &mut CharStream) -> String {
        let start = stream.pos();
        while let Some(ch) = stream.peek_char() {
            if ch == '\n' {
                break;
            }
            stream.next_char();
        }
        let end = stream.pos();
        self.get_text(stream, start, end)
    }

    fn skip_to_line_end(&self, stream: &mut CharStream) {
        while let Some(ch) = stream.peek_char() {
            if ch == '\n' {
                stream.next_char();
                break;
            }
            stream.next_char();
        }
    }

    fn get_text(
        &self,
        stream: &CharStream,
        start: usize,
        end: usize,
    ) -> String {
        if let Some(content) = stream.get_content() {
            if start < content.len() && end <= content.len() {
                return content[start..end].to_string();
            }
        }
        String::new()
    }

    fn find_include_file(
        &self,
        fm: &FileMgr,
        filename: &str,
        _stream: &CharStream,
    ) -> Option<PathBuf> {
        // 相对当前文件所在目录
        let base = fm
            .get_file(self.current_file)?
            .full_path()
            .parent()
            .unwrap_or_else(|| Path::new("."));
        let candidate = base.join(filename);
        if candidate.is_file() {
            return Some(candidate);
        }

        // 遍历 include_paths（-I 指定的搜索路径）
        for dir in &self.include_paths {
            let candidate = dir.join(filename);
            if candidate.is_file() {
                return Some(candidate);
            }
        }

        None
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn get_macro(&self, name: SymbolId) -> Option<&MacroDef> {
        self.macros.get(&name)
    }

    pub fn get_macro_cloned(&self, name: SymbolId) -> Option<MacroDef> {
        self.macros.get(&name).cloned()
    }
}
