//! 算术/逻辑化简
//!
//! 对二元/一元运算做常量折叠和代数化简。

use crate::base::TypeId;
use crate::hir::opt::{Pass, PassContext, PassResult};
use crate::vhir::{
    BinaryOpKind, ConstValue, IRKind, NodeId, OptPool, UnaryOpKind,
};
use rustc_hash::FxHashMap;

pub struct SimplifyPass;

impl<'a> Pass<'a> for SimplifyPass {
    fn name(&self) -> &str {
        "algebraic-simplify"
    }

    fn run(
        &mut self,
        pool: &mut OptPool<'a>,
        ctx: &mut PassContext,
    ) -> PassResult {
        let mut result = PassResult::default();

        // 阶段 1: 检测可化简节点（递归搜索 data_in 子树）
        let mut all_nodes: Vec<NodeId> = Vec::new();
        let mut seen = rustc_hash::FxHashSet::default();
        for (_bid, nodes) in &ctx.block_nodes {
            for &node in nodes {
                collect_reachable(pool, node, &mut all_nodes, &mut seen);
            }
        }

        let mut replacements: Vec<(NodeId, Replacement)> = Vec::new();

        for &node in &all_nodes {
            if pool.is_dead(node) {
                continue;
            }
            let kind = pool.kind(node).clone();
            match kind {
                IRKind::BinaryOp { op, ty, .. } => {
                    if let Some(repl) =
                        detect_simplify_binary(pool, node, op, ty)
                    {
                        replacements.push((node, repl));
                    }
                }
                IRKind::UnaryOp { op, ty, .. } => {
                    if let Some(repl) =
                        detect_simplify_unary(pool, node, op, ty)
                    {
                        replacements.push((node, repl));
                    }
                }
                _ => {}
            }
        }

        // 阶段 2: 应用替换
        let mut const_cache: FxHashMap<(u64, TypeId), NodeId> =
            FxHashMap::default();

        for (old_node, repl) in &replacements {
            let replacement_node = match repl {
                Replacement::Node(n) => *n,
                Replacement::Const(ConstValue::Int(v), ty) => {
                    *const_cache.entry((*v, *ty)).or_insert_with(|| {
                        pool.alloc_node(
                            IRKind::Const {
                                value: ConstValue::Int(*v),
                                ty: *ty,
                            },
                            &[],
                            &[],
                        )
                    })
                }
                Replacement::Const(ConstValue::Undefined, ty) => {
                    *const_cache.entry((u64::MAX, *ty)).or_insert_with(|| {
                        pool.alloc_node(
                            IRKind::Const {
                                value: ConstValue::Undefined,
                                ty: *ty,
                            },
                            &[],
                            &[],
                        )
                    })
                }
                Replacement::Const(_, _) => continue,
            };

            replace_all_refs(pool, *old_node, replacement_node);
            pool.mark_dead(*old_node);

            result.simplified += 1;
            result.changed = true;
        }

        result
    }
}

enum Replacement {
    Node(NodeId),
    Const(ConstValue, TypeId),
}

fn detect_simplify_binary(
    pool: &OptPool,
    node: NodeId,
    op: BinaryOpKind,
    ty: TypeId,
) -> Option<Replacement> {
    let data = pool.data_in(node).to_vec();
    if data.len() < 2 {
        return None;
    }
    let lhs = data[0];
    let rhs = data[1];
    let lhs_cv = as_int(pool.kind(lhs));
    let rhs_cv = as_int(pool.kind(rhs));

    if let (Some(l), Some(r)) = (lhs_cv, rhs_cv) {
        if let Some(result) = fold_const_binary(op, l, r) {
            return Some(Replacement::Const(ConstValue::Int(result), ty));
        }
    }

    use BinaryOpKind::*;
    if let Some(r) = rhs_cv {
        match (op, r) {
            (
                Add | Sub | BitOr | BitXor | LShift | RShift | ArithLShift
                | ArithRShift,
                0,
            )
            | (Mul, 1) => return Some(Replacement::Node(lhs)),
            (Mul, 0) => {
                return Some(Replacement::Const(ConstValue::Int(0), ty));
            }
            // 对任意宽度的全 1 掩码（v 满足 v>0 且 v+1 是 2 的幂）
            (BitAnd, v) if is_all_ones(v) => {
                return Some(Replacement::Node(lhs));
            }
            _ => {}
        }
    }

    if let Some(l) = lhs_cv {
        match (op, l) {
            (Add, 0) | (Mul, 1) => return Some(Replacement::Node(rhs)),
            (Sub, 0) => {
                // 0 - x = -x (需要 negate 节点)
                // 暂时跳过复杂情况
            }
            _ => {}
        }
    }

    None
}

