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
