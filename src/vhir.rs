//! VHIR - Verilog Hardware Intermediate Representation
//!
//! VHIR 是硬件设计的中间表示层，位于 AST 和 HIR 之间。
//!
//! 设计原则：
//! 1. 语言无关：屏蔽 Verilog、VHDL、Chisel 的语法差异
//! 2. Sea of Nodes：节点一旦分配永不移动，变换通过添加新节点 + 重定向边实现
//! 3. 独立内存池：VHIR 使用独立的 DroplessArena，与 AST 分离
//! 4. 共享 ID 体系：NodeId 全局唯一，跨所有 VHIR 节点

pub mod builder;
pub mod node;
pub mod pool;

pub use builder::VHIRBuilder;
pub use node::{
    BinaryOpKind, ConstValue, EdgeKind, NodeId, PortDirection, UnaryOpKind,
    VHIRConnection, VHIREvent, VHIRExpr, VHIRKind, VHIRLogic, VHIRModule,
    VHIRNode, VHIRPort, VHIRSignal, VHIRStmt,
};
pub use pool::VHIRPool;
