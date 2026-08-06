//! 语义分析 (Semantic Analysis)
//!
//! 职责：
//! 1. 类型解析：将 AstType 解析为 TypePool 中的 TypeId
//! 2. 符号解析：将 AstIdentifier 绑定到 SymbolPool 中的 SymbolId
//! 3. 类型检查：检查运算符操作数类型是否匹配
//! 4. 构建 VHIR 的前置信息
//!
//! 所有语义错误通过 SemaError 收集，在进入 VHIR 之前必须全部处理

pub mod context;
pub mod error;
pub mod resolver;
pub mod visitor;

pub use context::SemaContext;
pub use error::{SemaError, SemaErrorCollector, SemaErrorKind};
pub use resolver::TypeResolver;
pub use visitor::SemaVisitor;
