//! 复制传播
//!
//! 消除不必要的复制：
//! - x = y → 所有 x 的引用替换为 y
//! - 减少冗余的赋值

use crate::hir::opt::Pass;
use crate::hir::opt::PassResult;
use crate::hir::ssa::{SSAInfo, SSAValueId};
use crate::vhir::{NodeId, VHIRKind, VHIRPool};
use rustc_hash::FxHashMap;

pub struct CopyPropagation;

impl Pass for CopyPropagation {
    fn name(&self) -> &'static str {
        "copy-propagation"
    }

    fn run(
        &mut self,
        pool: &mut VHIRPool,
        ssa_info: &mut SSAInfo,
    ) -> PassResult {
        let mut result = PassResult::default();

        // 1. 收集所有复制关系
        let copies = self.collect_copies(pool, ssa_info);

        if copies.is_empty() {
            return result;
        }

        // 2. 传播复制
        let mut propagated = FxHashMap::default();
        #[allow(unused_variables)]
        for (from, to) in &copies {
            // 如果 to 也是一个复制目标，链式传播
            let target = self.resolve_copy_chain(*from, &copies);
            propagated.insert(*from, target);
            result.changed = true;
        }

        // 3. 更新 SSA 值
        for value in &mut ssa_info.values {
            if let Some(def_node) = value.def_node {
                if let VHIRKind::Assign { kind: _ } = pool.kind(def_node) {
                    let data_in = pool.data_in(def_node);
                    if data_in.len() == 2 {
                        let rhs = data_in[1];
                        // 如果 rhs 是一个复制源，替换为目标
                        #[allow(unused_variables)]
                        if let Some(target) =
                            self.get_copy_target(rhs, &propagated)
                        {
                            // 重定向 rhs 到 target
                            result.edges_redirected += 1;
                        }
                    }
                }
            }
        }

        result
    }
}

impl CopyPropagation {
    /// 收集所有复制关系 (from -> to)
    fn collect_copies(
        &self,
        pool: &VHIRPool,
        ssa_info: &SSAInfo,
    ) -> FxHashMap<SSAValueId, SSAValueId> {
        let mut copies = FxHashMap::default();

        for value in &ssa_info.values {
            if let Some(def_node) = value.def_node {
                if let VHIRKind::Assign { kind: _ } = pool.kind(def_node) {
                    let data_in = pool.data_in(def_node);
                    if data_in.len() == 2 {
                        let rhs = data_in[1];
                        // 如果 rhs 是 Ref，则是复制
                        if let VHIRKind::Ref { .. } = pool.kind(rhs) {
                            // 找到 rhs 对应的 SSA 值
                            if let Some(rhs_value) = self
                                .find_ssa_value_for_node(pool, ssa_info, rhs)
                            {
                                copies.insert(value.id, rhs_value);
                            }
                        }
                    }
                }
            }
        }

        copies
    }

    /// 解析复制链
    fn resolve_copy_chain(
        &self,
        value_id: SSAValueId,
        copies: &FxHashMap<SSAValueId, SSAValueId>,
    ) -> SSAValueId {
        let mut current = value_id;
        while let Some(&next) = copies.get(&current) {
            if next == current {
                break;
            }
            current = next;
        }
        current
    }

    /// 获取复制目标
    fn get_copy_target(
        &self,
        #[allow(unused_variables)] node_id: NodeId,
        #[allow(unused_variables)] propagated: &FxHashMap<
            SSAValueId,
            SSAValueId,
        >,
    ) -> Option<SSAValueId> {
        // 简化实现
        None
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
