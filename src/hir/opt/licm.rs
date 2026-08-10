//! 循环不变代码外提 (LICM)
//!
//! 识别循环中操作数均来自循环外部的不变计算，
//! 将其移到循环前置块中执行。

use crate::hir::opt::{Pass, PassContext, PassResult};
use crate::vhir::{IRKind, OptPool};
use rustc_hash::FxHashSet;

pub struct LicsPass;

impl<'a> Pass<'a> for LicsPass {
    fn name(&self) -> &str {
        "licm"
    }

    fn run(&mut self, pool: &mut OptPool<'a>, ctx: &PassContext) -> PassResult {
        let result = PassResult::default();

        // 检测循环：扫描所有 Loop 节点，找到循环 header
        let mut loop_headers = FxHashSet::default();
        for (_bid, nodes) in &ctx.block_nodes {
            for &n in nodes {
                if matches!(pool.kind(n), IRKind::Loop { .. }) {
                    loop_headers.insert(_bid);
                }
            }
        }

        if loop_headers.is_empty() {
            return result;
        }

        // 简化 LICM：对于循环体中的常量运算，
        // 如果操作数都是常量，移到 header 之前。
        // 更深层的不变性分析需要 dominator 信息，
        // 此处提供框架并在有 SSAInfo 时做完整分析。

        // TODO: 完整实现需要 dominator tree + natural loop detection.
        // 当前版本提供框架，在后续迭代中完善。

        result
    }
}
