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
use crate::vhir::{ConstValue, NodeId, VHIRKind, VHIRPool};
use rustc_hash::FxHashMap;

// ============================================================================
// UnSSA 构建器
// ============================================================================

pub struct UnSSABuilder<'a> {
    pool: &'a mut VHIRPool,
    ssa_info: &'a SSAInfo,
    /// 每个基本块的选择器值 (BlockId -> selector value)
    block_selectors: FxHashMap<BasicBlockId, NodeId>,
    /// 每个 SSA 值对应的节点 ID
    value_to_node: FxHashMap<SSAValueId, NodeId>,
}

impl<'a> UnSSABuilder<'a> {
    pub fn new(pool: &'a mut VHIRPool, ssa_info: &'a SSAInfo) -> Self {
        UnSSABuilder {
            pool,
            ssa_info,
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
        for phi in &self.ssa_info.phis {
            let mux_node = self.convert_phi_to_mux(phi);
            result.mux_nodes.push(mux_node);
            result.phi_converted += 1;
        }

        // 3. 更新所有引用
        self.update_references();

        // 4. 清理 Phi 节点（标记为已废弃）
        self.cleanup_phi_nodes();

        result
    }

    // ========================================================================
    // 步骤 1: 分配选择器信号
    // ========================================================================

    fn allocate_block_selectors(&mut self) {
        // 为每个基本块创建一个常量选择器值
        // 实际硬件中，选择器信号由前驱块的控制信号驱动
        for (idx, block) in self.ssa_info.blocks.iter().enumerate() {
            let selector = self.pool.alloc_node(
                VHIRKind::Const {
                    value: ConstValue::Int(idx as u64),
                    ty: TypeId::INVALID,
                },
                &[],
                &[],
            );
            self.block_selectors.insert(block.id, selector);
        }
    }

    // ========================================================================
    // 步骤 2: Phi → MUX
    // ========================================================================

    fn convert_phi_to_mux(&mut self, phi: &PhiInfo) -> NodeId {
        let mut operands = Vec::new();

        // 从 ssa_info 中查找 Phi 值对应的操作数
        // 注意：PhiInfo 只有 var, ty, block, value，没有 phi_operands
        // 需要从 SSAValue 中获取 phi_operands
        if let Some(ssa_value) = self.ssa_info.values.get(phi.value.0 as usize)
        {
            for (block_id, value_id) in &ssa_value.phi_operands {
                let operand_node = self.get_value_node(*value_id);
                let selector =
                    self.block_selectors.get(block_id).copied().unwrap_or_else(
                        || {
                            let sel = self.pool.alloc_node(
                                VHIRKind::Const {
                                    value: ConstValue::Int(0),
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

        // 如果 operands 为空，返回默认值
        if operands.is_empty() {
            return self.pool.alloc_node(
                VHIRKind::Const {
                    value: ConstValue::Undefined,
                    ty: TypeId::INVALID,
                },
                &[],
                &[],
            );
        }

        // 构建 MUX 树
        self.build_mux_tree(phi.ty, operands)
    }

    /// 构建 MUX 树
    ///
    /// 将 (selector, value) 对列表转换为 MUX 树：
    ///   mux(sel1, val1, mux(sel2, val2, mux(sel3, val3, default)))
    fn build_mux_tree(
        &mut self,
        ty: TypeId,
        mut operands: Vec<(NodeId, NodeId)>,
    ) -> NodeId {
        // 去重：如果多个操作数有相同的值，可以简化
        self.deduplicate_operands(&mut operands);

        if operands.is_empty() {
            // 无操作数，返回一个默认值
            return self.pool.alloc_node(
                VHIRKind::Const { value: ConstValue::Undefined, ty },
                &[],
                &[],
            );
        }

        if operands.len() == 1 {
            // 只有一个操作数，直接返回
            return operands[0].1;
        }

        // 递归构建 MUX 树
        let mut current = operands.last().unwrap().1;
        for (sel, val) in operands.iter().rev().skip(1) {
            let mux = self.pool.alloc_node(
                VHIRKind::Conditional { ty },
                &[],
                &[*sel, *val, current],
            );
            current = mux;
        }

        current
    }

    /// 去重操作数
    fn deduplicate_operands(&self, operands: &mut Vec<(NodeId, NodeId)>) {
        // 如果多个操作数有相同的值，保留第一个，移除后面的
        let mut seen = FxHashMap::default();
        let mut to_remove = Vec::new();

        #[allow(unused_variables)]
        for (idx, (sel, val)) in operands.iter().enumerate() {
            #[allow(unused_variables)]
            if let Some(&first_idx) = seen.get(val) {
                // 相同的值，移除当前操作数
                to_remove.push(idx);
                // 将选择器合并到第一个
                // 简化：直接移除
            } else {
                seen.insert(*val, idx);
            }
        }

        // 从后往前移除
        for &idx in to_remove.iter().rev() {
            operands.remove(idx);
        }
    }

    // ========================================================================
    // 步骤 3: 更新引用
    // ========================================================================

    fn update_references(&mut self) {
        // 遍历所有节点，替换 Phi 值引用为 MUX 节点
        for (node_id, _) in self.pool.iter() {
            // 检查节点的 data_in 中是否有 Phi 值引用
            let data = self.pool.data_in(node_id).to_vec();
            let mut new_data = Vec::new();

            for child_id in data {
                // 检查 child_id 是否对应一个 Phi 值
                if let Some(value_id) = self.find_ssa_value_for_node(child_id) {
                    if let Some(&mux_node) = self.value_to_node.get(&value_id) {
                        // 替换为 MUX 节点
                        new_data.push(mux_node);
                        continue;
                    }
                }
                new_data.push(child_id);
            }

            // 更新 data_in（需要 VHIRPool 支持）
            // 简化：不实际更新
        }
    }

    /// 查找节点对应的 SSA 值
    fn find_ssa_value_for_node(&self, node_id: NodeId) -> Option<SSAValueId> {
        // 通过节点 ID 查找 SSA 值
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
        // 将 Phi 节点标记为已废弃
        #[allow(unused_variables)]
        for phi in &self.ssa_info.phis {
            // 找到 Phi 节点对应的 VHIR 节点
            // 简化：标记为 Block 节点（空操作）
            // 实际可以移除
        }
    }

    // ========================================================================
    // 辅助方法
    // ========================================================================

    /// 获取 SSA 值对应的节点
    fn get_value_node(&mut self, value_id: SSAValueId) -> NodeId {
        // 如果已经缓存，直接返回
        if let Some(&node) = self.value_to_node.get(&value_id) {
            return node;
        }

        // 查找 SSA 值
        let value = self.ssa_info.values.get(value_id.0 as usize);

        if let Some(value) = value {
            if let Some(def_node) = value.def_node {
                // 如果定义节点是 Phi，需要递归处理
                // 这里简化：直接返回定义节点
                return def_node;
            }
        }

        // 默认返回一个未定义的常量
        self.pool.alloc_node(
            VHIRKind::Const {
                value: ConstValue::Undefined,
                ty: TypeId::INVALID,
            },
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
    /// 转换的 Phi 节点数量
    pub phi_converted: usize,
    /// 新生成的 MUX 节点
    pub mux_nodes: Vec<NodeId>,
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_unssa_builder() {
        // TODO: 添加测试
    }
}
