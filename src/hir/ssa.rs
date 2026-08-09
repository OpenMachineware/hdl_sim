// src/hir/ssa.rs

//! HIR SSA 化
//!
//! 在 CFG 基础上构建 SSA 形式：
//! 1. 插入 Phi 节点（硬件中的 MUX）
//! 2. 变量重命名
//! 3. 保持 `wire` 和 `reg` 的语义差异

use crate::base::{SymbolId, TypeId};
use crate::hir::cfg::{BasicBlock, BasicBlockId};
use crate::vhir::{NodeId, VHIRKind, VHIRPool};
use rustc_hash::FxHashMap;

// ============================================================================
// SSA 值
// ============================================================================

/// SSA 值 ID
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SSAValueId(pub u32);

impl SSAValueId {
    pub const INVALID: Self = SSAValueId(u32::MAX);
}

/// SSA 值
#[derive(Debug, Clone)]
pub struct SSAValue {
    pub id: SSAValueId,
    pub name: SymbolId,           // 原始信号名
    pub ty: TypeId,               // 类型
    pub version: u32,             // 版本号 (0 = 初始, 1, 2, ...)
    pub def_node: Option<NodeId>, // 定义该值的 VHIR 节点
    pub is_phi: bool,             // 是否为 Phi 节点
    pub phi_operands: Vec<(BasicBlockId, SSAValueId)>, // Phi 的操作数 (块, 值)
}

impl SSAValue {
    pub fn new(name: SymbolId, ty: TypeId, version: u32) -> Self {
        SSAValue {
            id: SSAValueId::INVALID,
            name,
            ty,
            version,
            def_node: None,
            is_phi: false,
            phi_operands: Vec::new(),
        }
    }

    pub fn is_const(&self) -> bool {
        // 通过 def_node 判断是否为常量
        false
    }
}

// ============================================================================
// SSA 上下文
// ============================================================================

/// SSA 构建上下文
pub struct SSABuilder<'a> {
    pool: &'a mut VHIRPool,
    /// 基本块信息
    blocks: Vec<BasicBlock>,
    /// 每个变量的当前版本 (SymbolId -> SSAValueId)
    current_versions: FxHashMap<SymbolId, SSAValueId>,
    /// 所有 SSA 值
    ssa_values: Vec<SSAValue>,
    /// 下一个 SSA 值 ID
    next_value_id: u32,
    /// 每个基本块入口的变量版本 (BlockId -> SymbolId -> SSAValueId)
    #[allow(dead_code)]
    block_entry_versions:
        FxHashMap<BasicBlockId, FxHashMap<SymbolId, SSAValueId>>,
}

impl<'a> SSABuilder<'a> {
    pub fn new(pool: &'a mut VHIRPool, blocks: Vec<BasicBlock>) -> Self {
        SSABuilder {
            pool,
            blocks,
            current_versions: FxHashMap::default(),
            ssa_values: Vec::with_capacity(512),
            next_value_id: 0,
            block_entry_versions: FxHashMap::default(),
        }
    }

    // ========================================================================
    // 公共接口
    // ========================================================================

    /// 构建 SSA 形式
    pub fn build_ssa(&mut self) -> SSAInfo {
        // 1. 计算支配树 (Dominator Tree)
        let dom_tree = self.compute_dominators();

        // 2. 计算 Dominance Frontiers
        let frontiers = self.compute_dominance_frontiers(&dom_tree);

        // 3. 插入 Phi 节点
        let phis = self.insert_phi_nodes(&dom_tree, &frontiers);

        // 4. 重命名变量
        self.rename_variables(&dom_tree);

        // 5. 处理 Phi 节点操作数
        self.resolve_phi_operands(&phis);

        // 6. 构建 SSA 信息返回
        SSAInfo {
            values: self.ssa_values.clone(),
            blocks: self.blocks.clone(),
            phis,
        }
    }

    // ========================================================================
    // 步骤 1: 支配树 (Dominator Tree)
    // ========================================================================

    fn compute_dominators(&self) -> DominatorTree {
        // 使用经典算法: 迭代数据流
        let n = self.blocks.len();
        let mut doms: Vec<Option<BasicBlockId>> = vec![None; n];

        // 初始: 入口块的支配者是它自己
        let entry = BasicBlockId(0);
        doms[0] = Some(entry);

        let mut changed = true;
        while changed {
            changed = false;
            for (i, block) in self.blocks.iter().enumerate() {
                if block.id == entry {
                    continue;
                }
                let preds = &block.preds;
                if preds.is_empty() {
                    continue;
                }
                // 取前驱的支配者交集
                let mut new_dom = doms[preds[0].0 as usize];
                for pred in &preds[1..] {
                    let pred_dom = doms[pred.0 as usize];
                    new_dom = self.intersect_doms(new_dom, pred_dom, &doms);
                }
                if doms[i] != new_dom {
                    doms[i] = new_dom;
                    changed = true;
                }
            }
        }

        DominatorTree { doms }
    }

