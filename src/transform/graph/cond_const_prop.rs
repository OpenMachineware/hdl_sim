//! 条件常量传播 - 简化版

use super::{GraphPass, GraphPassContext, GraphPassResult, int_value};
use crate::hir::node::{IRKind, NodeId};
use crate::hir::pool::OptPool;

#[derive(Default)]
pub struct CondConstProp;

impl GraphPass for CondConstProp {
    fn name(&self) -> &str {
        "graph_cond_const_prop"
    }

    fn run(
        &mut self,
        pool: &mut OptPool,
        _ctx: &GraphPassContext,
    ) -> GraphPassResult {
        let ids: Vec<NodeId> = pool.iter_ids().collect();
        let mut changed = 0;

        for id in ids {
            if pool.is_dead(id) {
                continue;
            }
            if !matches!(pool.kind(id), IRKind::If) {
                continue;
            }

            // 检查 If 的条件
            let data = pool.data_in(id);
            if data.is_empty() {
                continue;
            }
            let cond_val = int_value(pool.kind(data[0]));

            if cond_val.is_some() {
                // 条件恒定，可以标记不可达控制边
                // 简化实现：只是标记已检测到
                changed += 1;
            }
        }
        GraphPassResult { nodes_changed: changed }
    }
}