/// 判断某个 u64 值是否代表全 1 掩码（对任意位宽）。
/// 全 1 掩码满足：v > 0 且 (v & (v + 1)) == 0。
/// 例：0xFFFF_FFFF (32'b1) → true; 0xFFFF_FFFF_FFFF_FFFF (64'b1) → true。
fn is_all_ones(v: u64) -> bool {
    v > 0 && (v & (v + 1)) == 0
}

fn detect_simplify_unary(
    pool: &OptPool,
    node: NodeId,
    op: UnaryOpKind,
    ty: TypeId,
) -> Option<Replacement> {
    let data = pool.data_in(node).to_vec();
    if data.is_empty() {
        return None;
    }
    if let Some(v) = as_int(pool.kind(data[0])) {
        use UnaryOpKind::*;
        let result = match op {
            LogicalNot => ConstValue::Int(if v == 0 { 1 } else { 0 }),
            BitNot => ConstValue::Int(!v),
            Plus => return Some(Replacement::Node(data[0])),
            Minus => ConstValue::Int((-((v as i64) as i128)) as u64),
            _ => return None,
        };
        return Some(Replacement::Const(result, ty));
    }
    None
}

fn as_int(kind: &IRKind) -> Option<u64> {
    match kind {
        IRKind::Const { value: ConstValue::Int(v), .. } => Some(*v),
        _ => None,
    }
}

fn fold_const_binary(op: BinaryOpKind, l: u64, r: u64) -> Option<u64> {
    use BinaryOpKind::*;
    match op {
        Add => Some(l.wrapping_add(r)),
        Sub => Some(l.wrapping_sub(r)),
        Mul => Some(l.wrapping_mul(r)),
        Div => {
            if r == 0 {
                Some(0)
            } else {
                Some(l / r)
            }
        }
        Mod => {
            if r == 0 {
                Some(0)
            } else {
                Some(l % r)
            }
        }
        BitAnd => Some(l & r),
        BitOr => Some(l | r),
        BitXor => Some(l ^ r),
        LShift => Some(l.wrapping_shl(r as u32)),
        RShift => Some(l.wrapping_shr(r as u32)),
        ArithLShift => Some(l.wrapping_shl(r as u32)),
        ArithRShift => Some(((l as i64) >> (r as u32)) as u64),
        Eq => Some(if l == r { 1 } else { 0 }),
        Neq => Some(if l != r { 1 } else { 0 }),
        Lt => Some(if l < r { 1 } else { 0 }),
        Gt => Some(if l > r { 1 } else { 0 }),
        Le => Some(if l <= r { 1 } else { 0 }),
        Ge => Some(if l >= r { 1 } else { 0 }),
        LogicalAnd => Some(if l != 0 && r != 0 { 1 } else { 0 }),
        LogicalOr => Some(if l != 0 || r != 0 { 1 } else { 0 }),
        _ => None,
    }
}

fn collect_reachable(
    pool: &OptPool,
    node: NodeId,
    result: &mut Vec<NodeId>,
    seen: &mut rustc_hash::FxHashSet<NodeId>,
) {
    if !seen.insert(node) || pool.is_dead(node) {
        return;
    }
    result.push(node);
    for &child in pool.data_in(node) {
        collect_reachable(pool, child, result, seen);
    }
}

fn replace_all_refs(pool: &mut OptPool, old: NodeId, replacement: NodeId) {
    let mut to_replace = Vec::new();

    for (node_id, _) in pool.iter() {
        if pool.is_dead(node_id) {
            continue;
        }
        for (i, &child) in pool.data_in(node_id).iter().enumerate() {
            if child == old {
                to_replace.push((node_id, i, false));
            }
        }
        for (i, &child) in pool.control_in(node_id).iter().enumerate() {
            if child == old {
                to_replace.push((node_id, i, true));
            }
        }
    }

    for (node_id, idx, is_ctrl) in to_replace {
        if is_ctrl {
            pool.set_control_in_at(node_id, idx, replacement);
        } else {
            pool.set_data_in_at(node_id, idx, replacement);
        }
    }
}
