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

//! LIRPool — the top-level LIR container.
//!
//! Owns all LIR modules and provides the shared `GlobalContext` handle.
//! Stores a back-link from every LIR cell to its originating MIR
//! instruction for diagnostics and incremental re-lowering.

use std::sync::Arc;

use crate::base::global::GlobalContext;
use crate::lir::cell::{CellId, WireId};
use crate::lir::module::LIRModule;
use crate::mir::inst::ValueId;

// ============================================================================
// MIR → LIR origin tracking
// ============================================================================

/// Identifies a single MIR instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MIRRef {
    pub func: usize,
    pub value: ValueId,
}

/// Maps LIR cells back to their source MIR instructions.
pub type MirOriginMap = rustc_hash::FxHashMap<CellId, MIRRef>;

/// Maps LIR cells back to their source MIR instructions.
pub type MirToWireMap = rustc_hash::FxHashMap<MIRRef, WireId>;

// ============================================================================
// LIRPool
// ============================================================================

/// Top-level container for all LIR modules.
///
/// After MIR→LIR lowering completes, `LIRPool` holds the full technology-
/// independent netlist.  From here optimisation passes transform the graph
/// before serialisation to RTLIL / FIRRTL.
#[derive(Debug)]
pub struct LIRPool {
    /// Shared read-only context (string/type/source lookups).
    pub ctx: Arc<GlobalContext>,
    /// All modules, indexed by module index.
    pub modules: Vec<LIRModule>,
}

impl LIRPool {
    pub fn new(ctx: Arc<GlobalContext>) -> Self {
        LIRPool { ctx, modules: Vec::new() }
    }

    pub fn add_module(&mut self, module: LIRModule) -> usize {
        let idx = self.modules.len();
        self.modules.push(module);
        idx
    }

    pub fn module(&self, idx: usize) -> Option<&LIRModule> {
        self.modules.get(idx)
    }

    pub fn module_mut(&mut self, idx: usize) -> Option<&mut LIRModule> {
        self.modules.get_mut(idx)
    }

    pub fn num_modules(&self) -> usize {
        self.modules.len()
    }
}
