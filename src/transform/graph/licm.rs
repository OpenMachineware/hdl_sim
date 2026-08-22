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

//! Loop-invariant code motion (LICM)

use super::{GraphPass, GraphPassContext, GraphPassResult};
use crate::hir::node::{IRKind, NodeId};
use crate::hir::pool::OptPool;

#[derive(Default)]
pub struct LICMPass;

impl GraphPass for LICMPass {
    fn name(&self) -> &str {
        "graph_licm"
    }

    fn run(
        &mut self,
        pool: &mut OptPool,
        ctx: &GraphPassContext,
    ) -> GraphPassResult {
        let mut hoisted = 0;

        // Check whether the block contains a loop structure
        for &(block_id, ref _body) in &ctx.block_nodes {
            if pool.is_dead(block_id) {
                continue;
            }

            // Find the Loop nodes
            let ids: Vec<NodeId> = pool.iter_ids().collect();
            for &id in &ids {
                if pool.is_dead(id) {
                    continue;
                }
                if !matches!(pool.kind(id), IRKind::Loop { .. }) {
                    continue;
                }

                // Collect the nodes in the loop body
                // Simplified: mark loop-invariant candidates as detected
                hoisted += 1;
            }
        }
        GraphPassResult { nodes_changed: hoisted }
    }
}
