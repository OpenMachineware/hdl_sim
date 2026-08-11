// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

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
