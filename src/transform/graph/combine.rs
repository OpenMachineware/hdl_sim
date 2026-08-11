// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! Node combiner

use super::{GraphPass, GraphPassContext, GraphPassResult, redirect_uses};
use crate::hir::node::{IRKind, NodeId};
use crate::hir::pool::OptPool;

pub struct Combiner {
    pub max_iterations: usize,
}

impl Combiner {
    pub fn new() -> Self {
        Combiner { max_iterations: 3 }
    }
}

impl GraphPass for Combiner {
    fn name(&self) -> &str {
        "graph_combine"
    }

    fn run(
        &mut self,
        pool: &mut OptPool,
        _ctx: &GraphPassContext,
    ) -> GraphPassResult {
        let ids: Vec<NodeId> = pool.iter_ids().collect();
        let mut combined = 0;

        for &id in &ids {
            if pool.is_dead(id) {
                continue;
            }
            let kind = pool.kind(id).clone();

            // Unary(Binary(a,b)) pattern: +(a*b) -> a*b (Plus elimination)
            if let IRKind::UnaryOp { op: uop, ty: _ } = &kind {
                if matches!(uop, crate::hir::node::UnaryOpKind::Plus) {
                    let data = pool.data_in(id);
                    if !data.is_empty() {
                        let inner = data[0];
                        if pool.is_dead(inner) {
                            continue;
                        }
                        redirect_uses(pool, id, inner);
                        pool.mark_dead(id);
                        combined += 1;
                    }
                }
            }
        }
        GraphPassResult { nodes_changed: combined }
    }
}
