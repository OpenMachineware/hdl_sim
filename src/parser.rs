// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jia Liu

//! SystemVerilog Parser - recursive-descent parser
//!
//! Responsibilities:
//! 1. Obtain a Token stream from the Lex layer
//! 2. Build an AST according to grammar rules
//! 3. Syntax error detection and reporting
//! 4. No semantic analysis (type checking, symbol binding, etc.
//!    are deferred to the Sema phase)

pub mod error;
pub mod grammar;
pub mod parser;
pub mod precedence;

pub use error::{ParserError, ParserErrorKind};
pub use grammar::Grammar;
pub use parser::Parser;
