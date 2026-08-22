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

//! MIRPool — top-level container for the MIR layer.
//!
//! Wraps `MIRModule` with the shared `GlobalContext` and maintains
//! a back-link from MIR instructions to their source HIR nodes for
//! diagnostics and incremental compilation.

use std::sync::Arc;

use rustc_hash::FxHashMap;

use crate::base::global::GlobalContext;
use crate::hir::NodeId;
use crate::mir::inst::{MIRModule, ValueId};

/// Pool owning all MIR data for a compilation unit.
#[derive(Debug)]
pub struct MIRPool {
    /// The MIR module tree.
    pub module: MIRModule,
    /// Shared read-only context.
    pub ctx: Arc<GlobalContext>,
    /// Source HIR node for each MIR value: `ValueId → NodeId`.
    ///
    /// Populated during HIR→MIR lowering.  `None` for compiler-generated
    /// values that have no direct HIR source.
    pub hir_origin: FxHashMap<ValueId, NodeId>,
}

impl MIRPool {
    pub fn new(module: MIRModule, ctx: Arc<GlobalContext>) -> Self {
        MIRPool { module, ctx, hir_origin: FxHashMap::default() }
    }

    /// Record that `value` was lowered from `hir_node`.
    #[inline]
    pub fn record_origin(&mut self, value: ValueId, hir_node: NodeId) {
        self.hir_origin.insert(value, hir_node);
    }

    /// Look up the HIR node that produced a given MIR value.
    #[inline]
    pub fn origin_of(&self, value: ValueId) -> Option<NodeId> {
        self.hir_origin.get(&value).copied()
    }
}
