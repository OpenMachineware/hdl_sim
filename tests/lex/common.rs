// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu & HDLSim Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later
//
// This file is part of hdl_sim.
//
// hdl_sim is free software: you can redistribute it and/or modify
// it under the terms of the GNU Affero General Public License as
// published by the Free Software Foundation, either version 3 of
// the License, or (at your option) any later version.
//
// hdl_sim is also available under a commercial license.
// See COMMERCIAL-LICENSE.md for details.
// For commercial licensing inquiries, please contact the author.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
// GNU Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

extern crate hdlsim;
use hdlsim::base::{SourceDb, StringPool, SymbolPool};
use hdlsim::lex::LexToken;
use hdlsim::lex::error::{LexError, LexErrorKind};
use hdlsim::lex::token::{Token, TokenKind};
use std::collections::HashMap;
use std::path::PathBuf;

pub fn with_lexer<F>(source: &str, extra_files: &[(&str, &str)], mut f: F)
where
    F: FnMut(&mut LexToken, &HashMap<PathBuf, hdlsim::base::FileId>),
{
    let mut strings = StringPool::new();
    let mut db = SourceDb::new();
    let mut path_to_id: HashMap<PathBuf, hdlsim::base::FileId> = HashMap::new();
    for (path, content) in extra_files {
        let id = db.add_memory_file(PathBuf::from(path), content.to_string());
        path_to_id.insert(PathBuf::from(path), id);
    }
    let file_id =
        db.add_memory_file(PathBuf::from("test.sv"), source.to_string());
    let mut symbols = SymbolPool::new(&mut strings);
    let mut lt = LexToken::new(&db, file_id, &mut symbols);

    f(&mut lt, &path_to_id);
}

/// Simplified: test helper for single file without include
pub fn lex_simple(source: &str) -> Tokens {
    let mut tokens = None;
    with_lexer(source, &[], |lt, _| {
        tokens = Some(Tokens::collect_simple(lt));
    });
    tokens.unwrap()
}

/// Test helper with include resolution
pub fn lex_with_includes<F>(
    source: &str,
    extra_files: &[(&str, &str)],
    mut resolve: F,
) -> Tokens
where
    F: FnMut(&PathBuf) -> Option<hdlsim::base::FileId>,
{
    let mut tokens = None;
    with_lexer(source, extra_files, |lt, _| {
        tokens = Some(Tokens::collect(lt, &mut resolve));
    });
    tokens.unwrap()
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
    /// Simple collection without include handling (use for non-include tests)
    pub fn collect_simple(lt: &mut LexToken) -> Self {
        Self::collect(lt, |_| None)
    }

    #[allow(dead_code)]
    pub fn assert_no_errors(&self) {
        assert!(self.errors.is_empty(), "Lex errors: {:?}", self.errors);
    }

    /// Assert that errors contain one matching the given kind
    /// (ignoring runtime field differences)
    #[allow(dead_code)]
    pub fn assert_has_error_kind(&self, expected: &LexErrorKind) {
        let matches_expected = |actual: &LexErrorKind| -> bool {
            match (expected, actual) {
                (
                    LexErrorKind::MacroArgCountMismatch { .. },
                    LexErrorKind::MacroArgCountMismatch { .. },
                ) => true,
                (
                    LexErrorKind::MacroRecursiveDef { .. },
                    LexErrorKind::MacroRecursiveDef { .. },
                ) => true,
                (
                    LexErrorKind::PreprocessorDirectiveInMacro { .. },
                    LexErrorKind::PreprocessorDirectiveInMacro { .. },
                ) => true,
                (
                    LexErrorKind::MacroExpandsToInclude { .. },
                    LexErrorKind::MacroExpandsToInclude { .. },
                ) => true,
                (
                    LexErrorKind::MacroExpansionDepthExceeded { .. },
                    LexErrorKind::MacroExpansionDepthExceeded { .. },
                ) => true,
                (
                    LexErrorKind::MacroRedefined { .. },
                    LexErrorKind::MacroRedefined { .. },
                ) => true,
                (
                    LexErrorKind::UndefinedMacro { .. },
                    LexErrorKind::UndefinedMacro { .. },
                ) => true,
                (
                    LexErrorKind::UnknownPreprocessorDirective { .. },
                    LexErrorKind::UnknownPreprocessorDirective { .. },
                ) => true,
                (
                    LexErrorKind::IncludeFileNotFound { .. },
                    LexErrorKind::IncludeFileNotFound { .. },
                ) => true,
                (
                    LexErrorKind::InvalidCharacter { .. },
                    LexErrorKind::InvalidCharacter { .. },
                ) => true,
                (
                    LexErrorKind::InvalidOperator { .. },
                    LexErrorKind::InvalidOperator { .. },
                ) => true,
                (
                    LexErrorKind::NumberParseError(_),
                    LexErrorKind::NumberParseError(_),
                ) => true,
                (
                    LexErrorKind::InvalidEscapeSequence { .. },
                    LexErrorKind::InvalidEscapeSequence { .. },
                ) => true,
                (
                    LexErrorKind::MismatchedConditionalCompilation,
                    LexErrorKind::MismatchedConditionalCompilation,
                ) => true,
                (
                    LexErrorKind::UnclosedString,
                    LexErrorKind::UnclosedString,
                ) => true,
                (
                    LexErrorKind::UnclosedMacroCall,
                    LexErrorKind::UnclosedMacroCall,
                ) => true,
                (
                    LexErrorKind::UnclosedEscapedIdentifier,
                    LexErrorKind::UnclosedEscapedIdentifier,
                ) => true,
                (
                    LexErrorKind::UnclosedBlockComment,
                    LexErrorKind::UnclosedBlockComment,
                ) => true,
                (
                    LexErrorKind::UnclosedGroup { .. },
                    LexErrorKind::UnclosedGroup { .. },
                ) => true,
                (
                    LexErrorKind::InvalidEscapedIdentifier,
                    LexErrorKind::InvalidEscapedIdentifier,
                ) => true,
                (
                    LexErrorKind::InvalidSystemName,
                    LexErrorKind::InvalidSystemName,
                ) => true,
                (
                    LexErrorKind::InvalidTimescale,
                    LexErrorKind::InvalidTimescale,
                ) => true,
                (
                    LexErrorKind::UnexpectedMacroArguments,
                    LexErrorKind::UnexpectedMacroArguments,
                ) => true,
                (
                    LexErrorKind::InvalidMacroArgument { .. },
                    LexErrorKind::InvalidMacroArgument { .. },
                ) => true,
                _ => false,
            }
        };
        assert!(
            self.errors.iter().any(|e| matches_expected(&e.kind)),
            "Expected error matching {:?}, but got errors: {:?}",
            expected,
            self.errors
        );
    }

    /// Assert error count
    #[allow(dead_code)]
    pub fn assert_error_count(&self, expected_count: usize) {
        assert_eq!(
            self.errors.len(),
            expected_count,
            "Expected {} errors, got {:?}",
            expected_count,
            self.errors
        );
    }

    /// Get all successful token kinds (skipping Err and Eof)
    #[allow(dead_code)]
    pub fn token_kinds(&self) -> Vec<TokenKind> {
        self.tokens
            .iter()
            .filter_map(|t| t.as_ref().ok())
            .filter(|t| t.kind != TokenKind::Eof)
            .map(|t| t.kind.clone())
            .collect()
    }

    /// Assert token sequence (excluding Eof)
    #[allow(dead_code)]
    pub fn assert_token_kinds(&self, expected: &[TokenKind]) {
        let actual = self.token_kinds();
        assert_eq!(actual, expected, "Token kinds mismatch");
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
