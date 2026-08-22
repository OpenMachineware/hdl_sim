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

//! Lex phase - complete SystemVerilog lexical analysis

pub mod char_stream;
pub mod error;
pub mod lex_token;
pub mod lexer;
pub mod preprocessor;
pub mod token;

pub use char_stream::CharStream;
pub use error::{LexError, LexErrorCollector, LexErrorKind, NumberErrorKind};
pub use lex_token::LexToken;
pub use lexer::Lexer;
pub use preprocessor::{
    MacroCall, MacroDef, MacroExpansionState, PreprocessResult, Preprocessor,
};
pub use token::{
    IntegerBase, IntegerValue, TimeUnit, TimeValue, Token, TokenKind, Trivia,
};
