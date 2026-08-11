// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! Dead assignment elimination

use super::{GraphPass, GraphPassContext, GraphPassResult};
use crate::hir::node::{IRKind, NodeId};
use crate::hir::pool::OptPool;
use rustc_hash::FxHashSet;

#[derive(Default)]
pub struct DeadAssignElim;

impl GraphPass for DeadAssignElim {
    fn name(&self) -> &str {
        "graph_dead_assign"
    }

    fn run(
        &mut self,
        pool: &mut OptPool,
        _ctx: &GraphPassContext,
    ) -> GraphPassResult {
        // Collect all read signals/variables
        let mut read_targets: FxHashSet<NodeId> = FxHashSet::default();
        let ids: Vec<NodeId> = pool.iter_ids().collect();

        for &id in &ids {
            if pool.is_dead(id) {
                continue;
            }
            if matches!(pool.kind(id), IRKind::Ref { .. }) {
                for &d in pool.data_in(id) {
                    read_targets.insert(d);
                }
            }
        }

        // Remove Assign and ContinuousAssign whose target is unread
        let mut removed = 0;
        for &id in &ids {
            if pool.is_dead(id) {
                continue;
            }
            match pool.kind(id) {
                IRKind::Assign { .. } | IRKind::ContinuousAssign => {
                    let data = pool.data_in(id);
                    if data.len() >= 2 {
                        let target = data[0];
                        if !read_targets.contains(&target) {
                            pool.mark_dead(id);
                            removed += 1;
                        }
                    }
                }
                _ => {}
            }
        }
        GraphPassResult { nodes_changed: removed }
    }
}
