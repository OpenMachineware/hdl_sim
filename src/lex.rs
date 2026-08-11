// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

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
