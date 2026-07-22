extern crate hdlsim;
use hdlsim::base::{DroplessArena, FileMgr, StringPool, SymbolPool};
use hdlsim::lex::LexToken;
use hdlsim::lex::error::LexError;
use hdlsim::lex::token::{Token, TokenKind};
use std::collections::HashMap;
use std::path::PathBuf;

pub fn with_lexer<F>(source: &str, extra_files: &[(&str, &str)], mut f: F)
where
    F: FnMut(&mut LexToken, &HashMap<PathBuf, hdlsim::base::FileId>),
{
    let arena = DroplessArena::new();
    let mut strings = StringPool::new(&arena);
    let mut fm = FileMgr::new();
    let mut path_to_id: HashMap<PathBuf, hdlsim::base::FileId> = HashMap::new();
    for (path, content) in extra_files {
        let id = fm.add_memory_file(PathBuf::from(path), content.to_string());
        path_to_id.insert(PathBuf::from(path), id);
    }
    let file_id =
        fm.add_memory_file(PathBuf::from("test.sv"), source.to_string());
    let mut symbols = SymbolPool::new(&mut strings);
    let repo = fm.repo();
    let mut lt = LexToken::new(repo, file_id, &mut symbols);

    f(&mut lt, &path_to_id);
}

#[derive(Debug)]
pub struct Tokens {
    pub tokens: Vec<Result<Token, LexError>>,
    pub errors: Vec<LexError>,
}

impl Tokens {
    pub fn collect<F>(lt: &mut LexToken, mut resolve: F) -> Self
    where
        F: FnMut(&PathBuf) -> Option<hdlsim::base::FileId>,
    {
        let tokens =
            std::iter::from_fn(|| lt.next_token_drive(&mut resolve)).collect();
        let errors = lt.take_errors();
        Self { tokens, errors }
    }

    #[allow(dead_code)]
    /// 不需要处理 include 的简易收集（无 include 的测试用这个）
    pub fn collect_simple(lt: &mut LexToken) -> Self {
        Self::collect(lt, |_| None)
    }

    #[allow(dead_code)]
    pub fn assert_no_errors(&self) {
        assert!(self.errors.is_empty(), "Lex errors: {:?}", self.errors);
    }

    pub fn assert_last_is_eof(&self) {
        assert!(
            matches!(self.tokens.last(), Some(Ok(t)) if t.kind == TokenKind::Eof),
            "Last token is not EOF, tokens={:?}",
            self.tokens
                .iter()
                .filter_map(|t| t.as_ref().ok())
                .collect::<Vec<_>>()
        );
    }
}
