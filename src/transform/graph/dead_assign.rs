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
