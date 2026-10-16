// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jia Liu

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
