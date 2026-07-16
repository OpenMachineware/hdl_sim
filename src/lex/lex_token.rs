//! LexToken - 词法分析主控制器

use crate::base::{FileId, FileMgr, Span, SymbolPool};
use crate::lex::char_stream::CharStream;
use crate::lex::error::LexError;
use crate::lex::lexer::Lexer;
use crate::lex::preprocessor::{MacroCall, Preprocessor, PreprocessResult};
use crate::lex::token::{Token, TokenKind};

use std::path::PathBuf;

pub struct LexToken<'a> {
    stream: CharStream<'a>,
    preprocessor: Preprocessor,
    lexer: Lexer,
    symbols: &'a mut SymbolPool<'a>,  // 唯一持有者

    text_buffer: Vec<String>,
    current_text: String,
    current_pos: usize,
    token_buffer: Vec<Token>,
    eof: bool,
    errors: Vec<LexError>,
}

impl<'a> LexToken<'a> {
    pub fn new(
        file_mgr: &'a FileMgr,
        file_id: FileId,
        symbols: &'a mut SymbolPool<'a>,
        include_paths: Vec<PathBuf>,
    ) -> Self {
        let stream = CharStream::new(file_mgr, file_id);
        let preprocessor = Preprocessor::new(include_paths);
        let lexer = Lexer::new();

        LexToken {
            stream,
            preprocessor,
            lexer,
            symbols,
            text_buffer: Vec::new(),
            current_text: String::new(),
            current_pos: 0,
            token_buffer: Vec::new(),
            eof: false,
            errors: Vec::new(),
        }
    }

    pub fn next_token(&mut self) -> Option<Result<Token, LexError>> {
        if let Some(token) = self.token_buffer.pop() {
            return Some(Ok(token));
        }

        while self.current_pos < self.current_text.len() {
            let remaining = &self.current_text[self.current_pos..];
            let chars: Vec<char> = remaining.chars().collect();

            if chars.is_empty() {
                break;
            }

            let mut skip = 0;
            while skip < chars.len() && chars[skip].is_whitespace() {
                skip += 1;
            }
            if skip > 0 {
                self.current_pos += skip;
                if self.current_pos >= self.current_text.len() {
                    break;
                }
                continue;
            }

            // 传入 &mut self.symbols
            if let Some((token, consumed)) = self.lexer.tokenize_single_token(&chars, 0, self.symbols) {
                self.current_pos += consumed;
                return Some(Ok(token));
            } else {
                self.current_pos += 1;
            }
        }

        self.load_next_text()
    }

    fn load_next_text(&mut self) -> Option<Result<Token, LexError>> {
        if let Some(text) = self.text_buffer.pop() {
            self.current_text = text;
            self.current_pos = 0;
            return self.next_token();
        }

        // 传入 &mut self.symbols
        match self.preprocessor.next(&mut self.stream, self.symbols) {
            PreprocessResult::Text(text, _span) => {
                self.current_text = text;
                self.current_pos = 0;
                self.next_token()
            }
            PreprocessResult::MacroDef => {
                self.load_next_text()
            }
            PreprocessResult::IfdefStart => {
                self.load_next_text()
            }
            PreprocessResult::IfdefEnd => {
                self.load_next_text()
            }
            PreprocessResult::Include(path, _span) => {
                self.handle_include(path);
                self.load_next_text()
            }
            PreprocessResult::MacroCall(call) => {
                self.handle_macro_call(call);
                self.load_next_text()
            }
            PreprocessResult::Eof => {
                self.eof = true;
                Some(Ok(Token::eof()))
            }
            PreprocessResult::Error(err) => {
                self.errors.push(err.clone());
                Some(Err(err))
            }
        }
    }

    fn handle_macro_call(&mut self, call: MacroCall) {
        // 传入 &mut self.symbols
        let expanded = self.preprocessor.expand_macro(&call, self.symbols);
        if !self.current_text.is_empty() && self.current_pos < self.current_text.len() {
            let remaining = self.current_text[self.current_pos..].to_string();
            self.text_buffer.push(remaining);
        }
        self.text_buffer.push(expanded);
        self.current_text = String::new();
        self.current_pos = 0;
    }

    fn handle_include(&mut self, _path: PathBuf) {
        // TODO: 实现 include 文件加载
    }

    pub fn errors(&self) -> &[LexError] {
        &self.errors
    }

    pub fn take_errors(&mut self) -> Vec<LexError> {
        std::mem::take(&mut self.errors)
    }

    pub fn is_eof(&self) -> bool {
        self.eof
    }
}

// ============================================================================
// Token 扩展
// ============================================================================

impl Token {
    pub fn eof() -> Self {
        Token::new(TokenKind::Eof, Span::new(crate::base::FileId::INVALID, 0, 0))
    }
}
