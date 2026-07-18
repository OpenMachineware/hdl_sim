extern crate hdlsim;

use hdlsim::base::{DroplessArena, FileMgr, StringPool, SymbolPool};
use hdlsim::lex::LexToken;
use hdlsim::lex::error::LexError;
use hdlsim::lex::token::{Token, TokenKind};
use std::path::PathBuf;

/// 闭包模式：把所有东西创建在同一个作用域里，用完就扔
pub fn with_lexer<F>(source: &str, include_paths: Vec<PathBuf>, mut f: F)
where
    F: FnMut(&mut LexToken),
{
    let arena = DroplessArena::new();
    let mut strings = StringPool::new(&arena);
    let mut fm = FileMgr::new();
    let mut symbols = SymbolPool::new(&mut strings);
    let file_id = fm.add_memory_file(
        std::path::PathBuf::from("test.sv"),
        source.to_string(),
    );
    let mut lt = LexToken::new(&mut fm, file_id, &mut symbols, include_paths);
    f(&mut lt);
}

#[derive(Debug)]
pub struct Tokens {
    pub tokens: Vec<Result<Token, LexError>>,
    pub errors: Vec<LexError>,
}

impl Tokens {
    pub fn collect(lt: &mut LexToken) -> Self {
        let tokens = std::iter::from_fn(|| lt.next_token()).collect();
        let errors = lt.take_errors();
        Self { tokens, errors }
    }

    pub fn assert_no_errors(&self) {
        assert!(self.errors.is_empty(), "Lex errors: {:?}", self.errors);
    }

    pub fn assert_last_is_eof(&self) {
        assert!(
            matches!(self.tokens.last(), Some(Ok(t)) if t.kind == TokenKind::Eof),
            "Last token is not EOF"
        );
    }
}
