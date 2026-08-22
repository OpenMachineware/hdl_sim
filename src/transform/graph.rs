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

//! Graph-level optimization passes (Sea-of-Nodes graph transformations)

pub mod combine;
pub mod cond_const_prop;
pub mod const_prop;
pub mod copy_prop;
pub mod dce;
pub mod dead_assign;
pub mod gvn;
pub mod licm;
pub mod simplify;

use crate::hir::node::{ConstValue, IRKind, NodeId};
use crate::hir::pool::OptPool;

/// Result of a Graph pass run
#[derive(Debug, Clone, Default)]
pub struct GraphPassResult {
    pub nodes_changed: usize,
}

/// Graph pass context
#[derive(Debug, Clone)]
pub struct GraphPassContext {
    pub block_nodes: Vec<(NodeId, Vec<NodeId>)>,
}

/// Graph pass statistics
#[derive(Debug, Default, Clone)]
pub struct GraphPassStats {
    pub const_prop: usize,
    pub copy_prop: usize,
    pub simplify: usize,
    pub combine: usize,
    pub dce: usize,
    pub dead_assign: usize,
    pub cond_const_prop: usize,
    pub licm: usize,
    pub gvn: usize,
    pub changed: bool,
}

impl GraphPassStats {
    pub fn has_any(&self) -> bool {
        self.const_prop > 0
            || self.copy_prop > 0
            || self.simplify > 0
            || self.combine > 0
            || self.dce > 0
            || self.dead_assign > 0
            || self.cond_const_prop > 0
            || self.licm > 0
            || self.gvn > 0
    }
}

/// Trait for graph optimization passes
pub trait GraphPass {
    fn name(&self) -> &str;
    fn run(
        &mut self,
        pool: &mut OptPool,
        ctx: &GraphPassContext,
    ) -> GraphPassResult;
}

/// Helper: extract the integer constant value
pub fn int_value(kind: &IRKind) -> Option<u64> {
    match kind {
        IRKind::Const { value: ConstValue::Int(v), .. } => Some(*v),
        _ => None,
    }
}

/// Helper: check whether it is the constant 0
pub fn is_const_zero(kind: &IRKind) -> bool {
    int_value(kind) == Some(0)
}

/// Helper: check whether it is the constant 1
pub fn is_const_one(kind: &IRKind) -> bool {
    int_value(kind) == Some(1)
}

/// Helper: check whether it is a constant (any value)
pub fn is_const(kind: &IRKind) -> bool {
    matches!(kind, IRKind::Const { .. })
}

/// Helper: check whether it has side effects
pub fn has_side_effect(kind: &IRKind) -> bool {
    matches!(
        kind,
        IRKind::Assign { .. } | IRKind::ContinuousAssign | IRKind::Call { .. }
    )
}

/// Helper: redirect all references to `old` to `new`
pub fn redirect_uses(pool: &mut OptPool, old: NodeId, new: NodeId) {
    let ids: Vec<NodeId> = pool.iter_ids().collect();
    for id in ids {
        if pool.is_dead(id) || id == old {
            continue;
        }
        let data_len = pool.data_in_len(id);
        for i in 0..data_len {
            if pool.data_in(id)[i] == old {
                pool.set_data_in_at(id, i, new);
            }
        }
        let ctrl_len = pool.control_in_len(id);
        for i in 0..ctrl_len {
            if pool.control_in(id)[i] == old {
                pool.set_control_in_at(id, i, new);
            }
        }
    }
}

/// Run all graph-level optimizations
pub fn run_all(pool: &mut OptPool) -> GraphPassStats {
    let mut stats = GraphPassStats::default();
    let ctx = GraphPassContext { block_nodes: Vec::new() };

    for _ in 0..3 {
        let r = const_prop::ConstProp::default().run(pool, &ctx);
        if r.nodes_changed > 0 {
            stats.const_prop += r.nodes_changed;
        }
        let r = copy_prop::CopyProp::default().run(pool, &ctx);
        if r.nodes_changed > 0 {
            stats.copy_prop += r.nodes_changed;
        }
        let r = simplify::SimplifyPass::default().run(pool, &ctx);
        if r.nodes_changed > 0 {
            stats.simplify += r.nodes_changed;
        }
        let r = combine::Combiner::new().run(pool, &ctx);
        if r.nodes_changed > 0 {
            stats.combine += r.nodes_changed;
        }
        let r = dce::DCEPass::default().run(pool, &ctx);
        if r.nodes_changed > 0 {
            stats.dce += r.nodes_changed;
        }
        let r = dead_assign::DeadAssignElim::default().run(pool, &ctx);
        if r.nodes_changed > 0 {
            stats.dead_assign += r.nodes_changed;
        }
    }

    let r = cond_const_prop::CondConstProp::default().run(pool, &ctx);
    stats.cond_const_prop += r.nodes_changed;
    let r = licm::LICMPass::default().run(pool, &ctx);
    stats.licm += r.nodes_changed;
    let r = gvn::GVNPass::default().run(pool, &ctx);
    stats.gvn += r.nodes_changed;

    stats.changed = stats.has_any();
    stats
}
