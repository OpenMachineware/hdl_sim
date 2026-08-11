// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! LIRBuilder — MIR → LIR lowering.
//!
//! Translates MIR instructions into technology-independent hardware cells.
//! This is the bridge between the simulation IR and the synthesis netlist.
//!
//! For now this is a scaffolding stub; full lowering will be implemented
//! once the MIR and LIR pools are stable.

use std::sync::Arc;

use crate::base::global::GlobalContext;
use crate::lir::module::LIRModule;
use crate::lir::pool::LIRPool;
use crate::mir::inst::MIRModule;

/// Builds `LIRPool` from `MIRPool`.
pub struct LIRBuilder {
    ctx: Arc<GlobalContext>,
    modules: Vec<LIRModule>,
}

impl LIRBuilder {
    pub fn new(ctx: Arc<GlobalContext>) -> Self {
        LIRBuilder { ctx, modules: Vec::new() }
    }

    /// Stub: lowers a single MIR module into one or more LIR modules.
    ///
    /// Returns the completed `LIRPool`.
    pub fn lower(_mir: &MIRModule, ctx: Arc<GlobalContext>) -> LIRPool {
        let builder = LIRBuilder::new(ctx);
        builder.finish()
    }

    /// Consume builder and return the populated `LIRPool`.
    pub fn finish(self) -> LIRPool {
        let mut pool = LIRPool::new(self.ctx);
        for module in self.modules {
            pool.add_module(module);
        }
        pool
    }
}
