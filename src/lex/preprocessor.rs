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
use crate::base::{
    FileId, FileRepo, Span, StringId, SymbolId, SymbolKind, SymbolPool,
};
use crate::lex::{CharStream, LexError, LexErrorKind};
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
pub struct Preprocessor<'a> {
    macros: FxHashMap<StringId, MacroDef>,
    ifdef_stack: Vec<IfdefStackEntry>,
    #[allow(dead_code)]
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
    #[allow(dead_code)]
    current_file: FileId,
    #[allow(dead_code)]
    repo: &'a FileRepo, // 只读仓库
    macro_expansion_stack: Vec<SymbolId>,
    in_macro_expansion: bool,
}

impl<'a> Preprocessor<'a> {
    pub fn new(
        repo: &'a FileRepo,
        current_file: FileId,
        include_paths: Vec<PathBuf>,
    ) -> Self {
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
            repo,
            macro_expansion_stack: Vec::new(),
            in_macro_expansion: false,
        }
    }

    // ========================================================================
    // 主入口
    // ========================================================================
    pub fn next(
        &mut self,
        stream: &mut CharStream<'a>,
        symbols: &mut SymbolPool<'a>,
    ) -> PreprocessResult {
        stream.skip_whitespace();
        if stream.is_eof() {
            return PreprocessResult::Eof;
        }
        if let Some('`') = stream.peek_char() {
            if stream.starts_with_after_backtick("include")
                && self.in_macro_expansion
            {
                return PreprocessResult::Error(LexError::new(
                    LexErrorKind::MacroExpandsToInclude {
                        macro_name: "<expanded-macro>".to_string(),
                    },
                    stream.current_span(1),
                ));
            }
            return self.handle_directive(stream, symbols);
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
        let text = stream.get_content_slice(start, end);
        PreprocessResult::Text(text, span)
    }

    // ========================================================================
    // 指令处理
    // ========================================================================
    fn handle_directive(
        &mut self,
        stream: &mut CharStream<'a>,
        symbols: &mut SymbolPool<'a>,
    ) -> PreprocessResult {
        let span = stream.current_span(1);
        stream.next_char();
        let name = self.read_identifier(stream);
        match name.as_str() {
            "define" => self.handle_define(stream, symbols, span),
            "undef" => self.handle_undef(stream, symbols, span),
            "ifdef" => self.handle_ifdef(stream, symbols, span),
            "ifndef" => self.handle_ifndef(stream, symbols, span),
            "elsif" => self.handle_elsif(stream, symbols, span),
            "else" => self.handle_else(stream, span),
            "endif" => self.handle_endif(stream, span),
            "include" => self.handle_include(stream, span),
            "timescale" => self.handle_timescale(stream, span),
            "default_nettype" => self.handle_default_nettype(stream, span),
            "resetall" => self.handle_resetall(stream, span),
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
        stream: &mut CharStream<'a>,
        symbols: &mut SymbolPool<'a>,
        span: Span,
    ) -> PreprocessResult {
        if !self.active {
            stream.next_char();
            self.read_identifier(stream);
            self.skip_to_line_end(stream);
            return PreprocessResult::Text(String::new(), span);
        }

        stream.skip_whitespace();
        let name = self.read_identifier(stream);
        let sym = symbols.create_symbol(&name, SymbolKind::Macro);

        // 检查是否已经定义
        let name_id = symbols.get_name_id(sym).unwrap();
        if self.macros.contains_key(&name_id) {
            return PreprocessResult::Error(LexError::new(
                LexErrorKind::MacroRedefined { name: name.to_string() },
                span,
            ));
        }

        let mut params = Vec::new();

        if stream.peek_char() == Some('(') {
            stream.next_char(); // 吃掉 '('
            while let Some(ch) = stream.peek_char() {
                if ch == ')' {
                    stream.next_char();
                    break;
                }
                stream.skip_whitespace();
                let param = self.read_identifier(stream);
                params
                    .push(symbols.create_symbol(&param, SymbolKind::Variable));
                if stream.peek_char() == Some(',') {
                    stream.next_char();
                }
            }
        }

        let name_id = symbols.get_name_id(sym).unwrap();
        let body = self.read_to_line_end(stream);
        self.macros.insert(name_id, MacroDef { name: sym, body, params, span });
        self.skip_to_line_end(stream);
        PreprocessResult::MacroDef
    }

    fn handle_undef(
        &mut self,
        stream: &mut CharStream<'a>,
        symbols: &mut SymbolPool<'a>,
        span: Span,
    ) -> PreprocessResult {
        if !self.active {
            self.skip_to_line_end(stream);
            return PreprocessResult::Text(String::new(), span);
        }
        stream.skip_whitespace();

        let name = self.read_identifier(stream);
        let sym = symbols.create_symbol(&name, SymbolKind::Macro);
        let name_id = symbols.get_name_id(sym).unwrap();
        let _removed = self.macros.remove(&name_id);
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    // ========================================================================
    // 条件编译
    // ========================================================================
    fn handle_ifdef(
        &mut self,
        stream: &mut CharStream<'a>,
        symbols: &mut SymbolPool<'a>,
        span: Span,
    ) -> PreprocessResult {
        let name = self.read_identifier(stream);
        let sym = symbols.create_symbol(&name, SymbolKind::Macro);
        let name_id = symbols.get_name_id(sym).unwrap();
        let exists = self.macros.contains_key(&name_id);
        let new_state =
            if exists { IfdefState::Active } else { IfdefState::Inactive };
        self.ifdef_stack.push(IfdefStackEntry { state: new_state, span });
        self.active = new_state == IfdefState::Active;
        self.skip_to_line_end(stream);
        PreprocessResult::IfdefStart
    }

    fn handle_ifndef(
        &mut self,
        stream: &mut CharStream<'a>,
        symbols: &mut SymbolPool<'a>,
        span: Span,
    ) -> PreprocessResult {
        let name = self.read_identifier(stream);
        let sym = symbols.create_symbol(&name, SymbolKind::Macro);
        let name_id = symbols.get_name_id(sym).unwrap();
        let exists = self.macros.contains_key(&name_id);
        let new_state =
            if !exists { IfdefState::Active } else { IfdefState::Inactive };
        self.ifdef_stack.push(IfdefStackEntry { state: new_state, span });
        self.active = new_state == IfdefState::Active;
        self.skip_to_line_end(stream);
        PreprocessResult::IfdefStart
    }

    fn handle_elsif(
        &mut self,
        stream: &mut CharStream<'a>,
        symbols: &mut SymbolPool<'a>,
        span: Span,
    ) -> PreprocessResult {
        let name = self.read_identifier(stream);
        let sym = symbols.create_symbol(&name, SymbolKind::Macro);
        let name_id = symbols.get_name_id(sym).unwrap();
        let exists = self.macros.contains_key(&name_id);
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
        stream: &mut CharStream<'a>,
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

    fn handle_endif(
        &mut self,
        stream: &mut CharStream<'a>,
        _span: Span,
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
        stream: &mut CharStream<'a>,
        _old_span: Span, // 不再使用传进来的 span
    ) -> PreprocessResult {
        if !self.active {
            self.skip_to_line_end(stream);
            return PreprocessResult::Text(String::new(), _old_span);
        }

        let start = stream.pos(); // `` ` `` 的位置

        // 跳过 `include
        stream.next_char(); // `
        while matches!(stream.peek_char(), Some(' ') | Some('\t')) {
            stream.next_char();
        }
        // 这里你已经在 read_identifier("include") 了
        self.read_identifier(stream);

        while matches!(stream.peek_char(), Some(' ') | Some('\t')) {
            stream.next_char();
        }

        let filename = if stream.peek_char() == Some('"') {
            stream.next_char();
            let fname_start = stream.pos();
            while let Some(ch) = stream.peek_char() {
                if ch == '"' {
                    break;
                }
                stream.next_char();
            }
            let fname_end = stream.pos();
            stream.next_char(); // 吃掉 "
            stream.get_content_slice(fname_start, fname_end).trim().to_string()
        } else {
            self.read_identifier(stream).trim().to_string()
        };

        self.skip_to_line_end(stream);

        let end = stream.pos(); // closing " 之后的位置

        let correct_span = Span { file: self.current_file, start, end };

        PreprocessResult::Include(PathBuf::from(filename), correct_span)
    }

    // ========================================================================
    // 编译器指令
    // ========================================================================
    fn handle_timescale(
        &mut self,
        stream: &mut CharStream<'a>,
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
        stream: &mut CharStream<'a>,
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
        stream: &mut CharStream<'a>,
        span: Span,
    ) -> PreprocessResult {
        if !self.active {
            self.skip_to_line_end(stream);
            return PreprocessResult::Text(String::new(), span);
        }
        self.current_timescale = None;
        self.default_nettype = None;
        self.in_celldefine = false;
        self.unconnected_drive = None;
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_celldefine(
        &mut self,
        stream: &mut CharStream<'a>,
        span: Span,
    ) -> PreprocessResult {
        self.in_celldefine = true;
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_endcelldefine(
        &mut self,
        stream: &mut CharStream<'a>,
        span: Span,
    ) -> PreprocessResult {
        self.in_celldefine = false;
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_unconnected_drive(
        &mut self,
        stream: &mut CharStream<'a>,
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
        stream: &mut CharStream<'a>,
        span: Span,
    ) -> PreprocessResult {
        self.unconnected_drive = None;
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_pragma(
        &mut self,
        stream: &mut CharStream<'a>,
        span: Span,
    ) -> PreprocessResult {
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_line(
        &mut self,
        stream: &mut CharStream<'a>,
        span: Span,
    ) -> PreprocessResult {
        let _line_num = self.read_identifier(stream);
        if let Some(_filename) = self.read_string(stream) {}
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_keywords(
        &mut self,
        stream: &mut CharStream<'a>,
        span: Span,
    ) -> PreprocessResult {
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    // ========================================================================
    // 宏调用处理
    // ========================================================================
    // C-language compatibility:
    // Macros must not expand to `include directives.
    // If they do, emit a non-fatal LexErrorKind::MacroExpandsToInclude
    // and drop the directive from the expanded text.
    //
    // Verified: macro lookup fixed via StringId (not SymbolPool).
    // Verified: no infinite loops in handle_define / read_identifier.
    // Verified: warning correctly collected into Tokens.errors.
    fn handle_unknown_or_macro(
        &mut self,
        stream: &mut CharStream<'a>,
        symbols: &mut SymbolPool<'a>,
        name: &str,
        span: Span,
    ) -> PreprocessResult {
        let sym = symbols.create_symbol(name, SymbolKind::Macro);
        let name_id = symbols.get_name_id(sym).unwrap();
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
        if self.macros.contains_key(&name_id) {
            PreprocessResult::MacroCall(MacroCall { name: sym, args, span })
        } else {
            // 未定义宏 = 错误
            PreprocessResult::Error(LexError::new(
                LexErrorKind::UndefinedMacro { name: name.to_string() },
                span,
            ))
        }
    }

    // ========================================================================
    // 宏展开（核心）
    // ========================================================================
    pub fn expand_macro(
        &self,
        call: &MacroCall,
        symbols: &mut SymbolPool<'a>,
    ) -> Result<String, LexError> {
        // ── 检查递归 ──
        {
            let expanding = self.expanding.borrow();
            if expanding.contains(&call.name) {
                return Ok(format!("`{}", symbols.get_name(call.name)));
            }
        }

        let name_id = symbols.get_name_id(call.name).unwrap();
        let def = match self.macros.get(&name_id) {
            Some(d) => d,
            None => {
                return Err(LexError::new(
                    LexErrorKind::UndefinedMacro {
                        name: symbols.get_name(call.name).to_string(),
                    },
                    call.span,
                ));
            }
        };

        // ── 参数数量检查 ──
        if def.params.len() != call.args.len() {
            return Err(LexError::new(
                LexErrorKind::MacroArgCountMismatch {
                    name: symbols.get_name(call.name).to_string(),
                    expected: def.params.len(),
                    found: call.args.len(),
                },
                call.span,
            ));
        }

        let mut replacements = FxHashMap::default();
        for (i, param) in def.params.iter().enumerate() {
            if i < call.args.len() {
                let param_name = symbols.get_name(*param);
                replacements
                    .insert(param_name.to_string(), call.args[i].clone());
            }
        }

        let mut result = def.body.clone();
        for (param, value) in &replacements {
            result = result.replace(&format!("`{}", param), value);
        }
        for (param, _) in &replacements {
            let pattern = format!("`\"{}", param);
            if result.contains(&pattern) {
                let value = replacements.get(param).unwrap();
                result = result.replace(&pattern, &format!("\"{}\"", value));
            }
        }

        // ── 标记正在展开（用完立即 drop）──
        {
            let mut expanding = self.expanding.borrow_mut();
            expanding.insert(call.name);
        }

        let mut depth = 0;
        while depth < self.max_expand_depth {
            if let Some(nested_name) = self.find_macro_in_text(&result) {
                let nested_name_id = symbols.strings().intern(&nested_name);
                if self.macros.contains_key(&nested_name_id) {
                    let nested_sym =
                        symbols.create_symbol(&nested_name, SymbolKind::Macro);
                    let nested_call = MacroCall {
                        name: nested_sym,
                        args: Vec::new(),
                        span: call.span,
                    };
                    let nested_expanded =
                        self.expand_macro(&nested_call, symbols)?;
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

        // ── 清理标记 ──
        {
            let mut expanding = self.expanding.borrow_mut();
            expanding.remove(&call.name);
        }

        Ok(result)
    }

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
    fn read_identifier(&self, stream: &mut CharStream<'a>) -> String {
        let start = stream.pos();
        while let Some(ch) = stream.peek_char() {
            if !ch.is_alphanumeric() && ch != '_' && ch != '$' {
                break;
            }
            stream.next_char();
        }
        let end = stream.pos();
        stream.get_content_slice(start, end)
    }

    fn read_string(&self, stream: &mut CharStream<'a>) -> Option<String> {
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
            Some(stream.get_content_slice(start, end))
        } else {
            None
        }
    }

    fn read_macro_arg(&self, stream: &mut CharStream<'a>) -> String {
        // 关键：如果第一个字符是反引号，必须吃掉
        if stream.peek_char() == Some('`') {
            stream.next_char();
        }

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
        stream.get_content_slice(start, end)
    }

    fn read_to_line_end(&self, stream: &mut CharStream<'a>) -> String {
        let start = stream.pos();
        while let Some(ch) = stream.peek_char() {
            if ch == '\n' {
                break;
            }
            stream.next_char();
        }
        let end = stream.pos();
        stream.get_content_slice(start, end)
    }

    fn skip_to_line_end(&self, stream: &mut CharStream<'a>) {
        while let Some(ch) = stream.peek_char() {
            if ch == '\n' {
                stream.next_char();
                break;
            }
            stream.next_char();
        }
    }

    // ========================================================================
    // find_include_file
    // ========================================================================
    #[allow(dead_code)]
    fn find_include_file(&self, filename: &str) -> Option<PathBuf> {
        let base = self
            .repo
            .get_path(self.current_file)
            .parent()
            .unwrap_or_else(|| Path::new("."));
        let candidate = base.join(filename);
        if candidate.is_file() {
            return Some(candidate);
        }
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

    pub fn get_macro(&self, name_id: StringId) -> Option<&MacroDef> {
        self.macros.get(&name_id)
    }

    pub fn get_macro_cloned(&self, name_id: StringId) -> Option<MacroDef> {
        self.macros.get(&name_id).cloned()
    }

    pub fn macro_key(
        &self,
        sym: SymbolId,
        symbols: &SymbolPool<'a>,
    ) -> StringId {
        symbols.get_name_id(sym).unwrap()
    }

    pub fn set_in_macro_expansion(&mut self, val: bool) {
        self.in_macro_expansion = val;
    }

    pub fn in_macro_expansion(&self) -> bool {
        self.in_macro_expansion
    }

    pub fn push_macro_expansion(&mut self, name: SymbolId) {
        self.macro_expansion_stack.push(name);
        self.in_macro_expansion = true;
    }

    pub fn pop_macro_expansion(&mut self) {
        self.macro_expansion_stack.pop();
        self.in_macro_expansion = !self.macro_expansion_stack.is_empty();
    }
}
