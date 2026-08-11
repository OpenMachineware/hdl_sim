// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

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
