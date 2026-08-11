// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! Dead code elimination (DCE)

use super::{GraphPass, GraphPassContext, GraphPassResult, has_side_effect};
use crate::hir::node::NodeId;
use crate::hir::pool::OptPool;
use rustc_hash::FxHashSet;

#[derive(Default)]
pub struct DCEPass;

impl GraphPass for DCEPass {
    fn name(&self) -> &str {
        "graph_dce"
    }

    fn run(
        &mut self,
        pool: &mut OptPool,
        ctx: &GraphPassContext,
    ) -> GraphPassResult {
        let mut live: FxHashSet<NodeId> = FxHashSet::default();
        let mut stack: Vec<NodeId> = Vec::new();

        // Mark the block root nodes
        for &(block_id, ref _body) in &ctx.block_nodes {
            if !pool.is_dead(block_id) {
                live.insert(block_id);
                stack.push(block_id);
            }
        }

        // Mark the nodes with side effects
        let ids: Vec<NodeId> = pool.iter_ids().collect();
        for id in &ids {
            if !pool.is_dead(*id) && has_side_effect(pool.kind(*id)) {
                live.insert(*id);
                stack.push(*id);
            }
        }

        // Mark backwards
        while let Some(id) = stack.pop() {
            if pool.is_dead(id) {
                continue;
            }
            for &data in pool.data_in(id) {
                if live.insert(data) {
                    stack.push(data);
                }
            }
        }

        // Remove the dead nodes
        let mut removed = 0;
        for id in ids {
            if pool.is_dead(id) {
                continue;
            }
            if !live.contains(&id) {
                pool.mark_dead(id);
                removed += 1;
            }
        }
        GraphPassResult { nodes_changed: removed }
    }
}
