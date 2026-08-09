//! 死赋值消除
//!
//! 如果一个信号在赋值后、下次赋值前从未被读，
//! 则前面的赋值是死赋值，可以删除。

use crate::hir::opt::{Pass, PassContext, PassResult};
use crate::vhir::{IRKind, IRPool, NodeId};
use rustc_hash::{FxHashMap, FxHashSet};

pub struct DeadAssignElim;

impl Pass for DeadAssignElim {
    fn name(&self) -> &str {
        "dead-assign-elim"
    }

    fn run(&mut self, pool: &mut IRPool, ctx: &PassContext) -> PassResult {
        let mut result = PassResult::default();

        // 1. 收集所有被读的符号
        let mut read_symbols: FxHashMap<NodeId, FxHashSet<NodeId>> =
            FxHashMap::default();

        for (_bid, nodes) in &ctx.block_nodes {
            for &node in nodes {
                if pool.is_dead(node) {
                    continue;
                }
                let data = pool.data_in(node).to_vec();
                for (i, child) in data.iter().enumerate() {
                    if i == 0
                        && matches!(pool.kind(node), IRKind::Assign { .. })
                    {
                        continue;
                    }
                    if matches!(pool.kind(*child), IRKind::Ref { .. }) {
                        read_symbols.entry(*child).or_default().insert(node);
                    }
                }
            }
        }

        // 2. 连续赋值检测
        for (_bid, nodes) in &ctx.block_nodes {
            let mut last_assign: FxHashMap<NodeId, NodeId> =
                FxHashMap::default();

            for &node in nodes {
                if pool.is_dead(node) {
                    continue;
                }
                if !matches!(pool.kind(node), IRKind::Assign { .. }) {
                    continue;
                }
                let data = pool.data_in(node).to_vec();
                if data.len() < 2 {
                    continue;
                }
                let lhs = data[0];
                if !matches!(pool.kind(lhs), IRKind::Ref { .. }) {
                    continue;
                }

                if let Some(&prev_assign) = last_assign.get(&lhs) {
                    // 前一赋值是否为死？
                    let reads =
                        read_symbols.get(&lhs).map(|s| s.len()).unwrap_or(0);
                    if reads <= 1 {
                        // 只有当前 assign 在"读"这个符号
                        pool.mark_dead(prev_assign);
                        result.dead_nodes += 1;
                        result.changed = true;
                    }
                }
                last_assign.insert(lhs, node);
            }
        }

        result
    }
}
