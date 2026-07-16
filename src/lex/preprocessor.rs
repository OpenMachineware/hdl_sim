//! SystemVerilog 预处理器
//!

use crate::base::{Span, SymbolId, SymbolKind, SymbolPool};
use crate::lex::char_stream::CharStream;
use crate::lex::error::LexError;
use rustc_hash::FxHashMap;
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
// 预处理结果
// ============================================================================

#[derive(Debug, Clone)]
pub enum PreprocessResult {
    /// 普通文本（需要继续词法分析）
    Text(String, Span),
    /// 宏定义（已记录）
    MacroDef,
    /// 条件编译开始
    IfdefStart,
    /// 条件编译结束
    IfdefEnd,
    /// 包含文件
    Include(PathBuf, Span),
    /// 宏调用（需要 LexToken 协调展开）
    MacroCall(MacroCall),
    /// 文件结束
    Eof,
    /// 错误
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
}

impl Preprocessor {
    pub fn new(include_paths: Vec<PathBuf>) -> Self {
        Preprocessor {
            macros: FxHashMap::default(),
            ifdef_stack: Vec::new(),
            include_paths,
            active: true,
            max_expand_depth: 64,
        }
    }

    // ========================================================================
    // 主入口：所有操作都需要传入 &mut CharStream 和 &mut SymbolPool
    // ========================================================================

    pub fn next(
        &mut self,
        stream: &mut CharStream,
        symbols: &mut SymbolPool,
    ) -> PreprocessResult {
        stream.skip_whitespace();
        if stream.is_eof() {
            return PreprocessResult::Eof;
        }

        if stream.peek_char() == Some('`') {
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
        let text = self.get_text(stream, start, end);

        PreprocessResult::Text(text, span)
    }

    // ========================================================================
    // 指令处理（所有方法都接收 &mut CharStream 和 &mut SymbolPool）
    // ========================================================================

    fn handle_directive(
        &mut self,
        stream: &mut CharStream,
        symbols: &mut SymbolPool,
    ) -> PreprocessResult {
        let span = stream.current_span(1);
        stream.next_char(); // 跳过 '`'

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
            _ => self.handle_unknown_or_macro(stream, symbols, &name, span),
        }
    }

    fn handle_define(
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

        let mut params = Vec::new();
        if stream.peek_char() == Some('(') {
            stream.next_char();
            while let Some(ch) = stream.peek_char() {
                if ch == ')' {
                    break;
                }
                let param = self.read_identifier(stream);
                params.push(symbols.create_symbol(&param, SymbolKind::Variable));
                if stream.peek_char() == Some(',') {
                    stream.next_char();
                }
            }
            if stream.peek_char() == Some(')') {
                stream.next_char();
            }
        }

        let body = self.read_to_line_end(stream);

        self.macros.insert(sym, MacroDef {
            name: sym,
            body,
            params,
            span,
        });

        self.skip_to_line_end(stream);
        PreprocessResult::MacroDef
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
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_ifdef(
        &mut self,
        stream: &mut CharStream,
        symbols: &mut SymbolPool,
        span: Span,
    ) -> PreprocessResult {
        let name = self.read_identifier(stream);
        let sym = symbols.create_symbol(&name, SymbolKind::Macro);
        let exists = self.macros.contains_key(&sym);
        let new_state = if exists { IfdefState::Active } else { IfdefState::Inactive };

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
        let new_state = if !exists { IfdefState::Active } else { IfdefState::Inactive };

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

    fn handle_else(&mut self, stream: &mut CharStream, span: Span) -> PreprocessResult {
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

    fn handle_endif(&mut self, stream: &mut CharStream, span: Span) -> PreprocessResult {
        self.ifdef_stack.pop();
        self.active = self.ifdef_stack.last()
            .map_or(true, |e| e.state == IfdefState::Active);

        self.skip_to_line_end(stream);
        PreprocessResult::IfdefEnd
    }

    fn handle_include(
        &mut self,
        stream: &mut CharStream,
        span: Span,
    ) -> PreprocessResult {
        if !self.active {
            self.skip_to_line_end(stream);
            return PreprocessResult::Text(String::new(), span);
        }

        let filename = if stream.peek_char() == Some('"') {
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
            self.get_text(stream, start, end)
        } else {
            self.read_identifier(stream)
        };

        self.skip_to_line_end(stream);

        if let Some(path) = self.find_include_file(&filename) {
            PreprocessResult::Include(path, span)
        } else {
            PreprocessResult::Error(LexError::new(
                crate::lex::error::LexErrorKind::IncludeFileNotFound { path: filename },
                span,
            ))
        }
    }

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
            PreprocessResult::MacroCall(MacroCall {
                name: sym,
                args,
                span,
            })
        } else {
            let text = format!("`{}", name);
            PreprocessResult::Text(text, span)
        }
    }

    // ========================================================================
    // 宏展开
    // ========================================================================

    /// 展开宏 - 需要 &mut SymbolPool 用于创建嵌套宏的 SymbolId
    pub fn expand_macro(&self, call: &MacroCall, symbols: &mut SymbolPool) -> String {
        let def = match self.macros.get(&call.name) {
            Some(d) => d,
            None => return format!("`{}", symbols.get_name(call.name)),
        };

        let mut replacements = FxHashMap::default();
        for (i, param) in def.params.iter().enumerate() {
            if i < call.args.len() {
                let param_name = symbols.get_name(*param);
                replacements.insert(param_name.to_string(), call.args[i].clone());
            }
        }

        let mut result = def.body.clone();

        for (param, value) in &replacements {
            result = result.replace(&format!("`{}", param), value);
        }

        // 递归展开嵌套宏
        let mut depth = 0;
        while depth < self.max_expand_depth {
            if let Some(nested_name) = self.find_macro_in_text(&result) {
                let nested_sym = symbols.create_symbol(&nested_name, SymbolKind::Macro);
                if self.macros.contains_key(&nested_sym) {
                    let nested_call = MacroCall {
                        name: nested_sym,
                        args: Vec::new(),
                        span: call.span,
                    };
                    let nested_expanded = self.expand_macro(&nested_call, symbols);
                    result = result.replace(&format!("`{}", nested_name), &nested_expanded);
                    depth += 1;
                    continue;
                }
            }
            break;
        }

        result
    }

    fn find_macro_in_text(&self, text: &str) -> Option<String> {
        let bytes = text.as_bytes();
        for i in 0..bytes.len() {
            if bytes[i] == b'`' {
                let mut j = i + 1;
                while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_') {
                    j += 1;
                }
                if j > i + 1 {
                    return Some(String::from_utf8_lossy(&bytes[i + 1..j]).to_string());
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

    fn get_text(&self, stream: &CharStream, start: usize, end: usize) -> String {
        if let Some(content) = stream.get_content() {
            if start < content.len() && end <= content.len() {
                return content[start..end].to_string();
            }
        }
        String::new()
    }

    fn find_include_file(&self, filename: &str) -> Option<PathBuf> {
        let path = Path::new(filename);
        if path.is_absolute() && path.exists() {
            return Some(path.to_path_buf());
        }
        for include_path in &self.include_paths {
            let full_path = include_path.join(filename);
            if full_path.exists() {
                return Some(full_path);
            }
        }
        None
    }

    pub fn is_active(&self) -> bool {
        self.active
    }
}
