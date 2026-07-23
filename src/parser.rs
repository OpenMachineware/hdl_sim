//! SystemVerilog Parser - 递归下降解析器
//!
//! 职责：
//! 1. 从 Lex 层获取 Token 流
//! 2. 根据语法规则构建 AST
//! 3. 语法错误检测和报告
//! 4. 不进行任何语义分析（类型检查、符号绑定等留给 Sema 阶段）

pub mod error;
pub mod grammar;
pub mod parser;
pub mod precedence;

pub use error::{ParserError, ParserErrorKind};
pub use grammar::Grammar;
pub use parser::Parser;
