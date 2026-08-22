// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu & HDLSim Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later
//
// This file is part of hdl_sim.
//
// hdl_sim is free software: you can redistribute it and/or modify
// it under the terms of the GNU Affero General Public License as
// published by the Free Software Foundation, either version 3 of
// the License, or (at your option) any later version.
//
// hdl_sim is also available under a commercial license.
// See COMMERCIAL-LICENSE.md for details.
// For commercial licensing inquiries, please contact the author.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
// GNU Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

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
