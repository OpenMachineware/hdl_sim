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

//! Global value numbering (GVN)

use super::{GraphPass, GraphPassContext, GraphPassResult, redirect_uses};
use crate::hir::node::{IRKind, NodeId};
use crate::hir::pool::OptPool;
use rustc_hash::FxHashMap;

#[derive(Default)]
pub struct GVNPass;

impl GraphPass for GVNPass {
    fn name(&self) -> &str {
        "graph_gvn"
    }

    fn run(
        &mut self,
        pool: &mut OptPool,
        _ctx: &GraphPassContext,
    ) -> GraphPassResult {
        let mut value_set: FxHashMap<u64, NodeId> = FxHashMap::default();
        let ids: Vec<NodeId> = pool.iter_ids().collect();
        let mut replaced = 0;

        for &id in &ids {
            if pool.is_dead(id) {
                continue;
            }
            let kind = pool.kind(id);
            // Only perform GVN on computational nodes
            if !matches!(kind, IRKind::BinaryOp { .. } | IRKind::UnaryOp { .. })
            {
                continue;
            }

            let hash = hash_node(kind, pool.data_in(id));
            if let Some(&existing) = value_set.get(&hash) {
                if existing != id
                    && !pool.is_dead(existing)
                    && pool.kind(existing) == kind
                {
                    redirect_uses(pool, id, existing);
                    pool.mark_dead(id);
                    replaced += 1;
                }
            } else {
                value_set.insert(hash, id);
            }
        }
        GraphPassResult { nodes_changed: replaced }
    }
}

fn hash_node(kind: &IRKind, operands: &[NodeId]) -> u64 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    std::mem::discriminant(kind).hash(&mut hasher);
    for op in operands {
        op.0.hash(&mut hasher);
    }
    // Also hash the opcode for BinaryOp/UnaryOp
    match kind {
        IRKind::BinaryOp { op, .. } => {
            (*op as u8).hash(&mut hasher);
        }
        IRKind::UnaryOp { op, .. } => {
            (*op as u8).hash(&mut hasher);
        }
        _ => {}
    }
    hasher.finish()
}
