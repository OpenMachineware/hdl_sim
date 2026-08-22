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

//! Error definitions for the Parser phase.

use crate::base::Span;
use crate::lex::token::TokenKind;

/// Parser phase error.
#[derive(Debug, Clone)]
pub struct ParserError {
    pub kind: ParserErrorKind,
    pub span: Span,
    pub context: ParserErrorContext,
}

/// Parser error context.
#[derive(Debug, Clone, Default)]
pub struct ParserErrorContext {
    pub current_token: Option<TokenKind>,
    pub expected_tokens: Vec<TokenKind>,
    pub note: Option<String>,
}

impl ParserError {
    pub fn new(kind: ParserErrorKind, span: Span) -> Self {
        ParserError { kind, span, context: ParserErrorContext::default() }
    }

    pub fn with_expected(mut self, expected: Vec<TokenKind>) -> Self {
        self.context.expected_tokens = expected;
        self
    }

    pub fn with_note(mut self, note: impl Into<String>) -> Self {
        self.context.note = Some(note.into());
        self
    }
}

/// Parser error kinds.
#[derive(Debug, Clone)]
pub enum ParserErrorKind {
    // ========================================================================
    // Token related
    // ========================================================================
    /// Unexpected token.
    UnexpectedToken {
        found: TokenKind,
    },
    /// Expected a token but reached EOF.
    UnexpectedEof {
        expected: Vec<TokenKind>,
    },
    /// Invalid token sequence.
    InvalidTokenSequence,

    // ========================================================================
    // Expression related
    // ========================================================================
    /// Expression parsing failed.
    InvalidExpression,
    /// Invalid operator.
    InvalidOperator {
        op: String,
    },
    /// Operator precedence error.
    PrecedenceError,
    /// Unclosed parenthesis.
    UnclosedParen,
    /// Unclosed bracket.
    UnclosedBracket,
    /// Unclosed brace.
    UnclosedBrace,

    // ========================================================================
    // Declaration related
    // ========================================================================
    /// Invalid module declaration.
    InvalidModuleDecl,
    /// Invalid interface declaration.
    InvalidInterfaceDecl,
    /// Invalid class declaration.
    InvalidClassDecl,
    /// Invalid function/task declaration.
    InvalidSubroutineDecl,
    /// Invalid type declaration.
    InvalidTypeDecl,
    InvalidProgramDecl,
    InvalidPackageDecl,

    // ========================================================================
    // Type related
    // ========================================================================
    /// Invalid type.
    InvalidType,
    /// Unknown type.
    UnknownType {
        name: String,
    },
    /// Invalid type parameter.
    InvalidTypeParam,

    // ========================================================================
    // Statement related
    // ========================================================================
    /// Invalid statement.
    InvalidStatement,
    /// Invalid control flow.
    InvalidControlFlow,
    /// Invalid assignment.
    InvalidAssignment,

    // ========================================================================
    // Syntax errors
    // ========================================================================
    /// Syntax error (generic).
    SyntaxError {
        message: String,
    },
    /// Missing separator.
    MissingSeparator {
        expected: char,
    },
    /// Extra token.
    ExtraToken {
        found: TokenKind,
    },
}

// ============================================================================
// ParserErrorCollector
// ============================================================================

/// Parser error collector.
#[derive(Debug, Clone, Default)]
pub struct ParserErrorCollector {
    errors: Vec<ParserError>,
    has_fatal: bool,
}

impl ParserErrorCollector {
    pub fn new() -> Self {
        ParserErrorCollector { errors: Vec::new(), has_fatal: false }
    }

    pub fn push(&mut self, error: ParserError) {
        self.errors.push(error);
    }

    pub fn is_empty(&self) -> bool {
        self.errors.is_empty()
    }

    pub fn len(&self) -> usize {
        self.errors.len()
    }

    pub fn iter(&self) -> impl Iterator<Item = &ParserError> {
        self.errors.iter()
    }

    pub fn into_errors(self) -> Vec<ParserError> {
        self.errors
    }

    pub fn has_fatal(&self) -> bool {
        self.has_fatal
    }
}
