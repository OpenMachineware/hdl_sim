//! MIR - 中间表示（执行层）
//!
//! MIR 是 HIR（SSA + CFG）降级后的线性指令序列，
//! 用于 JIT 解释执行和 C++ 代码生成。
//!
//! 模块组成：
//! - inst: MIR 指令定义
//! - builder: HIR → MIR 降级
//! - opt: MIR 优化 (死值消除、常量折叠、指令合并、分支简化)
//! - cpp_gen: MIR → C++ 代码生成
//! - jit: JIT 解释器

pub mod builder;
pub mod cpp_gen;
pub mod inst;
pub mod jit;
pub mod opt;

// 重新导出核心类型
pub use builder::MIRBuilder;
pub use cpp_gen::CPPGenerator;
pub use inst::{BlockId, MIRBlock, MIRFunction, MIRInst, MIRModule, ValueId};
pub use jit::Interpreter;
pub use opt::{MIROptResult, MIROptimizer};

/// 运行完整的 MIR 流水线：构建 → 优化 → 输出
pub fn run_mir_pipeline(
    reader: &crate::vhir::pool::PoolReader,
    cfg_infos: &[crate::hir::CFGInfo],
    types: &crate::base::type_pool::TypePool,
) -> MIRModule {
    let mut module = builder::build_mir_from_hir(reader, cfg_infos, types);
    let mut optimizer = MIROptimizer::new();
    optimizer.optimize(&mut module);
    module
}
