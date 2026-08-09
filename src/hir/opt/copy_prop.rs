//! 拷贝传播
//!
//! x = y 之后，所有 x 的使用替换为 y

use crate::hir::opt::{Pass, PassContext, PassResult};
use crate::vhir::{IRKind, IRPool, NodeId};
use rustc_hash::FxHashMap;

pub struct CopyProp;

impl Pass for CopyProp {
    fn name(&self) -> &str {
        "copy-propagation"
    }

    fn run(&mut self, pool: &mut IRPool, ctx: &PassContext) -> PassResult {
        let mut result = PassResult::default();

        let mut copy_map: FxHashMap<NodeId, NodeId> = FxHashMap::default();

        // 1. 收集拷贝关系: Assign(lhs=Ref, rhs=Ref) => lhs → rhs
        for (_bid, nodes) in &ctx.block_nodes {
            for &node in nodes {
                if pool.is_dead(node) {
                    continue;
                }
                if let IRKind::Assign { .. } = pool.kind(node) {
                    let data = pool.data_in(node).to_vec();
                    if data.len() >= 2 {
                        let lhs = data[0];
                        let rhs = data[1];
                        if matches!(pool.kind(lhs), IRKind::Ref { .. })
                            && matches!(pool.kind(rhs), IRKind::Ref { .. })
                            && lhs != rhs
                        {
                            copy_map.insert(lhs, rhs);
                        }
                    }
                }
            }
        }

        if copy_map.is_empty() {
            return result;
        }

        // 2. 计算传递闭包: a→b, b→c ⇒ a→c
        loop {
            let mut changed = false;
            let keys: Vec<NodeId> = copy_map.keys().copied().collect();
            for k in keys {
                if let Some(&v) = copy_map.get(&k) {
                    if let Some(&w) = copy_map.get(&v) {
                        if copy_map.get(&k) != Some(&w) {
                            copy_map.insert(k, w);
                            changed = true;
                        }
                    }
                }
            }
            if !changed {
                break;
            }
        }

        // 3. 应用拷贝传播：所有 Ref 引用替换为 target
        let mut replacements: Vec<(NodeId, usize, NodeId)> = Vec::new();

        for (_bid, nodes) in &ctx.block_nodes {
            for &node in nodes {
                if pool.is_dead(node) {
                    continue;
                }
                let data = pool.data_in(node).to_vec();
                for (i, &child) in data.iter().enumerate() {
                    if let Some(&target) = copy_map.get(&child) {
                        // 不替换 assign 的 lhs
                        if i == 0
                            && matches!(pool.kind(node), IRKind::Assign { .. })
                        {
                            continue;
                        }
                        replacements.push((node, i, target));
                    }
                }
            }
        }

        for (node, idx, target) in &replacements {
            pool.set_data_in_at(*node, *idx, *target);
        }

        if !replacements.is_empty() {
            result.changed = true;
            result.propagated = replacements.len();
        }

        result
    }
}
