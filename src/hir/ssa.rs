// src/hir/ssa.rs

//! HIR SSA 化
//!
//! 在 CFG 基础上构建 SSA 形式：
//! 1. 插入 Phi 节点（硬件中的 MUX）
//! 2. 变量重命名
//! 3. 保持 `wire` 和 `reg` 的语义差异

use crate::base::{SymbolId, TypeId};
use crate::hir::cfg::BasicBlockId;
use crate::vhir::{IRKind, NodeId, OptPool};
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
    pub name: SymbolId,
    pub ty: TypeId,
    pub version: u32,
    pub def_node: Option<NodeId>,
    pub is_phi: bool,
    pub phi_operands: Vec<(BasicBlockId, SSAValueId)>,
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
}

// ============================================================================
// Phi 信息
// ============================================================================

#[derive(Debug, Clone)]
pub struct PhiInfo {
    pub var: SymbolId,
    pub ty: TypeId,
    pub block: BasicBlockId,
    pub value: SSAValueId,
    /// VHIR 侧的 Phi 节点
    pub phi_node: NodeId,
}

// ============================================================================
// SSA 信息（构建结果）
// ============================================================================

#[derive(Debug, Clone)]
pub struct SSAInfo {
    pub values: Vec<SSAValue>,
    pub phis: Vec<PhiInfo>,
    /// 立即支配者 (immediate dominator)
    /// idom[block.0] = 该块的直接支配者；入口块 idom[0] = None
    pub idom: Vec<Option<BasicBlockId>>,
}

// ============================================================================
// SSA 构建器
// ============================================================================

pub struct SSABuilder<'p, 'a, F>
where
    F: Fn(BasicBlockId) -> Option<Vec<NodeId>>,
{
    pool: &'p mut OptPool<'a>,

    /// 获取块的节点列表
    get_block_nodes: F,

    /// 块总数
    block_count: u32,

    /// 块的前驱列表
    preds_map: FxHashMap<BasicBlockId, Vec<BasicBlockId>>,

    // ---- SSA 内部状态 ----
    /// 每个变量的版本栈 (SymbolId -> Vec<SSAValueId>)
    version_stacks: FxHashMap<SymbolId, Vec<SSAValueId>>,

    /// 所有 SSA 值
    ssa_values: Vec<SSAValue>,

    /// 下一个 SSA 值 ID
    next_value_id: u32,

    /// Block 出口处的变量版本 (BasicBlockId -> SymbolId -> SSAValueId)
    block_out_versions:
        FxHashMap<BasicBlockId, FxHashMap<SymbolId, SSAValueId>>,
}

