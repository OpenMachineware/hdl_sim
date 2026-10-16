// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jia Liu

//! Graph-level copy propagation: if all data inputs are identical,
//! replace the node with that source.

use super::{GraphPass, GraphPassContext, GraphPassResult, redirect_uses};
use crate::hir::node::{IRKind, NodeId};
use crate::hir::pool::OptPool;

#[derive(Default)]
pub struct CopyProp;

impl GraphPass for CopyProp {
    fn name(&self) -> &str {
        "graph_copy_prop"
    }

    fn run(
        &mut self,
        pool: &mut OptPool,
        _ctx: &GraphPassContext,
    ) -> GraphPassResult {
        let mut changed = 0;
        let ids: Vec<NodeId> = pool.iter_ids().collect();

        for id in ids {
            if pool.is_dead(id) {
                continue;
            }
            let kind = pool.kind(id);
            match kind {
                IRKind::BinaryOp { .. }
                | IRKind::UnaryOp { .. }
                | IRKind::Conditional { .. } => {}
                _ => continue,
            }

            let data = pool.data_in(id).to_vec();
            if data.is_empty() {
                continue;
            }
            let first = data[0];
            if data.iter().all(|&d| d == first) {
                redirect_uses(pool, id, first);
                pool.mark_dead(id);
                changed += 1;
            }
        }
        GraphPassResult { nodes_changed: changed }
    }
}
