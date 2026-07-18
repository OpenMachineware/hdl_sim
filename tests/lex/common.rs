extern crate hdlsim;

use hdlsim::base::{DroplessArena, FileMgr, StringPool, SymbolPool};
use hdlsim::lex::LexToken;
use hdlsim::lex::error::LexError;
use hdlsim::lex::token::{Token, TokenKind};
use std::cell::RefCell;
use std::path::PathBuf;

pub fn with_lexer<F>(source: &str, include_paths: Vec<PathBuf>, mut f: F)
where
    F: FnMut(&mut LexToken),
{
    let arena = DroplessArena::new();
    let mut strings = StringPool::new(&arena);
    let fm = RefCell::new(FileMgr::new());

    let file_id = fm
        .borrow_mut()
        .add_memory_file(PathBuf::from("test.sv"), source.to_string());

    let mut symbols = SymbolPool::new(&mut strings);
    let fm_ref = fm.borrow();
    let repo = fm_ref.repo();
    let mut lt = LexToken::new(&fm, repo, file_id, &mut symbols, include_paths);

    loop {
        f(&mut lt);
        if let Some((path, _span)) = lt.take_pending_include() {
            let base = repo
                .get_path(lt.current_file_id())
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or_else(|| PathBuf::from("."));
            let resolved =
                if path.is_absolute() { path } else { base.join(&path) };
            let content =
                std::fs::read_to_string(&resolved).unwrap_or_else(|e| {
                    panic!("include failed {:?}: {}", resolved, e)
                });
            let new_id = fm.borrow_mut().add_memory_file(resolved, content);
            lt.push_include_file(new_id);
        } else {
            break;
        }
    }
}

// Tokens 部分完全不变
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
