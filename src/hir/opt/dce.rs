//! Dead Code Elimination
//!
//! 从根集出发标记可达节点，清除不可达节点。

use crate::hir::opt::{Pass, PassContext, PassResult};
use crate::vhir::{IRKind, NodeId, OptPool};
use rustc_hash::FxHashSet;

pub struct DCEPass;

impl<'a> Pass<'a> for DCEPass {
    fn name(&self) -> &str {
        "dead-code-elimination"
    }

    fn run(
        &mut self,
        pool: &mut OptPool<'a>,
        ctx: &mut PassContext,
    ) -> PassResult {
        let mut result = PassResult::default();
        let mut used = FxHashSet::default();

        // 收集所有节点
        let mut all_nodes = Vec::new();
        for (_, nodes) in &ctx.block_nodes {
            for &n in nodes {
                all_nodes.push(n);
            }
        }

        // 根集: 有副作用的节点
        let mut roots = Vec::new();
        for &n in &all_nodes {
            if pool.is_dead(n) {
                continue;
            }
            let kind = pool.kind(n);
            if is_side_effectful(kind) {
                roots.push(n);
            }
        }

        // BFS 标记可达
        for root in roots {
            mark_reachable(pool, root, &mut used);
        }

        // 标记不可达节点
        for &n in &all_nodes {
            if !used.contains(&n) && !pool.is_dead(n) {
                pool.mark_dead(n);
                result.dead_nodes += 1;
            }
        }

        result.changed = result.dead_nodes > 0;
        result
    }
}

fn is_side_effectful(kind: &IRKind) -> bool {
    matches!(
        kind,
        IRKind::Assign { .. }
            | IRKind::Jump { .. }
            | IRKind::If
            | IRKind::Loop { .. }
            | IRKind::Case { .. }
            | IRKind::EventControl { .. }
            | IRKind::EventWildcard
            | IRKind::Wait
            | IRKind::Delay { .. }
            | IRKind::Fork
            | IRKind::Join { .. }
            | IRKind::Block
            | IRKind::HIRPhi { .. }
            | IRKind::Function { .. }
            | IRKind::Param { .. }
            | IRKind::Connection { .. }
    )
}

fn mark_reachable(pool: &OptPool, node: NodeId, used: &mut FxHashSet<NodeId>) {
    let mut stack = vec![node];
    while let Some(n) = stack.pop() {
        if !used.insert(n) || pool.is_dead(n) {
            continue;
        }
        for child in pool.data_in(n).iter().chain(pool.control_in(n).iter()) {
            if !used.contains(child) {
                stack.push(*child);
            }
        }
    }
}
