extern crate hdlsim;

use hdlsim::base::{DroplessArena, FileMgr, StringPool, SymbolPool};
use hdlsim::lex::LexToken;
use hdlsim::lex::error::LexError;
use hdlsim::lex::token::{Token, TokenKind};
use std::collections::HashMap;
use std::path::PathBuf;

pub fn with_lexer<F>(source: &str, extra_files: &[(&str, &str)], mut f: F)
where
    F: FnMut(&mut LexToken),
{
    let arena = DroplessArena::new();
    let mut strings = StringPool::new(&arena);
    let mut fm = FileMgr::new();

    let mut path_to_id: HashMap<PathBuf, hdlsim::base::FileId> = HashMap::new();
    for (path, content) in extra_files {
        let id = fm.add_memory_file(PathBuf::from(path), content.to_string());
        path_to_id.insert(PathBuf::from(path), id);
    }

    let file_id = fm.add_memory_file(
        PathBuf::from("test.sv"),
        source.to_string(),
    );

    let mut symbols = SymbolPool::new(&mut strings);
    let repo = fm.repo();
    let mut lt = LexToken::new(repo, file_id, &mut symbols, vec![]);

    loop {
        f(&mut lt);
        if let Some((path, _span)) = lt.pending_include().cloned() {
            if let Some(&id) = path_to_id.get(&path) {
                lt.clear_pending_include();
                lt.push_include_file(id);
            } else {
                panic!("include not pre-registered: {:?}", path);
            }
        } else {
            break;
        }
    }
}

#[derive(Debug)]
pub struct Tokens {
    #[allow(dead_code)]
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

    #[allow(dead_code)]
    pub fn assert_last_is_eof(&self) {
        assert!(
            matches!(self.tokens.last(), Some(Ok(t)) if t.kind == TokenKind::Eof),
            "Last token is not EOF"
        );
    }
}
