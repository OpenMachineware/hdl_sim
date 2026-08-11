// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! MIR - Mid-level Intermediate Representation (optimization layer)
//!
//! MIR is the unified intermediate representation, including:
//! - CFG construction (cfg)
//! - SSA construction (ssa) and destruction (unssa)
//! - Hierarchy scanning (scanner)
//! - Linear instruction sequence (inst)
//! - HIR → MIR lowering (builder)
//! - MIRPool container (pool)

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

/// Run the full MIR pipeline: HIR → CFG + SSA → MIR build → optimize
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

    // run MIR optimizations
    transform::run_mir_passes(&mut module);

    MIRPool::new(module, ctx)
}
