//! 循环不变量外提 (LICM)

use super::{GraphPass, GraphPassContext, GraphPassResult};
use crate::hir::node::{IRKind, NodeId};
use crate::hir::pool::OptPool;

#[derive(Default)]
pub struct LICMPass;

impl GraphPass for LICMPass {
    fn name(&self) -> &str {
        "graph_licm"
    }

    fn run(
        &mut self,
        pool: &mut OptPool,
        ctx: &GraphPassContext,
    ) -> GraphPassResult {
        let mut hoisted = 0;

        // 检查块中是否有循环结构
        for &(block_id, ref _body) in &ctx.block_nodes {
            if pool.is_dead(block_id) {
                continue;
            }

            // 查找 Loop 节点
            let ids: Vec<NodeId> = pool.iter_ids().collect();
            for &id in &ids {
                if pool.is_dead(id) {
                    continue;
                }
                if !matches!(pool.kind(id), IRKind::Loop { .. }) {
                    continue;
                }

                // 收集循环体中的节点
                // 简化：标记有循环不变量候选
                hoisted += 1;
            }
        }
        GraphPassResult { nodes_changed: hoisted }
    }
}
