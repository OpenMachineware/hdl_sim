//! SystemVerilog 预处理器

use crate::base::{FileId, Span, SymbolId, SymbolKind, SymbolPool};
use crate::lex::error::LexError;
use crate::lex::error::LexErrorKind;
use crate::lex::error::LexErrorCollector;
use crate::lex::char_stream::CharStream;
use crate::lex::token::Token;
use crate::lex::token::TokenKind;
use crate::lex::lexer::Lexer;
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
    pub is_preprocessor_macro: bool, // true 表示 `define
}

#[derive(Debug, Clone)]
pub struct MacroCall {
    pub name: SymbolId,
    pub args: Vec<MacroArg>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum MacroArg {
    Text(String),
    Tokens(Vec<Token>),
    String(String),
    MacroCall(Box<MacroCall>),
}

// ============================================================================
// 条件编译状态
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IfdefState {
    Active,      // 当前分支激活
    Inactive,    // 当前分支未激活 (跳过)
    BranchTaken, // 已经进入了一个分支 (如果分支被跳过，则标记这里)
}

#[derive(Debug, Clone)]
pub struct IfdefStackEntry {
    pub state: IfdefState,
    pub span: Span,
}

// ============================================================================
// 预处理 Token 输出
// ============================================================================

#[derive(Debug, Clone)]
pub enum PreprocessToken {
    Text(String, Span),        // 普通文本 (需要继续词法分析)
    /// Reserved for future use (e.g. dependency tracking)
    Include(PathBuf, Span),
}

// ============================================================================
// Preprocessor
// ============================================================================

pub struct Preprocessor<'a> {
    stream: CharStream<'a>,
    symbols: &'a mut SymbolPool<'a>,

    macros: FxHashMap<SymbolId, MacroDef>, // 宏定义表
    ifdef_stack: Vec<IfdefStackEntry>,     // 条件编译栈
    include_paths: Vec<PathBuf>,           // include 路径搜索
    active: bool, // 当前是否处于激活状态 (用于宏定义/条件编译)
    #[allow(dead_code)]
    current_line: u32,
    #[allow(dead_code)]
    current_file_id: FileId,
    errors: LexErrorCollector,
}

impl<'a> Preprocessor<'a> {
    pub fn new(
        stream: CharStream<'a>,
        symbols: &'a mut SymbolPool<'a>,
        include_paths: Vec<PathBuf>,
    ) -> Self {
        let current_file_id = stream.file_id();
        Preprocessor {
            stream,
            symbols,
            macros: FxHashMap::default(),
            ifdef_stack: Vec::new(),
            include_paths,
            active: true,
            current_line: 1,
            current_file_id,
            errors: LexErrorCollector::new(),
        }
    }

