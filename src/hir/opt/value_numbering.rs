//! 全局值编号 (GVN)
//!
//! 检测语义相同的计算，用同一节点替代。
//! 支持交换律：a+b 和 b+a 识别为相同计算。
//!
//! 使用递归语义 hash：Ref 按 SymbolId hash、Const 按常量值 hash、
//! 计算节点按操作类型 + 每个 data_in 操作数的 hash 值 hash。

use crate::hir::opt::{Pass, PassContext, PassResult};
use crate::vhir::{BinaryOpKind, IRKind, NodeId, OptPool};
use rustc_hash::FxHashMap;
use std::hash::{Hash, Hasher};

pub struct GVNPass;

impl<'a> Pass<'a> for GVNPass {
    fn name(&self) -> &str {
        "gvn"
    }

    fn run(
        &mut self,
        pool: &mut OptPool<'a>,
        _ctx: &mut PassContext,
    ) -> PassResult {
        let mut result = PassResult::default();
        let mut value_map: FxHashMap<u64, NodeId> = FxHashMap::default();
        let mut hash_cache: FxHashMap<NodeId, u64> = FxHashMap::default();
        let mut same_cache: FxHashMap<(NodeId, NodeId), bool> =
            FxHashMap::default();

        // 先收集所有有效节点的 ID（避免迭代器与写操作冲突）
        let all_nodes: Vec<NodeId> = pool.iter().map(|(id, _)| id).collect();

        for &node in &all_nodes {
            if pool.is_dead(node) {
                continue;
            }
            let kind = pool.kind(node);
            if !is_value_kind(kind) {
                continue;
            }

            let hash = hash_node_semantic(pool, node, &mut hash_cache);
            if hash == 0 {
                continue;
            }

            if let Some(&canon) = value_map.get(&hash) {
                if node != canon
                    && same_value_semantic(
                        pool,
                        node,
                        canon,
                        &mut hash_cache,
                        &mut same_cache,
                    )
                {
                    replace_all_refs(pool, node, canon);
                    pool.mark_dead(node);
                    result.simplified += 1;
                    result.changed = true;
                }
            } else {
                value_map.insert(hash, node);
            }
        }

        result
    }
}

/// 仅对纯值节点做 GVN（非 side-effect 节点，排除 Ref 和 Block/Process 等结构节点）
fn is_value_kind(kind: &IRKind) -> bool {
    matches!(
        kind,
        IRKind::Const { .. }
            | IRKind::BinaryOp { .. }
            | IRKind::UnaryOp { .. }
            | IRKind::Conditional { .. }
            | IRKind::Concatenate { .. }
            | IRKind::Replicate { .. }
            | IRKind::Slice { .. }
            | IRKind::Cast { .. }
    )
    // 注意：Ref 不在此列表中——不同位置的 Refs 有不同控制依赖，不应被 GVN 合并。
    // Assign / Jump / If / Loop / Case / Block / Process 等也没在这里。
}

// ========================================================================
// 语义 hash：递归计算，基于符号/常量的语义等价而非节点 ID
// ========================================================================

/// 递归计算节点的语义 hash。
/// Ref 按 SymbolId hash，Const 按值 hash，计算节点按操作类型 + 操作数 hash 递归计算。
fn hash_node_semantic(
    pool: &OptPool,
    node: NodeId,
    cache: &mut FxHashMap<NodeId, u64>,
) -> u64 {
    if let Some(&h) = cache.get(&node) {
        return h;
    }

    let kind = pool.kind(node);
    let mut h = rustc_hash::FxHasher::default();
    let data = pool.data_in(node);

    match kind {
        IRKind::Const { value, ty } => {
            1u8.hash(&mut h);
            value.hash(&mut h);
            ty.hash(&mut h);
        }
        IRKind::BinaryOp { op, ty, .. } => {
            2u8.hash(&mut h);
            (*op as u8).hash(&mut h);
            ty.hash(&mut h);
            let op0 = hash_node_semantic(pool, data[0], cache);
            let op1 = hash_node_semantic(pool, data[1], cache);
            if is_commutative(*op) {
                if op0 < op1 {
                    op0.hash(&mut h);
                    op1.hash(&mut h);
                } else {
                    op1.hash(&mut h);
                    op0.hash(&mut h);
                }
            } else {
                op0.hash(&mut h);
                op1.hash(&mut h);
            }
        }
        IRKind::UnaryOp { op, ty, .. } => {
            3u8.hash(&mut h);
            (*op as u8).hash(&mut h);
            ty.hash(&mut h);
            for &d in data {
                hash_node_semantic(pool, d, cache).hash(&mut h);
            }
        }
        IRKind::Conditional { .. } => {
            4u8.hash(&mut h);
            for &d in data {
                hash_node_semantic(pool, d, cache).hash(&mut h);
            }
        }
        IRKind::Ref { symbol, .. } => {
            5u8.hash(&mut h);
            symbol.hash(&mut h);
        }
        _ => return 0,
    }

    let result = h.finish();
    cache.insert(node, result);
    result
}

