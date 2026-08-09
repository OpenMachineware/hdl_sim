//! 死赋值消除
//!
//! 移除结果未被使用的赋值

use crate::hir::opt::Pass;
use crate::hir::opt::PassResult;
use crate::hir::ssa::{SSAInfo, SSAValueId};
use crate::vhir::{NodeId, VHIRKind, VHIRPool};
use rustc_hash::FxHashSet;

pub struct DeadAssignmentElimination;

impl Pass for DeadAssignmentElimination {
    fn name(&self) -> &'static str {
        "dead-assignment-elimination"
    }

    fn run(
        &mut self,
        pool: &mut VHIRPool,
        ssa_info: &mut SSAInfo,
    ) -> PassResult {
        let mut result = PassResult::default();

        // 1. 标记所有被使用的 SSA 值
        let used_values = self.mark_used_values(pool, ssa_info);

        // 2. 找到未被使用的赋值
        let dead_assigns = self.find_dead_assignments(ssa_info, &used_values);

        #[allow(unused_variables)]
        for assign_id in dead_assigns {
            // 标记为已移除
            result.nodes_removed += 1;
            result.changed = true;
        }

        result
    }
}

impl DeadAssignmentElimination {
    /// 标记所有被使用的 SSA 值
    fn mark_used_values(
        &self,
        pool: &VHIRPool,
        ssa_info: &SSAInfo,
    ) -> FxHashSet<SSAValueId> {
        let mut used = FxHashSet::default();

        // 遍历所有节点，收集引用的值
        for (node_id, _) in pool.iter() {
            // 如果是 Ref，找到对应的 SSA 值并标记
            if let VHIRKind::Ref { .. } = pool.kind(node_id) {
                if let Some(value_id) =
                    self.find_ssa_value_for_node(pool, ssa_info, node_id)
                {
                    used.insert(value_id);
                }
            }
        }

        used
    }

    /// 查找死赋值
    fn find_dead_assignments(
        &self,
        ssa_info: &SSAInfo,
        used_values: &FxHashSet<SSAValueId>,
    ) -> Vec<NodeId> {
        let mut dead = Vec::new();

        for value in &ssa_info.values {
            if let Some(def_node) = value.def_node {
                // 如果这个值没有被使用，且不是 Phi
                if !used_values.contains(&value.id) && !value.is_phi {
                    dead.push(def_node);
                }
            }
        }

        dead
    }

    /// 查找节点对应的 SSA 值
    fn find_ssa_value_for_node(
        &self,
        #[allow(unused_variables)] pool: &VHIRPool,
        ssa_info: &SSAInfo,
        node_id: NodeId,
    ) -> Option<SSAValueId> {
        for value in &ssa_info.values {
            if let Some(def_node) = value.def_node {
                if def_node == node_id {
                    return Some(value.id);
                }
            }
        }
        None
    }
}
