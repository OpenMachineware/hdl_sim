// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jia Liu

//! Conditional constant propagation - simplified version

use super::{GraphPass, GraphPassContext, GraphPassResult, int_value};
use crate::hir::node::{IRKind, NodeId};
use crate::hir::pool::OptPool;

#[derive(Default)]
pub struct CondConstProp;

impl GraphPass for CondConstProp {
    fn name(&self) -> &str {
        "graph_cond_const_prop"
    }

    fn run(
        &mut self,
        pool: &mut OptPool,
        _ctx: &GraphPassContext,
    ) -> GraphPassResult {
        let ids: Vec<NodeId> = pool.iter_ids().collect();
        let mut changed = 0;

        for id in ids {
            if pool.is_dead(id) {
                continue;
            }
            if !matches!(pool.kind(id), IRKind::If) {
                continue;
            }

            // Check the If condition
            let data = pool.data_in(id);
            if data.is_empty() {
                continue;
            }
            let cond_val = int_value(pool.kind(data[0]));

            if cond_val.is_some() {
                // The condition is constant, so unreachable control edges
                // can be marked
                // Simplified implementation: only mark that it was detected
                changed += 1;
            }
        }
        GraphPassResult { nodes_changed: changed }
    }
}