// ========================================================================
// 语义等价检查：防御 hash 碰撞，递归验证两个子树等价
// ========================================================================

fn same_value_semantic(
    pool: &OptPool,
    a: NodeId,
    b: NodeId,
    hash_cache: &mut FxHashMap<NodeId, u64>,
    same_cache: &mut FxHashMap<(NodeId, NodeId), bool>,
) -> bool {
    if a == b {
        return true;
    }
    if let Some(&v) = same_cache.get(&(a, b)) {
        return v;
    }

    let ka = pool.kind(a);
    let kb = pool.kind(b);

    let result = match (ka, kb) {
        (
            IRKind::Const { value: va, ty: ta },
            IRKind::Const { value: vb, ty: tb },
        ) => va == vb && ta == tb,
        (
            IRKind::BinaryOp { op: oa, ty: ta, .. },
            IRKind::BinaryOp { op: ob, ty: tb, .. },
        ) => {
            if oa != ob || ta != tb {
                return cache_same(a, b, false, same_cache);
            }
            let da = pool.data_in(a).to_vec();
            let db = pool.data_in(b).to_vec();
            if is_commutative(*oa) {
                (same_value_semantic(
                    pool, da[0], db[0], hash_cache, same_cache,
                ) && same_value_semantic(
                    pool, da[1], db[1], hash_cache, same_cache,
                )) || (same_value_semantic(
                    pool, da[0], db[1], hash_cache, same_cache,
                ) && same_value_semantic(
                    pool, da[1], db[0], hash_cache, same_cache,
                ))
            } else {
                same_value_semantic(pool, da[0], db[0], hash_cache, same_cache)
                    && same_value_semantic(
                        pool, da[1], db[1], hash_cache, same_cache,
                    )
            }
        }
        (
            IRKind::UnaryOp { op: oa, ty: ta, .. },
            IRKind::UnaryOp { op: ob, ty: tb, .. },
        ) => {
            if oa != ob || ta != tb {
                return cache_same(a, b, false, same_cache);
            }
            let da = pool.data_in(a);
            let db = pool.data_in(b);
            da.len() == db.len()
                && da.iter().zip(db.iter()).all(|(&x, &y)| {
                    same_value_semantic(pool, x, y, hash_cache, same_cache)
                })
        }
        (IRKind::Conditional { .. }, IRKind::Conditional { .. }) => {
            let da = pool.data_in(a);
            let db = pool.data_in(b);
            da.len() == db.len()
                && da.iter().zip(db.iter()).all(|(&x, &y)| {
                    same_value_semantic(pool, x, y, hash_cache, same_cache)
                })
        }
        (IRKind::Ref { symbol: sa, .. }, IRKind::Ref { symbol: sb, .. }) => {
            sa == sb
        }
        _ => false,
    };

    cache_same(a, b, result, same_cache)
}

fn cache_same(
    a: NodeId,
    b: NodeId,
    v: bool,
    cache: &mut FxHashMap<(NodeId, NodeId), bool>,
) -> bool {
    cache.insert((a, b), v);
    cache.insert((b, a), v);
    v
}

/// 判断二元操作是否满足交换律
fn is_commutative(op: BinaryOpKind) -> bool {
    use BinaryOpKind::*;
    matches!(
        op,
        Add | Mul
            | BitAnd
            | BitOr
            | BitXor
            | BitXnor
            | Eq
            | Neq
            | CaseEq
            | CaseNeq
            | LogicalAnd
            | LogicalOr
            | WildcardEq
            | WildcardNeq
    )
}

// ========================================================================
// 引用替换
// ========================================================================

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
