//! MIR - 中间表示（优化层）
//!
//! MIR 是统一的中间表示，包含：
//! - CFG 构建（cfg）
//! - SSA 构造（ssa）与销毁（unssa）
//! - 层级扫描（scanner）
//! - 线性指令序列（inst）
//! - HIR → MIR 降级（builder）
//! - MIRPool 容器（pool）

pub mod builder;
pub mod cfg;
pub mod inst;
pub mod pool;
pub mod scanner;
pub mod ssa;
pub mod unssa;

pub use builder::MIRBuilder;
pub use inst::{BlockId, MIRBlock, MIRFunction, MIRInst, MIRModule, ValueId};
pub use pool::MIRPool;

use std::sync::Arc;

use crate::base::SymbolId;
use crate::base::global::GlobalContext;
use crate::hir::OptPool;
use crate::transform;

/// 运行完整的 MIR 流水线：HIR → CFG + SSA → MIR 构建 → 优化
pub fn run_mir_pipeline(
    pool: &OptPool<'_>,
    cfg_infos: &[scanner::CFGInfo],
    ssa_info: Option<&ssa::SSAInfo>,
    ctx: Arc<GlobalContext>,
) -> MIRPool {
    let mut module = MIRModule::new();
    let mut builder = MIRBuilder::new();

    for cfg in cfg_infos {
        if let Some(ssa) = ssa_info {
            let proc_name = SymbolId(cfg.process_node.0 as u32);
            let func = builder.build_from_cfg(pool, cfg, Some(ssa), proc_name);
            module.add_function(func);
        } else {
            let proc_name = SymbolId(cfg.process_node.0 as u32);
            let func = builder.build_from_cfg(pool, cfg, None, proc_name);
            module.add_function(func);
        }
    }

    // 运行 MIR 优化
    transform::run_mir_passes(&mut module);

    MIRPool::new(module, ctx)
}
