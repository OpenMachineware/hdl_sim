// tests/lex_tests.rs
//! 词法分析器集成测试入口

mod common;
pub use common::*;

#[path = "lex/verilog_basic.rs"]
mod verilog_basic;

#[path = "lex/systemverilog_basic.rs"]
mod systemverilog_basic;

#[path = "lex/preprocessor.rs"]
mod preprocessor;

#[path = "lex/include.rs"]
mod include;