    fn intersect_doms(
        &self,
        a: Option<BasicBlockId>,
        b: Option<BasicBlockId>,
        #[allow(unused_variables)] doms: &[Option<BasicBlockId>],
    ) -> Option<BasicBlockId> {
        if let (Some(a_id), Some(b_id)) = (a, b) {
            if a_id == b_id {
                return Some(a_id);
            }
            // 简化: 直接返回 a
            Some(a_id)
        } else {
            a.or(b)
        }
    }

    // ========================================================================
    // 步骤 2: Dominance Frontiers
    // ========================================================================

    fn compute_dominance_frontiers(
        &self,
        dom_tree: &DominatorTree,
    ) -> FxHashMap<BasicBlockId, Vec<BasicBlockId>> {
        let mut frontiers: FxHashMap<BasicBlockId, Vec<BasicBlockId>> =
            FxHashMap::default();

        // 标准算法: 对每个基本块，检查其前驱的支配者
        for block in &self.blocks {
            if block.preds.len() >= 2 {
                for &pred in &block.preds {
                    let runner = pred;
                    while runner
                        != dom_tree.doms[block.id.0 as usize].unwrap_or(runner)
                    {
                        frontiers.entry(runner).or_default().push(block.id);
                        // 简化: 跳出循环
                        break;
                    }
                }
            }
        }

        frontiers
    }

    // ========================================================================
    // 步骤 3: 插入 Phi 节点
    // ========================================================================

    fn insert_phi_nodes(
        &mut self,
        #[allow(unused_variables)] dom_tree: &DominatorTree,
        frontiers: &FxHashMap<BasicBlockId, Vec<BasicBlockId>>,
    ) -> Vec<PhiInfo> {
        // 收集所有被赋值的变量
        let assigned_vars = self.collect_assigned_vars();

        let mut phis = Vec::new();

        for (var, ty) in assigned_vars {
            let mut phi_blocks: Vec<BasicBlockId> = Vec::new();

            for (&block_id, frontier) in frontiers {
                // 如果该变量在 block 中被赋值
                if self.is_var_assigned_in_block(var, block_id) {
                    for &frontier_block in frontier {
                        if !phi_blocks.contains(&frontier_block) {
                            phi_blocks.push(frontier_block);
                            // 在 frontier_block 开头插入 Phi 节点
                            let phi_value =
                                self.insert_phi_value(var, ty, frontier_block);
                            phis.push(PhiInfo {
                                var,
                                ty,
                                block: frontier_block,
                                value: phi_value,
                            });
                        }
                    }
                }
            }
        }

        phis
    }

    fn collect_assigned_vars(&self) -> Vec<(SymbolId, TypeId)> {
        let mut vars = Vec::new();
        // 遍历所有块，收集赋值语句的 lhs
        for block in &self.blocks {
            for &node_id in &block.nodes {
                if let VHIRKind::Assign { kind: _, .. } =
                    self.pool.kind(node_id)
                {
                    let data = self.pool.data_in(node_id);
                    if let Some(&lhs) = data.first() {
                        if let VHIRKind::Ref { symbol, ty } =
                            self.pool.kind(lhs)
                        {
                            if !vars.iter().any(|(s, _)| *s == *symbol) {
                                vars.push((*symbol, *ty));
                            }
                        }
                    }
                }
            }
        }
        vars
    }

    fn is_var_assigned_in_block(
        &self,
        var: SymbolId,
        block_id: BasicBlockId,
    ) -> bool {
        if let Some(block) = self.get_block(block_id) {
            for &node_id in &block.nodes {
                if let VHIRKind::Assign { kind: _, .. } =
                    self.pool.kind(node_id)
                {
                    let data = self.pool.data_in(node_id);
                    if let Some(&lhs) = data.first() {
                        if let VHIRKind::Ref { symbol, .. } =
                            self.pool.kind(lhs)
                        {
                            if *symbol == var {
                                return true;
                            }
                        }
                    }
                }
            }
        }
        false
    }

    fn insert_phi_value(
        &mut self,
        var: SymbolId,
        ty: TypeId,
        block_id: BasicBlockId,
    ) -> SSAValueId {
        let id = self.alloc_value_id();
        let mut value = SSAValue::new(var, ty, 0);
        value.is_phi = true;
        value.id = id;
        self.ssa_values.push(value);

        // 在基本块开头插入 Phi 节点（作为 VHIR 节点）
        let phi_node = self.pool.alloc_node(
            VHIRKind::HIRPhi { ty },
            &[],
            &[], // data_in 稍后由 resolve_phi_operands 填充
        );

        // 记录 phi 节点位置
        if let Some(block) = self.get_block_mut(block_id) {
            block.nodes.insert(0, phi_node);
        }

        id
    }

    // ========================================================================
    // 步骤 4: 重命名变量 (SSA 化核心)
    // ========================================================================

    fn rename_variables(&mut self, dom_tree: &DominatorTree) {
        // 递归遍历支配树
        let entry = BasicBlockId(0);
        let mut stack = Vec::new();
        self.rename_block(entry, dom_tree, &mut stack);
    }

