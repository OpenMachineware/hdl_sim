// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! Graph-level constant propagation

use super::{
    GraphPass, GraphPassContext, GraphPassResult, int_value, redirect_uses,
};
use crate::base::TypeId;
use crate::hir::node::{BinaryOpKind, ConstValue, IRKind, NodeId, UnaryOpKind};
use crate::hir::pool::OptPool;

#[derive(Default)]
pub struct ConstProp;

impl GraphPass for ConstProp {
    fn name(&self) -> &str {
        "graph_const_prop"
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
            let ty = match &kind {
                IRKind::BinaryOp { ty, .. } | IRKind::UnaryOp { ty, .. } => *ty,
                IRKind::Conditional { ty } => *ty,
                _ => continue,
            };

            let const_result = match &kind {
                IRKind::BinaryOp { op, .. } => {
                    let data = pool.data_in(id);
                    if data.len() < 2 {
                        continue;
                    }
                    fold_binary(*op, pool.kind(data[0]), pool.kind(data[1]), ty)
                }
                IRKind::UnaryOp { op, .. } => {
                    let data = pool.data_in(id);
                    if data.is_empty() {
                        continue;
                    }
                    fold_unary(*op, pool.kind(data[0]), ty)
                }
                IRKind::Conditional { .. } => {
                    let data = pool.data_in(id);
                    if data.len() < 3 {
                        continue;
                    }
                    fold_conditional(
                        pool.kind(data[0]),
                        pool.kind(data[1]),
                        pool.kind(data[2]),
                    )
                }
                _ => continue,
            };

            if let Some(const_kind) = const_result {
                let new_node = pool.alloc_node(const_kind, &[], &[]);
                redirect_uses(pool, id, new_node);
                pool.mark_dead(id);
                changed += 1;
            }
        }
        GraphPassResult { nodes_changed: changed }
    }
}

fn fold_binary(
    op: BinaryOpKind,
    l: &IRKind,
    r: &IRKind,
    ty: TypeId,
) -> Option<IRKind> {
    let lv = int_value(l)?;
    let rv = int_value(r)?;
    let result = match op {
        BinaryOpKind::Add => lv.wrapping_add(rv),
        BinaryOpKind::Sub => lv.wrapping_sub(rv),
        BinaryOpKind::Mul => lv.wrapping_mul(rv),
        BinaryOpKind::Div => {
            if rv == 0 {
                return None;
            } else {
                lv / rv
            }
        }
        BinaryOpKind::Mod => {
            if rv == 0 {
                return None;
            } else {
                lv % rv
            }
        }
        BinaryOpKind::BitAnd => lv & rv,
        BinaryOpKind::BitOr => lv | rv,
        BinaryOpKind::BitXor => lv ^ rv,
        BinaryOpKind::LShift => lv << rv,
        BinaryOpKind::RShift => lv >> rv,
        BinaryOpKind::LogicalAnd => {
            if lv != 0 && rv != 0 {
                1
            } else {
                0
            }
        }
        BinaryOpKind::LogicalOr => {
            if lv != 0 || rv != 0 {
                1
            } else {
                0
            }
        }
        BinaryOpKind::Eq => {
            if lv == rv {
                1
            } else {
                0
            }
        }
        BinaryOpKind::Neq => {
            if lv != rv {
                1
            } else {
                0
            }
        }
        BinaryOpKind::Lt => {
            if lv < rv {
                1
            } else {
                0
            }
        }
        BinaryOpKind::Le => {
            if lv <= rv {
                1
            } else {
                0
            }
        }
        BinaryOpKind::Gt => {
            if lv > rv {
                1
            } else {
                0
            }
        }
        BinaryOpKind::Ge => {
            if lv >= rv {
                1
            } else {
                0
            }
        }
        _ => return None,
    };
    Some(IRKind::Const { value: ConstValue::Int(result), ty })
}

fn fold_unary(op: UnaryOpKind, src: &IRKind, ty: TypeId) -> Option<IRKind> {
    let v = int_value(src)?;
    let result: u64 = match op {
        UnaryOpKind::Plus => v,
        UnaryOpKind::Minus => (-(v as i64)) as u64,
        UnaryOpKind::LogicalNot => {
            if v == 0 {
                1
            } else {
                0
            }
        }
        UnaryOpKind::BitNot => !v,
        UnaryOpKind::BitAnd => 1,
        UnaryOpKind::BitOr => {
            if v != 0 {
                1
            } else {
                0
            }
        }
        UnaryOpKind::BitXor => (v.count_ones() & 1) as u64,
        _ => return None,
    };
    Some(IRKind::Const { value: ConstValue::Int(result), ty })
}

fn fold_conditional(cond: &IRKind, t: &IRKind, _f: &IRKind) -> Option<IRKind> {
    let cv = int_value(cond)?;
    if cv != 0 { Some(t.clone()) } else { Some(_f.clone()) }
}
