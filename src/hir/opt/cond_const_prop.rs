//! 条件常量传播
//!
//! 利用 If 条件为常量时简化控制流。

use crate::hir::opt::{Pass, PassContext, PassResult};
use crate::vhir::{ConstValue, IRKind, OptPool};

pub struct CondConstProp;

impl<'a> Pass<'a> for CondConstProp {
    fn name(&self) -> &str {
        "cond-const-prop"
    }

    fn run(
        &mut self,
        pool: &mut OptPool<'a>,
        ctx: &mut PassContext,
    ) -> PassResult {
        let mut result = PassResult::default();

        // 检查 If 节点，当条件为常量时折叠分支
        for (_bid, nodes) in &ctx.block_nodes {
            for &node in nodes {
                if pool.is_dead(node) {
                    continue;
                }
                if !matches!(pool.kind(node), IRKind::If) {
                    continue;
                }
                let data = pool.data_in(node).to_vec();
                if data.is_empty() {
                    continue;
                }
                let cond = data[0];

                if let IRKind::Const { value: ConstValue::Int(v), .. } =
                    pool.kind(cond)
                {
                    // 条件为常量：移除不可达分支
                    let taken = *v != 0;
                    let dead_idx = if taken { 2 } else { 1 }; // 2=else, 1=then

                    if let Some(&dead_node) = data.get(dead_idx) {
                        pool.mark_dead(dead_node);
                        result.changed = true;
                        result.dead_nodes += 1;
                    }
                }
            }
        }

        result
    }
}