    fn symbols(&self) -> &SymbolPool<'a> {
        self.symbols
    }

    fn symbols_mut(&mut self) -> &mut SymbolPool<'a> {
        self.symbols
    }

    /// 主循环：处理预处理指令
    pub fn process(&mut self) -> Vec<PreprocessToken> {
        let mut output = Vec::new();

        while !self.stream.is_eof() {
            self.stream.skip_whitespace();

            if self.stream.is_eof() {
                break;
            }

            // 检查是否为反引号 ` (预处理指令)
            if self.stream.peek_char() == Some('`') {
                let tokens = self.handle_preprocessor_directive();
                if let Some(tokens) = tokens {
                    output.extend(tokens);
                }
            } else {
                // 普通文本
                let start = self.stream.pos();
                while let Some(ch) = self.stream.peek_char() {
                    if ch == '`' {
                        break;
                    }
                    self.stream.next_char();
                }
                let end = self.stream.pos();
                if let Some(content) = self.stream.get_content() {
                    let span = self.stream.current_span(end - start);
                    output.push(PreprocessToken::Text(
                        content[start..end].to_string(),
                        span,
                    ));
                }
            }
        }

        output
    }

    /// 处理预处理指令
    pub fn handle_preprocessor_directive(
        &mut self,
    ) -> Option<Vec<PreprocessToken>> {
        let span = self.stream.current_span(1);
        self.stream.next_char(); // 跳过 '`'

        let directive = self.read_identifier();

        match directive.as_str() {
            "define" => self.handle_define(span),
            "undef" => self.handle_undef(span),
            "ifdef" => self.handle_ifdef(span),
            "ifndef" => self.handle_ifndef(span),
            "elsif" => self.handle_elsif(span),
            "else" => self.handle_else(span),
            "endif" => self.handle_endif(span),
            "include" => self.handle_include(span),
            "timescale" => self.handle_timescale(span),
            "default_nettype" => self.handle_default_nettype(span),
            "resetall" => self.handle_resetall(span),
            "line" => self.handle_line(span),
            "begin_keywords" => self.handle_keywords(span, true),
            "end_keywords" => self.handle_keywords(span, false),
            "celldefine" => self.handle_celldefine(span),
            "endcelldefine" => self.handle_endcelldefine(span),
            "unconnected_drive" => self.handle_unconnected_drive(span),
            "nounconnected_drive" => self.handle_nounconnected_drive(span),
            "pragma" => self.handle_pragma(span),
            _ => {
                // 可能是宏调用
                let args = if self.stream.peek_char() == Some('(') {
                    self.read_macro_args()
                } else {
                    Vec::new()
                };
                self.handle_macro_call(&directive, args, span)
            }
        }
    }

    // ========================================================================
    // 预处理指令处理函数
    // ========================================================================

    fn handle_define(&mut self, span: Span) -> Option<Vec<PreprocessToken>> {
        if !self.active {
            return None;
        }

        let name = self.read_identifier();
        let sym = self.symbols.create_symbol(&name, SymbolKind::Macro);

        let mut params = Vec::new();
        // 检查是否有参数
        if self.stream.peek_char() == Some('(') {
            self.stream.next_char(); // 跳过 '('
            while let Some(ch) = self.stream.peek_char() {
                if ch == ')' {
                    break;
                }
                let param = self.read_identifier();
                params.push(
                    self.symbols.create_symbol(&param, SymbolKind::Variable),
                );
                if self.stream.peek_char() == Some(',') {
                    self.stream.next_char();
                }
            }
            if self.stream.peek_char() == Some(')') {
                self.stream.next_char();
            }
        }

        // 读取宏体 (到行尾)
        let body = self.read_to_line_end();

        let macro_def = MacroDef {
            name: sym,
            body,
            params,
            span: span,
            is_preprocessor_macro: true,
        };

        if let Some(old) = self.macros.get(&sym) {
            let name = self.symbols.get_name(old.name).to_string();

            self.errors.push(LexError::new(
                LexErrorKind::MacroRecursiveDef { name },
                span,
            ));
        }
        self.macros.insert(sym, macro_def);

        None
    }

    fn handle_undef(&mut self, _span: Span) -> Option<Vec<PreprocessToken>> {
        if !self.active {
            return None;
        }
        let name = self.read_identifier();
        let sym = self.symbols.create_symbol(&name, SymbolKind::Macro);
        self.macros.remove(&sym);
        None
    }

    fn handle_ifdef(&mut self, span: Span) -> Option<Vec<PreprocessToken>> {
        let name = self.read_identifier();
        let sym = self.symbols.create_symbol(&name, SymbolKind::Macro);

        let exists = self.macros.contains_key(&sym);
        let new_state =
            if exists { IfdefState::Active } else { IfdefState::Inactive };

        self.ifdef_stack.push(IfdefStackEntry { state: new_state, span });

        // 更新激活状态
        self.active = new_state == IfdefState::Active;

        None
    }

    fn handle_ifndef(&mut self, span: Span) -> Option<Vec<PreprocessToken>> {
        let name = self.read_identifier();
        let sym = self.symbols.create_symbol(&name, SymbolKind::Macro);

        let exists = self.macros.contains_key(&sym);
        let new_state =
            if !exists { IfdefState::Active } else { IfdefState::Inactive };

        self.ifdef_stack.push(IfdefStackEntry { state: new_state, span });

        self.active = new_state == IfdefState::Active;

        None
    }

    fn handle_elsif(&mut self, _span: Span) -> Option<Vec<PreprocessToken>> {
        // 先读取名称，避免借用冲突
        let name = self.read_identifier();
        let sym = self.symbols.create_symbol(&name, SymbolKind::Macro);
        let exists = self.macros.contains_key(&sym);

        if let Some(last) = self.ifdef_stack.last_mut() {
            // 检查是否已经进入了一个分支
            if last.state == IfdefState::BranchTaken {
                self.active = false;
            } else if exists {
                last.state = IfdefState::BranchTaken;
                self.active = true;
            } else {
                self.active = false;
            }
        }
        None
    }

    fn handle_else(&mut self, _span: Span) -> Option<Vec<PreprocessToken>> {
        if let Some(last) = self.ifdef_stack.last_mut() {
            if last.state == IfdefState::BranchTaken {
                self.active = false;
            } else {
                last.state = IfdefState::BranchTaken;
                self.active = true;
            }
        }
        None
    }

    fn handle_endif(&mut self, span: Span) -> Option<Vec<PreprocessToken>> {
        if self.ifdef_stack.is_empty() {
            self.errors.push(LexError::new(
                LexErrorKind::MismatchedConditionalCompilation,
                span,
            ));
            return None;
        }
        self.ifdef_stack.pop();
        self.active = self.ifdef_stack.last().map_or(true, |e| e.state == IfdefState::Active);
        None
    }

    fn handle_include(&mut self, span: Span) -> Option<Vec<PreprocessToken>> {
        if !self.active {
            return None;
        }

        let filename = self.read_filename();

        if let Some(path) = self.find_include_file(&filename) {
            match std::fs::read_to_string(&path) {
                Ok(content) => {
                    return Some(vec![PreprocessToken::Text(content, span)]);
                }
                Err(_) => {
                    self.errors.push(LexError::new(
                        LexErrorKind::IncludeFileNotFound {
                            path: path.display().to_string(),
                        },
                        span,
                    ));
                }
            }
        } else {
            self.errors.push(LexError::new(
                LexErrorKind::IncludeFileNotFound { path: filename },
                span,
            ));
        }

        None
    }

    fn read_filename(&mut self) -> String {
        if self.stream.peek_char() == Some('"') {
            self.stream.next_char();
            let start = self.stream.pos();
            while let Some(ch) = self.stream.peek_char() {
                if ch == '"' {
                    break;
                }
                self.stream.next_char();
            }
            let end = self.stream.pos();
            self.stream.next_char(); // 跳过 '"'
            if let Some(content) = self.stream.get_content() {
                content[start..end].to_string()
            } else {
                String::new()
            }
        } else {
            self.read_identifier()
        }
    }

    fn handle_timescale(
        &mut self,
        _span: Span,
    ) -> Option<Vec<PreprocessToken>> {
        // `timescale 1ns/1ps
        // 读取单位/精度
        let _unit = self.read_identifier();
        if self.stream.peek_char() == Some('/') {
            self.stream.next_char();
            let _precision = self.read_identifier();
        }
        None
    }

    fn handle_default_nettype(
        &mut self,
        _span: Span,
    ) -> Option<Vec<PreprocessToken>> {
        // `default_nettype wire
        // TODO 实现
        let _nettype = self.read_identifier();
        None
    }

    fn handle_resetall(&mut self, _span: Span) -> Option<Vec<PreprocessToken>> {
        // 重置所有默认设置
        // TODO: 实现 resetall
        None
    }

    fn handle_line(&mut self, _span: Span) -> Option<Vec<PreprocessToken>> {
        // `line <line_number> "<filename>"
        // 更新行号和文件名
        // TODO: 实现 line directive
        None
    }

    fn handle_keywords(
        &mut self,
        _span: Span,
        _begin: bool,
    ) -> Option<Vec<PreprocessToken>> {
        // `begin_keywords "1800-2012"
        // `end_keywords
        // 版本切换
        // TODO 实现
        None
    }

    fn handle_celldefine(
        &mut self,
        _span: Span,
    ) -> Option<Vec<PreprocessToken>> {
        // `celldefine ... `endcelldefine
        // 标记 cell 定义
        // TODO 实现
        None
    }

    fn handle_endcelldefine(
        &mut self,
        _span: Span,
    ) -> Option<Vec<PreprocessToken>> {
        // TODO 实现
        None
    }

    fn handle_unconnected_drive(
        &mut self,
        _span: Span,
    ) -> Option<Vec<PreprocessToken>> {
        // `unconnected_drive pull0
        // `unconnected_drive pull1
        // `nounconnected_drive
        // TODO 实现
        None
    }

    fn handle_nounconnected_drive(
        &mut self,
        _span: Span,
    ) -> Option<Vec<PreprocessToken>> {
        // TODO 实现
        None
    }

    fn handle_pragma(&mut self, _span: Span) -> Option<Vec<PreprocessToken>> {
        // `pragma 各种工具特定指令
        // 忽略 (工具特定)
        // TODO 实现
        None
    }

    fn handle_macro_call(
        &mut self,
        name: &str,
        args: Vec<MacroArg>,
        span: Span,
    ) -> Option<Vec<PreprocessToken>> {
        let sym = self.symbols.create_symbol(name, SymbolKind::Macro);

        // 先获取宏定义的引用
        let macro_def = self.macros.get(&sym).cloned();

        if let Some(macro_def) = macro_def {
            // 展开宏（只做参数校验 + 实参解析）
            let parsed_args = self.expand_macro(&macro_def, args, span);

            // 参数数量不匹配时，expand_macro 已经报过错
            if macro_def.params.len() != parsed_args.len() {
                return None;
            }

            let expanded_body = self.expand_macro_body(&macro_def, &parsed_args);

            Some(vec![PreprocessToken::Text(expanded_body, span)])
        } else {
            // 未定义宏：原样保留
            let text = format!("`{}", name);
            Some(vec![PreprocessToken::Text(text, span)])
        }
    }

    // ========================================================================
    // 宏展开
    // ========================================================================

    fn expand_macro(
        &mut self,
        macro_def: &MacroDef,
        args: Vec<MacroArg>,
        span: Span,
    ) -> Vec<MacroArg> {
        if macro_def.params.is_empty() {
            if !args.is_empty() {
                self.errors.push(LexError::new(
                    LexErrorKind::UnexpectedMacroArguments,
                    span,
                ));
            }
            return vec![];
        }

        if macro_def.params.len() != args.len() {
            self.errors.push(LexError::new(
                LexErrorKind::MacroArgCountMismatch {
                    expected: macro_def.params.len(),
                    found: args.len(),
                },
                span,
            ));
            return args;
        }

        args.into_iter()
            .map(|arg| match arg {
                MacroArg::Text(text) => self.parse_macro_arg(&text, span),
                MacroArg::String(s) => MacroArg::Text(s),
                MacroArg::Tokens(tokens) => {
                    let text = Self::stringify_tokens(&tokens, self.symbols_mut());
                    MacroArg::Text(text)
                }
                MacroArg::MacroCall(_) => {
                    self.errors.push(LexError::new(
                        LexErrorKind::NestedMacroNotSupported,
                        span,
                    ));
                    MacroArg::Text(String::new())
                }
            })
            .collect()
    }

    fn parse_macro_arg(&mut self, arg_text: &str, span: Span) -> MacroArg {
        let mut depth = 0;
        let mut result = String::new();

        let chars: Vec<char> = arg_text.chars().collect();
        let mut i = 0;

        while i < chars.len() {
            let c = chars[i];
            i += 1;

            match c {
                '(' => {
                    depth += 1;
                    result.push(c);
                }
                ')' => {
                    if depth == 0 {
                        break;
                    }
                    depth -= 1;
                    result.push(c);
                }
                ',' => {
                    if depth == 0 {
                        break;
                    }
                    result.push(c);
                }
                '"' => {
                    result.push(c);
                    while i < chars.len() {
                        let ch = chars[i];
                        i += 1;
                        result.push(ch);
                        if ch == '\\' && i < chars.len() {
                            result.push(chars[i]);
                            i += 1;
                        } else if ch == '"' {
                            break;
                        }
                    }
                }
                _ => {
                    result.push(c);
                }
            }
        }

        if depth != 0 {
            self.errors.push(LexError::new(
                LexErrorKind::MacroArgUnclosed,
                span,
            ));
        }

        MacroArg::Text(result.trim().to_string())
    }

    fn read_macro_args(&mut self) -> Vec<MacroArg> {
        let mut args = Vec::new();

        // 已经知道当前字符是 '('
        self.stream.next_char();

        while let Some(ch) = self.stream.peek_char() {
            if ch == ')' {
                self.stream.next_char();
                break;
            }

            // 跳过空白
            if ch.is_whitespace() {
                self.stream.next_char();
                continue;
            }

            // 读取一个实参（交给 Lexer 的逻辑，这里用字符串近似）
            let start = self.stream.pos();
            let mut depth = 0;
            while let Some(c) = self.stream.peek_char() {
                match c {
                    '(' => {
                        depth += 1;
                        self.stream.next_char();
                    }
                    ')' => {
                        if depth == 0 {
                            break;
                        }
                        depth -= 1;
                        self.stream.next_char();
                    }
                    ',' => {
                        if depth == 0 {
                            break;
                        }
                        self.stream.next_char();
                    }
                    '"' => {
                        self.stream.next_char();
                        while let Some(cc) = self.stream.peek_char() {
                            if cc == '\\' {
                                self.stream.next_char();
                                self.stream.next_char();
                            } else if cc == '"' {
                                self.stream.next_char();
                                break;
                            } else {
                                self.stream.next_char();
                            }
                        }
                    }
                    _ => {
                        self.stream.next_char();
                    }
                }
            }
            let end = self.stream.pos();
            let text = self.stream.get_content()
                .map(|s| s[start..end].trim().to_string())
                .unwrap_or_default();

            args.push(MacroArg::Text(text));

            if self.stream.peek_char() == Some(',') {
                self.stream.next_char();
            }
        }

        args
    }

    fn lex_macro_arg_text(&mut self, text: &str, lexer: &mut Lexer<'a>) -> Vec<Token> {
        lexer.lex_slice(text)
    }

    /// 执行宏体展开
    fn expand_macro_body(
        &mut self,
        macro_def: &MacroDef,
        args: &[MacroArg],
    ) -> String {
        let mut param_map: FxHashMap<SymbolId, String> = FxHashMap::default();

        for (i, param) in macro_def.params.iter().enumerate() {
            if let Some(arg) = args.get(i) {
                let text = match arg {
                    MacroArg::Text(s) => s.clone(),
                    MacroArg::String(s) => s.clone(),
                    MacroArg::Tokens(tokens) => {
                        Self::stringify_tokens(&tokens, self.symbols_mut())
                    }
                    MacroArg::MacroCall(_) => { String::new() } // TODO: 嵌套宏
                };
                param_map.insert(*param, text);
            }
        }

        let mut result = String::new();
        let chars: Vec<char> = macro_def.body.chars().collect();
        let mut i = 0;

        while i < chars.len() {
            // `identifier 字符串化
            if chars[i] == '`' && i + 1 < chars.len() && chars[i + 1] != '`' {
                i += 1;
                let ident = self.read_ident_from_chars(&chars, &mut i);
                if let Some(param_sym) = self.symbols.lookup(&ident) {
                    if let Some(arg) = param_map.get(&param_sym) {
                        // 字符串化：加上双引号
                        result.push('"');
                        result.push_str(arg);
                        result.push('"');
                    } else {
                        result.push('`');
                        result.push_str(&ident);
                    }
                } else {
                    result.push('`');
                    result.push_str(&ident);
                }
                continue;
            }

            // ## 拼接
            if chars[i] == '#' && i + 1 < chars.len() && chars[i + 1] == '#' {
                i += 2;
                while i < chars.len() && chars[i].is_whitespace() {
                    i += 1;
                }
                // 读取左 token
                let left = self.read_ident_or_number(&chars, &mut i);
                while i < chars.len() && chars[i].is_whitespace() {
                    i += 1;
                }
                // 读取右 token
                let right = self.read_ident_or_number(&chars, &mut i);
                result.push_str(&format!("{}{}", left, right));
                continue;
            }

            result.push(chars[i]);
            i += 1;
        }

        result
    }

    fn read_ident_from_chars(&self, chars: &[char], i: &mut usize) -> String {
        let start = *i;
        while *i < chars.len() {
            let c = chars[*i];
            if c.is_alphanumeric() || c == '_' || c == '$' {
                *i += 1;
            } else {
                break;
            }
        }
        chars[start..*i].iter().collect()
    }

    fn read_ident_or_number(&self, chars: &[char], i: &mut usize) -> String {
        let start = *i;
        while *i < chars.len() {
            let c = chars[*i];
            if c.is_alphanumeric() || c == '_' || c == '$' {
                *i += 1;
            } else {
                break;
            }
        }
        chars[start..*i].iter().collect()
    }

    // ========================================================================
    // 辅助方法
    // ========================================================================

    fn read_identifier(&mut self) -> String {
        let start = self.stream.pos();
        while let Some(ch) = self.stream.peek_char() {
            if !ch.is_alphanumeric() && ch != '_' && ch != '$' {
                break;
            }
            self.stream.next_char();
        }
        let end = self.stream.pos();
        if let Some(content) = self.stream.get_content() {
            content[start..end].to_string()
        } else {
            String::new()
        }
    }

    fn read_to_line_end(&mut self) -> String {
        let start = self.stream.pos();
        while let Some(ch) = self.stream.peek_char() {
            if ch == '\n' {
                break;
            }
            self.stream.next_char();
        }
        let end = self.stream.pos();
        if let Some(content) = self.stream.get_content() {
            content[start..end].to_string()
        } else {
            String::new()
        }
    }

    #[allow(dead_code)]
    fn skip_to_line_end(&mut self) {
        while let Some(ch) = self.stream.peek_char() {
            if ch == '\n' {
                self.stream.next_char();
                break;
            }
            self.stream.next_char();
        }
    }

    fn find_include_file(&self, filename: &str) -> Option<PathBuf> {
        if let Some(current_path) = self.stream.file_mgr().get_path(self.current_file_id) {
            if let Some(parent) = current_path.parent() {
                let local = parent.join(filename);
                if local.exists() {
                    return Some(local);
                }
            }
        }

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

    fn stringify_tokens(
        tokens: &[Token],
        symbols: &mut SymbolPool<'a>,
    ) -> String {
        let mut out = String::new();
        for token in tokens {
            // 只用 TokenKind 的公开信息
            match &token.kind {
                TokenKind::Identifier(sym) => {
                    out.push_str(symbols.get_name(*sym));
                }
                TokenKind::IntegerLiteral(iv) => {
                    out.push_str(&iv.bits.to_string());
                }
                TokenKind::StringLiteral(sid) => {
                    out.push_str(symbols.strings().get(*sid));
                }
                // 其他 token：用 debug 表示，避免依赖私有细节
                _ => {
                    out.push_str(&format!("{:?}", token.kind));
                }
            }
            out.push(' ');
        }
        out.trim().to_string()
    }
}
