//! VHIR - Verilog Hardware Intermediate Representation
//!
//! VHIR 是硬件设计的中间表示层，位于 AST 和 HIR 之间（gcc 中 generic 的角色）。
//!
//! 设计原则：
//! 1. 语言无关：屏蔽 SystemVerilog / VHDL / Chisel 的语法差异（LangTag 标注）
//! 2. Sea of Nodes：节点无 NodeId 字段，边走全局边池，变换通过新增节点 + 重定向边
//! 3. 独立内存池：IRPool 自拥有（Vec-backed），与 AST Arena 完全解耦，
//!    sema 之后 AST 可整体释放，VHIR 及后续 IR 常驻同一内存池
//! 4. 时间感知：Delay / EventControl / Wait / Fork / Join 一等公民，
//!    保留 event-driven 语义，为 MIR JIT 和 LIR C++ 翻译打基础
//! 5. 4 态就绪：ConstValue 内联 X/Z，TypeId 内联节点，simulator 后续按
//!    value + xz_mask 方案运算（SIMD 友好的 2bit 编码）
//! 6. 无 unsafe：纯 Vec 索引，内存安全由类型系统保证

pub mod builder;
pub mod node;
pub mod pool;
pub mod scanner;

pub use builder::VHIRBuilder;
pub use node::{
    AssignKind, BinaryOpKind, CaseStyle, ConstValue, EdgeKind, EdgeRange,
    IRKind, IRNode, JoinKind, JumpKind, LangTag, LoopKind, NodeId,
    PortDirection, ProcessKind, UnaryOpKind,
};
pub use pool::{
    IRPool, OptPool, PoolReader, ProcessSubPool, resolve_control_in,
    resolve_data_in, resolve_is_dead, resolve_kind,
};
pub use scanner::{
    HierarchyScanner, InstanceInfo, ModuleHierarchy, PortInfo, SignalInfo,
};
