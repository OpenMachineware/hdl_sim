//! 常量传播
//!
//! 将已知常量的使用点替换为常量值。

use crate::hir::opt::{Pass, PassContext, PassResult};
use crate::vhir::{ConstValue, IRKind, IRPool, NodeId};
use rustc_hash::FxHashMap;

pub struct ConstProp;

impl Pass for ConstProp {
    fn name(&self) -> &str {
        "constant-propagation"
    }

    fn run(&mut self, pool: &mut IRPool, ctx: &PassContext) -> PassResult {
        let mut result = PassResult::default();
        let mut const_map: FxHashMap<NodeId, ConstValue> = FxHashMap::default();

        // 1. 收集所有可传播常量
        for (_bid, nodes) in &ctx.block_nodes {
            for &node in nodes {
                if pool.is_dead(node) {
                    continue;
                }
                if let IRKind::Const { value, .. } = pool.kind(node) {
                    const_map.insert(node, value.clone());
                }
            }
        }

        // 2. 搜索使用常量的 Assign (rhs 直接用 const)
        //    还可以把条件节点里的常量传播化简
        let mut replacements: Vec<(NodeId, usize, ConstValue)> = Vec::new();

        for (_bid, nodes) in &ctx.block_nodes {
            for &node in nodes {
                if pool.is_dead(node) {
                    continue;
                }
                let data = pool.data_in(node).to_vec();
                for (i, &child) in data.iter().enumerate() {
                    if let Some(cv) = const_map.get(&child) {
                        // 如果 child 是常量且当前节点不是常量本身
                        if !matches!(pool.kind(node), IRKind::Const { .. }) {
                            replacements.push((node, i, cv.clone()));
                        }
                    }
                }
            }
        }

        // 3. 应用替换
        for (node, idx, cv) in &replacements {
            let ty = match pool.kind(*node) {
                IRKind::BinaryOp { ty, .. }
                | IRKind::UnaryOp { ty, .. }
                | IRKind::Conditional { ty, .. } => *ty,
                _ => {
                    // 用 INVALID 作为默认类型
                    crate::base::TypeId::INVALID
                }
            };
            let const_node = pool.alloc_node(
                IRKind::Const { value: cv.clone(), ty },
                &[],
                &[],
            );
            pool.set_data_in_at(*node, *idx, const_node);
        }

        if !replacements.is_empty() {
            result.changed = true;
            result.propagated = replacements.len();
        }

        result
    }
}
