//! Lex 阶段 - 完整的 SystemVerilog 词法分析

pub mod char_stream;
pub mod error;
pub mod lexer;
pub mod preprocessor;
pub mod token;

pub use char_stream::CharStream;
pub use error::{LexError, LexErrorCollector, LexErrorKind, NumberErrorKind};
pub use lexer::{Lexer, LexerState};
pub use preprocessor::Preprocessor;
pub use token::{IntegerBase, IntegerValue, Token, TokenKind, Trivia};
