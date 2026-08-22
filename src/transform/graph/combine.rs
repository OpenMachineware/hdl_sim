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
