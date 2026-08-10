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

pub use builder::MIRBuilder;
pub use cpp_gen::CPPGenerator;
pub use inst::{BlockId, MIRBlock, MIRFunction, MIRInst, MIRModule, ValueId};
pub use jit::Interpreter;
pub use opt::{MIROptResult, MIROptimizer};

use crate::base::SymbolId;
use crate::hir::scanner::CFGInfo;
use crate::vhir::OptPool;

/// 运行完整的 MIR 流水线：HIR CFG → MIR 构建 → 优化
pub fn run_mir_pipeline(
    pool: &OptPool<'_>,
    cfg_infos: &[CFGInfo],
    ssa_info: Option<&crate::hir::ssa::SSAInfo>,
) -> MIRModule {
    let mut module = MIRModule::new();
    let mut builder = MIRBuilder::new();

    for cfg in cfg_infos {
        let proc_name = SymbolId(cfg.process_node.0 as u32);
        let func = builder.build_from_cfg(pool, cfg, ssa_info, proc_name);
        module.add_function(func);
    }

    // 运行 MIR 优化
    let mut optimizer = MIROptimizer::new();
    optimizer.optimize(&mut module);

    module
}
