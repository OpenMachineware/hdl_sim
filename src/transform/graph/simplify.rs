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

//! Algebraic simplification: x+0 -> x, x*1 -> x, x&x -> x, x|x -> x, etc.

use super::{
    GraphPass, GraphPassContext, GraphPassResult, is_const_one, is_const_zero,
    redirect_uses,
};
use crate::hir::node::{BinaryOpKind, IRKind, NodeId, UnaryOpKind};
use crate::hir::pool::OptPool;

#[derive(Default)]
pub struct SimplifyPass;

impl GraphPass for SimplifyPass {
    fn name(&self) -> &str {
        "graph_simplify"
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
            let kind = pool.kind(id).clone();
            if let Some(replacement) = try_simplify(id, &kind, pool) {
                redirect_uses(pool, id, replacement);
                pool.mark_dead(id);
                changed += 1;
            }
        }
        GraphPassResult { nodes_changed: changed }
    }
}

fn try_simplify(_id: NodeId, kind: &IRKind, pool: &OptPool) -> Option<NodeId> {
    match kind {
        IRKind::BinaryOp { op, .. } => {
            simplify_binary(op, pool.data_in(_id), pool)
        }
        IRKind::UnaryOp { op, .. } => simplify_unary(op, pool.data_in(_id)),
        _ => None,
    }
}

fn simplify_binary(
    op: &BinaryOpKind,
    data: &[NodeId],
    pool: &OptPool,
) -> Option<NodeId> {
    if data.len() < 2 {
        return None;
    }
    let lhs = data[0];
    let rhs = data[1];

    match op {
        // x-0=x (only Sub)
        BinaryOpKind::Sub => {
            if is_const_zero(pool.kind(rhs)) {
                return Some(lhs);
            }
        }
        // x+0=x, x|0=x, x xor 0=x
        BinaryOpKind::Add | BinaryOpKind::BitOr | BinaryOpKind::BitXor => {
            if is_const_zero(pool.kind(rhs)) {
                return Some(lhs);
            }
            if is_const_zero(pool.kind(lhs)) {
                return Some(rhs);
            }
        }
        // x*1=x, x/1=x, 1*x=x
        BinaryOpKind::Mul => {
            if is_const_one(pool.kind(rhs)) {
                return Some(lhs);
            }
            if is_const_one(pool.kind(lhs)) {
                return Some(rhs);
            }
        }
        // x/1=x
        BinaryOpKind::Div => {
            if is_const_one(pool.kind(rhs)) {
                return Some(lhs);
            }
        }
        // x&x=x
        BinaryOpKind::BitAnd => {
            if lhs == rhs {
                return Some(lhs);
            }
        }
        _ => {}
    }
    None
}

fn simplify_unary(op: &UnaryOpKind, data: &[NodeId]) -> Option<NodeId> {
    if data.is_empty() {
        return None;
    }
    let src = data[0];

    if matches!(op, UnaryOpKind::Plus) {
        return Some(src);
    }
    None
}