impl<'p, 'a, F> SSABuilder<'p, 'a, F>
where
    F: Fn(BasicBlockId) -> Option<Vec<NodeId>>,
{
    pub fn new(
        pool: &'p mut OptPool<'a>,
        get_block_nodes: F,
        block_count: u32,
        preds_map: FxHashMap<BasicBlockId, Vec<BasicBlockId>>,
    ) -> Self {
        SSABuilder {
            pool,
            get_block_nodes,
            block_count,
            preds_map,
            version_stacks: FxHashMap::default(),
            ssa_values: Vec::with_capacity(512),
            next_value_id: 0,
            block_out_versions: FxHashMap::default(),
        }
    }

    // ========================================================================
    // 公共入口
    // ========================================================================

    /// 构建 SSA 形式
    pub fn build_ssa(&mut self) -> SSAInfo {
        // 1. 计算支配树
        let doms = self.compute_dominators();

        // 2. 计算 Dominance Frontiers
        let frontiers = self.compute_dominance_frontiers(&doms);

        // 3. 插入 Phi 节点（迭代至不动点）
        let phis = self.insert_phi_nodes(&frontiers);

        // 4. 重命名变量
        let dom_children = self.build_dom_children(&doms);
        let entry = BasicBlockId(0);
        self.rename_block(entry, &dom_children);

        // 5. 解析 Phi 操作数
        self.resolve_phi_operands(&phis);

        SSAInfo { values: self.ssa_values.clone(), phis, idom: doms }
    }

    // ========================================================================
    // 步骤 1: 支配树
    // ========================================================================

    fn compute_dominators(&self) -> Vec<Option<BasicBlockId>> {
        let n = self.block_count as usize;
        let mut doms: Vec<Option<BasicBlockId>> = vec![None; n];
        let entry = BasicBlockId(0);
        doms[0] = Some(entry);

        let mut changed = true;
        while changed {
            changed = false;
            for i in 1..n {
                let bid = BasicBlockId(i as u32);
                let preds =
                    self.preds_map.get(&bid).cloned().unwrap_or_default();
                // 找到第一个已定义 dom 的前驱作为起点
                let mut new_dom: Option<BasicBlockId> = None;
                for pred in &preds {
                    if let Some(pred_dom) = doms[pred.0 as usize] {
                        new_dom = Some(pred_dom);
                        break;
                    }
                }
                // 与其余已定义 dom 的前驱做 intersect
                for pred in &preds {
                    if let Some(pred_dom) = doms[pred.0 as usize] {
                        if new_dom.is_none() {
                            new_dom = Some(pred_dom);
                        } else {
                            new_dom =
                                Self::intersect(new_dom, Some(pred_dom), &doms);
                        }
                    }
                }
                if new_dom.is_none() {
                    // 所有前驱都没定义，保持当前值
                    continue;
                }
                if doms[i] != new_dom {
                    doms[i] = new_dom;
                    changed = true;
                }
            }
        }

        doms
    }

    /// 两节点在支配树上的最近公共祖先
    fn intersect(
        a: Option<BasicBlockId>,
        b: Option<BasicBlockId>,
        doms: &[Option<BasicBlockId>],
    ) -> Option<BasicBlockId> {
        // 使用 doms 作为 immediate dominator，沿树向上走直到相遇
        let (mut f1, mut f2) = (a, b);
        // 为避免无限循环，加一个上限
        let max_steps = doms.len();
        let mut steps = 0;
        while f1 != f2 && steps < max_steps {
            match (f1, f2) {
                (Some(id1), Some(id2)) => {
                    let idx1 = id1.0 as usize;
                    let idx2 = id2.0 as usize;
                    if idx1 > idx2 {
                        f1 = doms[idx1];
                    } else {
                        f2 = doms[idx2];
                    }
                }
                _ => return None,
            }
            steps += 1;
        }
        f1
    }

    // ========================================================================
    // 步骤 2: Dominance Frontiers
    // ========================================================================

    fn compute_dominance_frontiers(
        &self,
        doms: &[Option<BasicBlockId>],
    ) -> FxHashMap<BasicBlockId, Vec<BasicBlockId>> {
        let mut df: FxHashMap<BasicBlockId, Vec<BasicBlockId>> =
            FxHashMap::default();

        // 标准 DF 算法：对于每条边 A -> B
        for bid in 0..self.block_count {
            let b = BasicBlockId(bid);
            let preds = self.preds_map.get(&b).cloned().unwrap_or_default();
            for &runner in &preds {
                let mut runner = runner;
                let mut df_steps = 0;
                let max_df_steps = (self.block_count as usize) * 2;
                // 沿支配树向上走，直到 runner 支配 b
                while (runner.0 as usize) < (self.block_count as usize)
                    && !self.dominates(doms, runner, b)
                    && df_steps < max_df_steps
                {
                    df.entry(runner).or_default().push(b);
                    // 移到 runner 的直接支配者
                    runner = match doms[runner.0 as usize] {
                        Some(idom) => idom,
                        None => break,
                    };
                    df_steps += 1;
                }
            }
        }

        // 去重
        for v in df.values_mut() {
            v.sort_by_key(|id| id.0);
            v.dedup();
        }

        df
    }

    fn dominates(
        &self,
        doms: &[Option<BasicBlockId>],
        a: BasicBlockId,
        b: BasicBlockId,
    ) -> bool {
        if a == b {
            return true;
        }
        let mut cur = b;
        let mut steps = 0;
        let max_steps = doms.len() + 1;
        while steps < max_steps {
            let next = doms[cur.0 as usize];
            match next {
                Some(idom) => {
                    if idom == a {
                        return true;
                    }
                    if idom == cur {
                        return false; // 入口块
                    }
                    cur = idom;
                }
                None => return false,
            }
            steps += 1;
        }
        false
    }

    fn build_dom_children(
        &self,
        doms: &[Option<BasicBlockId>],
    ) -> FxHashMap<BasicBlockId, Vec<BasicBlockId>> {
        let mut children: FxHashMap<BasicBlockId, Vec<BasicBlockId>> =
            FxHashMap::default();
        for i in 0..self.block_count {
            let bid = BasicBlockId(i);
            if let Some(idom) = doms[i as usize] {
                if idom != bid {
                    children.entry(idom).or_default().push(bid);
                }
            }
        }
        children
    }

    // ========================================================================
    // 步骤 3: 插入 Phi 节点（迭代至不动点）
    // ========================================================================

    fn insert_phi_nodes(
        &mut self,
        frontiers: &FxHashMap<BasicBlockId, Vec<BasicBlockId>>,
    ) -> Vec<PhiInfo> {
        let assigned_vars = self.collect_assigned_vars();
        let mut phis: Vec<PhiInfo> = Vec::new();

        // 记录哪些块已经有某个变量的 phi
        let mut has_phi: FxHashMap<(BasicBlockId, SymbolId), SSAValueId> =
            FxHashMap::default();

        // 迭代 DF+: 对每个被赋值的变量，把 phi 插入 DF+ 中的块
        for (var, ty) in &assigned_vars {
            let mut worklist: Vec<BasicBlockId> = Vec::new();
            let mut in_worklist: FxHashMap<BasicBlockId, bool> =
                FxHashMap::default();

            // 初始: 所有给 var 赋值的块
            for bid in 0..self.block_count {
                let b = BasicBlockId(bid);
                if self.is_var_assigned_in_block(*var, b) {
                    if !in_worklist.contains_key(&b) {
                        worklist.push(b);
                        in_worklist.insert(b, true);
                    }
                }
            }

            while let Some(block) = worklist.pop() {
                if let Some(df_blocks) = frontiers.get(&block) {
                    for &df_block in df_blocks {
                        if has_phi.contains_key(&(df_block, *var)) {
                            continue;
                        }
                        // 插入 Phi
                        let phi_value_id =
                            self.insert_phi_value(*var, *ty, df_block);
                        has_phi.insert((df_block, *var), phi_value_id);
                        phis.push(PhiInfo {
                            var: *var,
                            ty: *ty,
                            block: df_block,
                            value: phi_value_id,
                            phi_node: self.pool.alloc_node(
                                IRKind::HIRPhi { ty: *ty },
                                &[],
                                &[],
                            ),
                        });
                        // 把 df_block 也加入 worklist（DF+）
                        if !in_worklist.contains_key(&df_block) {
                            worklist.push(df_block);
                            in_worklist.insert(df_block, true);
                        }
                    }
                }
            }
        }

        phis
    }

    fn collect_assigned_vars(&self) -> Vec<(SymbolId, TypeId)> {
        let mut vars = Vec::new();
        for bid in 0..self.block_count {
            let b = BasicBlockId(bid);
            if let Some(nodes) = (self.get_block_nodes)(b) {
                for node_id in nodes {
                    if let IRKind::Assign { .. } = self.pool.kind(node_id) {
                        let data = self.pool.data_in(node_id);
                        if let Some(&lhs) = data.first() {
                            if let IRKind::Ref { symbol, ty } =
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
        }
        vars
    }

    fn is_var_assigned_in_block(
        &self,
        var: SymbolId,
        block_id: BasicBlockId,
    ) -> bool {
        if let Some(nodes) = (self.get_block_nodes)(block_id) {
            for node_id in nodes {
                if let IRKind::Assign { .. } = self.pool.kind(node_id) {
                    let data = self.pool.data_in(node_id);
                    if let Some(&lhs) = data.first() {
                        if let IRKind::Ref { symbol, .. } = self.pool.kind(lhs)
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
        _block_id: BasicBlockId,
    ) -> SSAValueId {
        let id = self.alloc_value_id();
        let mut value = SSAValue::new(var, ty, 0);
        value.is_phi = true;
        value.id = id;
        self.ssa_values.push(value);
        id
    }

    // ========================================================================
    // 步骤 4: 重命名变量
    // ========================================================================

    fn rename_block(
        &mut self,
        block_id: BasicBlockId,
        dom_children: &FxHashMap<BasicBlockId, Vec<BasicBlockId>>,
    ) {
        // 保存版本栈的快照（只保存当前被 push 的数量）
        let snapshot: FxHashMap<SymbolId, usize> =
            self.version_stacks.iter().map(|(k, v)| (*k, v.len())).collect();

        // 遍历块内节点
        if let Some(nodes) = (self.get_block_nodes)(block_id) {
            let nodes = nodes.clone();
            for node_id in nodes {
                self.rename_node(node_id);
            }
        }

        // 记录块出口版本
        let out_versions: FxHashMap<SymbolId, SSAValueId> =
            self.snapshot_current_versions();
        self.block_out_versions.insert(block_id, out_versions);

        // 递归处理支配树子节点
        if let Some(children) = dom_children.get(&block_id) {
            let children = children.clone();
            for child in children {
                self.rename_block(child, dom_children);
            }
        }

        // 恢复版本栈
        for (var, len) in snapshot {
            if let Some(stack) = self.version_stacks.get_mut(&var) {
                stack.truncate(len);
            }
        }
    }

    fn rename_node(&mut self, node_id: NodeId) {
        let kind = self.pool.kind(node_id).clone();
        let data = self.pool.data_in(node_id).to_vec();

        match &kind {
            IRKind::HIRPhi { .. } => {
                // Phi 节点在块开头，它的 lhs 是新版本
                // 不处理 — Phi 操作数在 resolve_phi_operands 中处理
            }
            IRKind::Assign { .. } => {
                // 先重命名 rhs
                if let Some(&rhs) = data.get(1) {
                    if let Some(replacement) = self.try_rename_ref(rhs) {
                        self.pool.set_data_in_at(node_id, 1, replacement);
                    }
                }
                // 再处理 lhs: 创建新版本
                if let Some(&lhs) = data.first() {
                    let lhs_kind = self.pool.kind(lhs).clone();
                    if let IRKind::Ref { symbol, ty } = lhs_kind {
                        let version = self
                            .version_stacks
                            .get(&symbol)
                            .map(|v| v.len() as u32)
                            .unwrap_or(0);
                        let new_id = self.alloc_value_id();
                        let mut value = SSAValue::new(symbol, ty, version);
                        value.id = new_id;
                        value.def_node = Some(node_id);
                        self.ssa_values.push(value);
                        self.version_stacks
                            .entry(symbol)
                            .or_default()
                            .push(new_id);
                    }
                }
            }
            IRKind::Ref { .. } => {
                // 块中的独立 Ref（通常在 If/Switch 条件等位置）会随
                // 父节点遍历被处理，这里跳过
            }
            _ => {
                // 递归处理子节点（data_in 中嵌套的子节点）
                for (i, &child) in data.iter().enumerate() {
                    if matches!(self.pool.kind(child), IRKind::Ref { .. }) {
                        if let Some(replacement) = self.try_rename_ref(child) {
                            self.pool.set_data_in_at(node_id, i, replacement);
                        }
                    }
                }
            }
        }
    }

    /// 如果 node 是 Ref，返回它的当前 SSA 值替换
    fn try_rename_ref(&self, node_id: NodeId) -> Option<NodeId> {
        if let IRKind::Ref { symbol, .. } = self.pool.kind(node_id) {
            if let Some(stack) = self.version_stacks.get(&symbol) {
                if let Some(&ssa_id) = stack.last() {
                    if let Some(value) = self.ssa_values.get(ssa_id.0 as usize)
                    {
                        if let Some(def) = value.def_node {
                            // def_node 是 Assign 时，应返回其 LHS（Ref 节点）
                            // 而非整个 Assign 节点
                            if matches!(
                                self.pool.kind(def),
                                IRKind::Assign { .. }
                            ) {
                                return self.pool.data_in(def).first().copied();
                            }
                            return Some(def);
                        }
                    }
                }
            }
            // 没有版本 = 未初始化值，保留原 Ref
            None
        } else {
            None
        }
    }

    fn snapshot_current_versions(&self) -> FxHashMap<SymbolId, SSAValueId> {
        let mut m = FxHashMap::default();
        for (sym, stack) in &self.version_stacks {
            if let Some(&top) = stack.last() {
                m.insert(*sym, top);
            }
        }
        m
    }

    // ========================================================================
    // 步骤 5: 解析 Phi 操作数
    // ========================================================================

    fn resolve_phi_operands(&mut self, phis: &[PhiInfo]) {
        for phi in phis {
            let mut operands = Vec::new();
            let preds =
                self.preds_map.get(&phi.block).cloned().unwrap_or_default();
            for &pred in &preds {
                let version =
                    self.find_var_version_at_block_exit(pred, phi.var);
                operands.push((pred, version));
            }
            if let Some(value) = self.ssa_values.get_mut(phi.value.0 as usize) {
                value.phi_operands = operands;
            }
        }
    }

    fn find_var_version_at_block_exit(
        &self,
        block_id: BasicBlockId,
        var: SymbolId,
    ) -> SSAValueId {
        self.block_out_versions
            .get(&block_id)
            .and_then(|m| m.get(&var))
            .copied()
            .unwrap_or(SSAValueId::INVALID)
    }

    // ========================================================================
    // 辅助
    // ========================================================================

    fn alloc_value_id(&mut self) -> SSAValueId {
        let id = SSAValueId(self.next_value_id);
        self.next_value_id += 1;
        id
    }
}
