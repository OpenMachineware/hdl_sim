//! 全局值编号 (GVN)
//!
//! 检测语义相同的计算，用同一节点替代。

use crate::hir::opt::{Pass, PassContext, PassResult};
use crate::vhir::{ConstValue, IRKind, NodeId, OptPool};
use rustc_hash::FxHashMap;

pub struct GVNPass;

impl<'a> Pass<'a> for GVNPass {
    fn name(&self) -> &str {
        "gvn"
    }

    fn run(&mut self, pool: &mut OptPool<'a>, ctx: &PassContext) -> PassResult {
        let mut result = PassResult::default();
        let mut value_map: FxHashMap<u64, NodeId> = FxHashMap::default();

        // 1. 收集所有语义等价的节点
        // 对每个非 side-effect 节点计算 hash
        for (_bid, nodes) in &ctx.block_nodes {
            for &node in nodes {
                if pool.is_dead(node) {
                    continue;
                }
                let kind = pool.kind(node);
                let hash = hash_kind(kind);
                if hash == 0 {
                    continue;
                }
                if let Some(&canon) = value_map.get(&hash) {
                    // 找到相同计算的节点，替换
                    if !matches!(kind, IRKind::Assign { .. })
                        && !matches!(kind, IRKind::Jump { .. })
                        && !matches!(kind, IRKind::If)
                        && !matches!(kind, IRKind::Loop { .. })
                        && !matches!(kind, IRKind::Case { .. })
                        && node != canon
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
        }

        result
    }
}

/// 对节点计算简易 hash（只关心值语义）
fn hash_kind(kind: &IRKind) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = rustc_hash::FxHasher::default();
    match kind {
        IRKind::Const { value: ConstValue::Int(v), .. } => {
            1u8.hash(&mut h);
            v.hash(&mut h);
        }
        IRKind::BinaryOp { op, .. } => {
            2u8.hash(&mut h);
            (*op as u8).hash(&mut h);
        }
        IRKind::UnaryOp { op, .. } => {
            3u8.hash(&mut h);
            (*op as u8).hash(&mut h);
        }
        IRKind::Conditional { .. } => {
            4u8.hash(&mut h);
        }
        IRKind::Ref { symbol, .. } => {
            5u8.hash(&mut h);
            symbol.hash(&mut h);
        }
        _ => return 0, // 非值节点不参与 GVN
    }
    h.finish()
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
