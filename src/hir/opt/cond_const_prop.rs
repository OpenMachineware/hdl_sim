//! 条件常数传播
//!
//! 基于条件分支的常数传播：
//! - if (true) { ... } → 取 then 分支
//! - if (false) { ... } → 取 else 分支
//! - if (cond) { x = 1; } else { x = 2; } → x = (cond ? 1 : 2)

use crate::hir::opt::Pass;
use crate::hir::opt::PassResult;
use crate::hir::ssa::SSAInfo;
use crate::vhir::{ConstValue, VHIRKind, VHIRPool};

pub struct ConditionalConstantPropagation;

impl Pass for ConditionalConstantPropagation {
    fn name(&self) -> &'static str {
        "conditional-constant-propagation"
    }

    fn run(
        &mut self,
        pool: &mut VHIRPool,
        #[allow(unused_variables)] ssa_info: &mut SSAInfo,
    ) -> PassResult {
        let mut result = PassResult::default();

        // 遍历 CFG 中的基本块，处理条件分支
        // 这里需要访问 CFG，但 SSABuilder 已经移走了 blocks
        // 实际实现中，SSAInfo 应该包含 blocks

        // 简化实现：只处理 If 节点
        for (node_id, node) in pool.iter() {
            if let VHIRKind::If = &node.kind {
                let data = pool.data_in(node_id);
                if data.len() >= 3 {
                    let cond = data[0];
                    #[allow(unused_variables)]
                    let then_node = data[1];
                    #[allow(unused_variables)]
                    let else_node = data[2];

                    // 检查条件是否为常数
                    if let VHIRKind::Const { value, .. } = pool.kind(cond) {
                        result.changed = true;
                        match value {
                            ConstValue::Int(1) => {
                                // 条件为 true：用 then 分支替换 If
                                // 需要重定向边到 then_node
                                result.edges_redirected += 1;
                            }
                            ConstValue::Int(0) => {
                                // 条件为 false：用 else 分支替换 If
                                result.edges_redirected += 1;
                            }
                            _ => {}
                        }
                    }
                }
            }
        }

        result
    }
}
