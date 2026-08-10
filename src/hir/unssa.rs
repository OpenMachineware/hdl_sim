//! UnSSA - 将 SSA 形式转换回非 SSA 形式
//!
//! 核心操作：将 Phi 节点转换为多路选择器 (MUX)
//!
//! 转换规则：
//!   phi(x1, x2, x3) → mux(sel, x1, x2, x3)
//!   sel 由前驱基本块 ID 决定

use crate::base::TypeId;
use crate::hir::cfg::BasicBlockId;
use crate::hir::ssa::{PhiInfo, SSAInfo, SSAValueId};
use crate::vhir::{ConstValue, IRKind, NodeId, OptPool};
use rustc_hash::FxHashMap;

// ============================================================================
// UnSSA 构建器
// ============================================================================

pub struct UnSSABuilder<'p, 'a> {
    pool: &'p mut OptPool<'a>,
    ssa_info: &'a SSAInfo,
    /// 块总数
    block_count: u32,
    /// 每个基本块的选择器值 (BasicBlockId -> selector value)
    block_selectors: FxHashMap<BasicBlockId, NodeId>,
    /// 每个 SSA 值映射到最终的节点 ID
    value_to_node: FxHashMap<SSAValueId, NodeId>,
}

impl<'p, 'a> UnSSABuilder<'p, 'a> {
    pub fn new(
        pool: &'p mut OptPool<'a>,
        ssa_info: &'a SSAInfo,
        block_count: u32,
    ) -> Self {
        UnSSABuilder {
            pool,
            ssa_info,
            block_count,
            block_selectors: FxHashMap::default(),
            value_to_node: FxHashMap::default(),
        }
    }

    // ========================================================================
    // 公共接口
    // ========================================================================

    /// 执行 UnSSA 转换
    pub fn build(&mut self) -> UnSSAResult {
        let mut result = UnSSAResult::default();

        // 1. 为每个基本块分配选择器信号
        self.allocate_block_selectors();

        // 2. 将每个 Phi 节点转换为 MUX
        for phi in self.ssa_info.phis.clone() {
            let mux_node = self.convert_phi_to_mux(&phi);
            self.value_to_node.insert(phi.value, mux_node);
            result.mux_nodes.push(mux_node);
            result.phi_converted += 1;
        }

        // 3. 更新所有引用
        self.update_references();

        // 4. 清理 Phi 节点
        self.cleanup_phi_nodes();

        result
    }

    // ========================================================================
    // 步骤 1: 分配选择器信号
    // ========================================================================

    fn allocate_block_selectors(&mut self) {
        for idx in 0..self.block_count {
            let bid = BasicBlockId(idx);
            let selector = self.pool.alloc_node(
                IRKind::Const {
                    value: ConstValue::Int(idx as u64),
                    ty: TypeId::INVALID,
                },
                &[],
                &[],
            );
            self.block_selectors.insert(bid, selector);
        }
    }

    // ========================================================================
    // 步骤 2: Phi → MUX
    // ========================================================================

    fn convert_phi_to_mux(&mut self, phi: &PhiInfo) -> NodeId {
        let mut operands = Vec::new();

        if let Some(ssa_value) = self.ssa_info.values.get(phi.value.0 as usize)
        {
            for (block_id, value_id) in &ssa_value.phi_operands {
                let operand_node = self.get_value_node(*value_id);
                let selector =
                    self.block_selectors.get(block_id).copied().unwrap_or_else(
                        || {
                            let sel = self.pool.alloc_node(
                                IRKind::Const {
                                    value: ConstValue::Int(block_id.0 as u64),
                                    ty: TypeId::INVALID,
                                },
                                &[],
                                &[],
                            );
                            self.block_selectors.insert(*block_id, sel);
                            sel
                        },
                    );
                operands.push((selector, operand_node));
            }
        }

        if operands.is_empty() {
            return self.pool.alloc_node(
                IRKind::Const {
                    value: ConstValue::Undefined,
                    ty: TypeId::INVALID,
                },
                &[],
                &[],
            );
        }

        self.build_mux_tree(phi.ty, operands)
    }

    /// 构建 MUX 树
    fn build_mux_tree(
        &mut self,
        ty: TypeId,
        mut operands: Vec<(NodeId, NodeId)>,
    ) -> NodeId {
        self.deduplicate_operands(&mut operands);

        if operands.is_empty() {
            return self.pool.alloc_node(
                IRKind::Const { value: ConstValue::Undefined, ty },
                &[],
                &[],
            );
        }

        if operands.len() == 1 {
            return operands[0].1;
        }

        let mut current = operands.last().unwrap().1;
        for (sel, val) in operands.iter().rev().skip(1) {
            let mux = self.pool.alloc_node(
                IRKind::Conditional { ty },
                &[],
                &[*sel, *val, current],
            );
            current = mux;
        }

        current
    }

    fn deduplicate_operands(&self, operands: &mut Vec<(NodeId, NodeId)>) {
        let mut seen = FxHashMap::default();
        let mut to_remove = Vec::new();

        for (idx, (_sel, val)) in operands.iter().enumerate() {
            if let Some(&_first_idx) = seen.get(val) {
                to_remove.push(idx);
            } else {
                seen.insert(*val, idx);
            }
        }

        for &idx in to_remove.iter().rev() {
            operands.remove(idx);
        }
    }

    // ========================================================================
    // 步骤 3: 更新引用
    // ========================================================================

    fn update_references(&mut self) {
        // 遍历所有节点，替换 Phi 值引用为 MUX 节点
        let mut replacements: Vec<(NodeId, usize, NodeId)> = Vec::new();

        for (node_id, _) in self.pool.iter() {
            let data = self.pool.data_in(node_id).to_vec();
            for (i, child) in data.iter().enumerate() {
                if let Some(value_id) = self.find_ssa_value_for_node(*child) {
                    if let Some(&mux_node) = self.value_to_node.get(&value_id) {
                        replacements.push((node_id, i, mux_node));
                    }
                }
            }
        }

        for (node_id, idx, target) in replacements {
            self.pool.set_data_in_at(node_id, idx, target);
        }
    }

    fn find_ssa_value_for_node(&self, node_id: NodeId) -> Option<SSAValueId> {
        for value in &self.ssa_info.values {
            if let Some(def_node) = value.def_node {
                if def_node == node_id {
                    return Some(value.id);
                }
            }
        }
        None
    }

    // ========================================================================
    // 步骤 4: 清理 Phi 节点
    // ========================================================================

    fn cleanup_phi_nodes(&mut self) {
        for phi in &self.ssa_info.phis {
            self.pool.mark_dead(phi.phi_node);
        }
    }

    // ========================================================================
    // 辅助方法
    // ========================================================================

    fn get_value_node(&mut self, value_id: SSAValueId) -> NodeId {
        if let Some(&node) = self.value_to_node.get(&value_id) {
            return node;
        }

        if let Some(value) = self.ssa_info.values.get(value_id.0 as usize) {
            if let Some(def_node) = value.def_node {
                return def_node;
            }
        }

        self.pool.alloc_node(
            IRKind::Const { value: ConstValue::Undefined, ty: TypeId::INVALID },
            &[],
            &[],
        )
    }
}

// ============================================================================
// 结果
// ============================================================================

#[derive(Debug, Clone, Default)]
pub struct UnSSAResult {
    pub phi_converted: usize,
    pub mux_nodes: Vec<NodeId>,
}