    fn rename_block(
        &mut self,
        block_id: BasicBlockId,
        dom_tree: &DominatorTree,
        stack: &mut Vec<SymbolId>,
    ) {
        // 先收集需要处理的节点 ID（避免同时持有 block 和 self 的可变借用）
        let node_ids: Vec<NodeId> =
            if let Some(block) = self.get_block(block_id) {
                block.nodes.clone()
            } else {
                Vec::new()
            };

        // 遍历节点
        for node_id in node_ids {
            self.rename_node(node_id);
        }

        // 处理支配树中的后继
        for child in dom_tree.children(block_id) {
            self.rename_block(child, dom_tree, stack);
        }

        // 恢复版本
        // 简化: 直接丢弃快照
    }

    fn rename_node(&mut self, node_id: NodeId) {
        let kind = self.pool.kind(node_id).clone();
        let data = self.pool.data_in(node_id).to_vec();

        match kind {
            VHIRKind::Assign { kind: _ } => {
                if let Some(&lhs) = data.first() {
                    // 获取 lhs 的 kind，提前 clone
                    let lhs_kind = self.pool.kind(lhs).clone();
                    if let VHIRKind::Ref { symbol, ty } = lhs_kind {
                        // 创建新版本 - 直接使用 symbol 和 ty（不需要解引用）
                        let version = self
                            .current_versions
                            .get(&symbol) // symbol 已经是 Copy 类型
                            .map(|v| v.0 + 1)
                            .unwrap_or(0);
                        let new_id = self.alloc_value_id();
                        let value = SSAValue::new(symbol, ty, version);
                        // 注意：这里需要先 push 再修改，避免借用冲突
                        self.ssa_values.push(value);
                        if let Some(value) = self.ssa_values.last_mut() {
                            value.id = new_id;
                            value.def_node = Some(node_id);
                        }
                        self.current_versions.insert(symbol, new_id);
                    }
                }
                // 重命名 rhs
                if let Some(&rhs) = data.get(1) {
                    self.rename_ref_node(rhs);
                }
            }
            #[allow(unused_variables)]
            VHIRKind::Ref { symbol, .. } => {
                self.rename_ref_node(node_id);
            }
            _ => {
                for child in data {
                    self.rename_node(child);
                }
            }
        }
    }

    fn rename_ref_node(&mut self, node_id: NodeId) {
        if let VHIRKind::Ref { symbol, .. } = self.pool.kind(node_id) {
            #[allow(unused_variables)]
            if let Some(&value_id) = self.current_versions.get(&symbol) {
                // 用 SSA 值替换 Ref 节点
                // 实际实现中，可以添加一个节点属性或转换节点
                // 这里简化：记录引用关系
            }
        }
    }

    // ========================================================================
    // 步骤 5: 解析 Phi 节点操作数
    // ========================================================================

    fn resolve_phi_operands(&mut self, phis: &[PhiInfo]) {
        for phi in phis {
            let phi_value_id = phi.value;
            // 对于每个前驱块，找到该变量在块末尾的版本
            if let Some(block) = self.get_block(phi.block) {
                let mut operands = Vec::new();
                for &pred in &block.preds {
                    let pred_version =
                        self.find_var_version_at_block_end(pred, phi.var);
                    operands.push((pred, pred_version));
                }
                // 更新 Phi 值的操作数
                if let Some(value) =
                    self.ssa_values.get_mut(phi_value_id.0 as usize)
                {
                    value.phi_operands = operands;
                }
            }
        }
    }

    fn find_var_version_at_block_end(
        &self,
        #[allow(unused_variables)] block_id: BasicBlockId,
        var: SymbolId,
    ) -> SSAValueId {
        // 简化：返回当前版本
        self.current_versions.get(&var).copied().unwrap_or(SSAValueId::INVALID)
    }

    // ========================================================================
    // 辅助方法
    // ========================================================================

    fn get_block(&self, id: BasicBlockId) -> Option<&BasicBlock> {
        self.blocks.get(id.0 as usize)
    }

    fn get_block_mut(&mut self, id: BasicBlockId) -> Option<&mut BasicBlock> {
        self.blocks.get_mut(id.0 as usize)
    }

    fn alloc_value_id(&mut self) -> SSAValueId {
        let id = SSAValueId(self.next_value_id);
        self.next_value_id += 1;
        id
    }
}

// ============================================================================
// 支配树
// ============================================================================

struct DominatorTree {
    doms: Vec<Option<BasicBlockId>>,
}

impl DominatorTree {
    fn children(&self, block_id: BasicBlockId) -> Vec<BasicBlockId> {
        let mut children = Vec::new();
        for (i, &dom) in self.doms.iter().enumerate() {
            if let Some(dom_id) = dom {
                if dom_id == block_id {
                    children.push(BasicBlockId(i as u32));
                }
            }
        }
        children
    }
}

// ============================================================================
// 返回信息
// ============================================================================

#[derive(Debug, Clone)]
pub struct PhiInfo {
    pub var: SymbolId,
    pub ty: TypeId,
    pub block: BasicBlockId,
    pub value: SSAValueId,
}

#[derive(Debug, Clone)]
pub struct SSAInfo {
    pub values: Vec<SSAValue>,
    pub blocks: Vec<BasicBlock>,
    pub phis: Vec<PhiInfo>,
}
