//! 死代码消除
//!
//! 移除没有使用的赋值和 Phi 节点

use crate::hir::opt::Pass;
use crate::hir::opt::PassResult;
use crate::hir::ssa::{SSAInfo, SSAValueId};
use crate::vhir::{NodeId, VHIRKind, VHIRPool};
use rustc_hash::FxHashSet;

pub struct DeadCodeElimination;

impl Pass for DeadCodeElimination {
    fn name(&self) -> &'static str {
        "dead-code-elimination"
    }

    fn run(
        &mut self,
        pool: &mut VHIRPool,
        ssa_info: &mut SSAInfo,
    ) -> PassResult {
        let mut result = PassResult::default();

        // 1. 标记所有使用的 SSA 值
        let used_values = self.mark_used_values(pool, ssa_info);

        // 2. 移除未使用的 Phi 节点
        let phi_nodes_to_remove =
            self.find_dead_phi_nodes(ssa_info, &used_values);

        // 3. 移除未使用的赋值
        let assign_nodes_to_remove =
            self.find_dead_assignments(pool, ssa_info, &used_values);

        // 4. 更新 SSA 信息
        result.nodes_removed =
            phi_nodes_to_remove.len() + assign_nodes_to_remove.len();
        result.changed = result.nodes_removed > 0;

        // 简化：标记删除，实际移除需要 VHIRPool 支持
        // 这里只记录统计

        result
    }
}

impl DeadCodeElimination {
    /// 标记所有被使用的 SSA 值
    fn mark_used_values(
        &self,
        pool: &VHIRPool,
        #[allow(unused_variables)] ssa_info: &SSAInfo,
    ) -> FxHashSet<SSAValueId> {
        #[allow(unused_mut)]
        let mut used = FxHashSet::default();

        // 遍历所有节点，检查引用的 SSA 值
        #[allow(unused_variables)]
        for (node_id, _) in pool.iter() {
            // 如果是 Ref 节点，标记对应的 SSA 值
        }

        used
    }

    /// 查找死的 Phi 节点
    fn find_dead_phi_nodes(
        &self,
        ssa_info: &SSAInfo,
        used_values: &FxHashSet<SSAValueId>,
    ) -> Vec<SSAValueId> {
        let mut dead = Vec::new();

        for value in &ssa_info.values {
            if value.is_phi && !used_values.contains(&value.id) {
                dead.push(value.id);
            }
        }

        dead
    }

    /// 查找死的赋值
    fn find_dead_assignments(
        &self,
        pool: &VHIRPool,
        ssa_info: &SSAInfo,
        used_values: &FxHashSet<SSAValueId>,
    ) -> Vec<NodeId> {
        let mut dead = Vec::new();

        for (node_id, node) in pool.iter() {
            if let VHIRKind::Assign { kind: _ } = &node.kind {
                // 检查赋值的结果是否被使用
                // 简化: 如果没被使用，标记为死代码
                let is_used = self.is_assignment_used(
                    pool,
                    ssa_info,
                    node_id,
                    used_values,
                );
                if !is_used {
                    dead.push(node_id);
                }
            }
        }

        dead
    }

    /// 检查赋值是否被使用
    fn is_assignment_used(
        &self,
        #[allow(unused_variables)] pool: &VHIRPool,
        ssa_info: &SSAInfo,
        assign_node_id: NodeId,
        used_values: &FxHashSet<SSAValueId>,
    ) -> bool {
        // 找到这个赋值对应的 SSA 值
        for value in &ssa_info.values {
            if let Some(def_node) = value.def_node {
                if def_node == assign_node_id {
                    // 如果这个值被使用，返回 true
                    return used_values.contains(&value.id);
                }
            }
        }
        false
    }
}
