// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! Grammar helper methods.
//!
//! Provides basic operations such as eat, expect, peek, and checkpoint.

use crate::base::Span;
use crate::lex::token::{Token, TokenKind};
use crate::parser::error::{ParserError, ParserErrorKind};

/// Grammar helper trait.
pub trait Grammar {
    /// The token at the current position (borrowed).
    fn current(&self) -> &Token;

    /// The token kind at the current position.
    fn current_kind(&self) -> TokenKind;

    /// Look at the next token (without consuming it).
    fn peek(&self) -> Option<&Token>;

    /// Look at the next token kind.
    fn peek_kind(&self) -> Option<TokenKind>;

    /// Two-level lookahead: inspect the token kind at position next+1.
    fn peek_kind_2(&mut self) -> Option<TokenKind>;

    /// Check whether the current token is of the given kind.
    fn is(&self, kind: TokenKind) -> bool;

    /// Check whether the next token is of the given kind.
    fn is_next(&self, kind: TokenKind) -> bool;

    /// Consume the current token.
    fn bump(&mut self) -> Token;

    /// Consume the current token and return its span.
    fn bump_span(&mut self) -> Span;

    /// If the current token is of the given kind, consume it.
    fn eat(&mut self, kind: TokenKind) -> bool;

    /// Expect the current token to be of the given kind, else error.
    fn expect(&mut self, kind: TokenKind) -> Result<Token, ParserError>;

    /// Expect the current token to be one of the given kinds, else error.
    fn expect_one_of(
        &mut self,
        kinds: &[TokenKind],
    ) -> Result<Token, ParserError>;

    /// If the current token is of the given kind, consume it and return its
    /// span.
    fn eat_span(&mut self, kind: TokenKind) -> Option<Span>;

    /// Get the current span.
    fn current_span(&self) -> Span;

    /// Create an error.
    fn error(&self, kind: ParserErrorKind) -> ParserError;

    /// Create an error and expect certain tokens.
    fn error_expected(&self, expected: Vec<TokenKind>) -> ParserError;
}
