// src/mir/builder.rs

//! HIR → MIR 降级
//!
//! 将 CFG + SSA 转换为 MIR 的扁平三地址码。
//! 每个 Process 对应一个 MIRFunction。

use crate::base::{FourStateValue, SymbolId, TypeId};
use crate::hir::{
    BinaryOpKind, ConstValue, IRKind, NodeId, OptPool, UnaryOpKind,
};
use crate::mir::cfg::Terminator;
use crate::mir::inst::*;
use crate::mir::scanner::CFGInfo;
use crate::mir::ssa::{PhiInfo, SSAInfo, SSAValue, SSAValueId};
use rustc_hash::FxHashMap;
use std::marker::PhantomData;

// ============================================================================
// 降级构建器
// ============================================================================

pub struct MIRBuilder<'a> {
    /// 当前正在构建的 MIR 函数
    current_func: MIRFunction,
    /// HIR node -> MIR ValueId 映射
    value_map: FxHashMap<NodeId, ValueId>,
    /// CFG block -> MIR block 映射
    block_map: FxHashMap<BlockId, BlockId>,
    /// 累积的 phi 信息
    pending_phis: Vec<(NodeId, BlockId)>,
    _phantom: PhantomData<&'a ()>,
}

impl<'a> MIRBuilder<'a> {
    pub fn new() -> Self {
        MIRBuilder {
            current_func: MIRFunction::new(SymbolId(0)),
            value_map: FxHashMap::default(),
            block_map: FxHashMap::default(),
            pending_phis: Vec::new(),
            _phantom: PhantomData,
        }
    }

    // ========================================================================
    // 公共接口
    // ========================================================================

    /// 将一个 Process 的 CFG 降级为 MIRFunction
    pub fn build_from_cfg(
        &mut self,
        pool: &OptPool<'a>,
        cfg_info: &CFGInfo,
        ssa_info: Option<&SSAInfo>,
        proc_name: SymbolId,
    ) -> MIRFunction {
        // 初始化当前函数
        self.current_func = MIRFunction::new(proc_name);
        self.value_map.clear();
        self.block_map.clear();
        self.pending_phis.clear();

        let entry = cfg_info.entry_block;

        // 第一遍：为所有 HIR 块预分配 MIR 块
        for bb in &cfg_info.blocks {
            let mir_id = self.current_func.alloc_block();
            self.block_map.insert(bb.id, mir_id);
        }

        // 确保入口块存在
        if !self.block_map.contains_key(&entry) {
            let mir_id = self.current_func.alloc_block();
            self.block_map.insert(entry, mir_id);
        }
        self.current_func.entry = self.block_map[&entry];

        // 第二遍：构建每个块的内容 + 终止符
        for bb in &cfg_info.blocks {
            let mir_id = self.block_map[&bb.id];
            let mut insts = self.build_block(pool, bb.id, &bb.nodes, ssa_info);
            // 从 CFG 读取终止符，生成对应的 MIR 控制流指令
            if let Some(ref term) = bb.terminator {
                self.emit_terminator(pool, term, &mut insts);
            }
            let block = self.current_func.get_block_mut(mir_id);
            block.insts = insts;
        }

        // 传播 preds/succs
        self.propagate_cf_edges();

        // 解析 Phi 节点
        if let Some(ssa) = ssa_info {
            self.resolve_all_phis(pool, ssa);
        }

        self.current_func.clone()
    }

    // ========================================================================
    // 块构建
    // ========================================================================

    fn build_block(
        &mut self,
        pool: &OptPool<'a>,
        hir_block: BlockId,
        nodes: &[NodeId],
        _ssa_info: Option<&SSAInfo>,
    ) -> Vec<MIRInst> {
        let mut insts: Vec<MIRInst> = Vec::new();

        // 第一步：收集 HIRPhi 节点（它们在块头出现）
        let mut phi_nodes: Vec<NodeId> = Vec::new();
        for &node in nodes {
            if pool.is_dead(node) {
                continue;
            }
            if matches!(pool.kind(node), IRKind::HIRPhi { .. }) {
                phi_nodes.push(node);
            }
        }

        // 为 phi 节点预分配值槽
        for &phi in &phi_nodes {
            let _ty = match pool.kind(phi) {
                IRKind::HIRPhi { ty } => *ty,
                _ => TypeId(0),
            };
            let vid = self.current_func.alloc_value();
            self.value_map.insert(phi, vid);
            // 记录到 pending_phis，后续 resolve_all_phis 阶段处理
            let mir_id = self.block_map[&hir_block];
            self.pending_phis.push((phi, mir_id));
        }

        // 第二步：构建普通节点
        for &node in nodes {
            if pool.is_dead(node) {
                continue;
            }
            if matches!(pool.kind(node), IRKind::HIRPhi { .. }) {
                continue; // phi 已在上面处理
            }
            self.build_node(pool, node, &mut insts);
        }

        // 第三步：构建终止符（从 block_nodes / terminator 推断）
        // 终止符由以下节点自动处理：If, Case, Loop, Fork, Join, Wait, Event, Delay
        // 如果最后一个节点没有生成终止符，检查是否需要默认终止符

        insts
    }

    // ========================================================================
    // 终止符转换
    // ========================================================================

    /// 将 HIR CFG 的 Terminator 转换为 MIR 控制流指令
    fn emit_terminator(
        &mut self,
        pool: &OptPool<'a>,
        term: &Terminator,
        insts: &mut Vec<MIRInst>,
    ) {
        match term {
            Terminator::Jump { target } => {
                if let Some(&mir_target) = self.block_map.get(target) {
                    insts.push(MIRInst::Jump { target: mir_target });
                }
            }
            Terminator::Branch { cond, true_block, false_block } => {
                let cond_val = self.get_or_create_value(pool, *cond, insts);
                let true_target = self
                    .block_map
                    .get(true_block)
                    .copied()
                    .unwrap_or(BlockId::INVALID);
                let false_target = self
                    .block_map
                    .get(false_block)
                    .copied()
                    .unwrap_or(BlockId::INVALID);
                insts.push(MIRInst::Branch {
                    cond: cond_val,
                    true_block: true_target,
                    false_block: false_target,
                });
            }
            Terminator::Switch { expr, cases, default } => {
                let expr_val = self.get_or_create_value(pool, *expr, insts);
                let mir_cases: Vec<_> = cases
                    .iter()
                    .map(|c| {
                        let pv =
                            self.get_or_create_value(pool, c.pattern, insts);
                        let tb = self
                            .block_map
                            .get(&c.target)
                            .copied()
                            .unwrap_or(BlockId::INVALID);
                        (pv, tb)
                    })
                    .collect();
                let mir_default =
                    default.and_then(|d| self.block_map.get(&d).copied());
                insts.push(MIRInst::Switch {
                    expr: expr_val,
                    cases: mir_cases,
                    default: mir_default,
                });
            }
            Terminator::EventControl { event, target } => {
                let event_val =
                    self.resolve_control_signal(pool, *event, insts);
                let mir_target = self
                    .block_map
                    .get(target)
                    .copied()
                    .unwrap_or(BlockId::INVALID);
                insts.push(MIRInst::EventControl {
                    event: event_val,
                    target: mir_target,
                });
            }
            Terminator::Delay { delay, target } => {
                let delay_val =
                    self.resolve_control_signal(pool, *delay, insts);
                let mir_target = self
                    .block_map
                    .get(target)
                    .copied()
                    .unwrap_or(BlockId::INVALID);
                insts.push(MIRInst::Delay {
                    delay: delay_val,
                    target: mir_target,
                });
            }
            Terminator::Wait { cond, target } => {
                let cond_val = self.resolve_control_signal(pool, *cond, insts);
                let mir_target = self
                    .block_map
                    .get(target)
                    .copied()
                    .unwrap_or(BlockId::INVALID);
                insts
                    .push(MIRInst::Wait { cond: cond_val, target: mir_target });
            }
            Terminator::Fork { branches, join_block } => {
                let mir_branches: Vec<_> = branches
                    .iter()
                    .filter_map(|b| self.block_map.get(b).copied())
                    .collect();
                let mir_join = self
                    .block_map
                    .get(join_block)
                    .copied()
                    .unwrap_or(BlockId::INVALID);
                insts.push(MIRInst::Fork {
                    branches: mir_branches,
                    join_block: mir_join,
                });
            }
            Terminator::Join { next_block } => {
                let mir_next = self
                    .block_map
                    .get(next_block)
                    .copied()
                    .unwrap_or(BlockId::INVALID);
                insts.push(MIRInst::Join { next_block: mir_next });
            }
            Terminator::Return => {
                insts.push(MIRInst::Return);
            }
            Terminator::Block => {
                insts.push(MIRInst::Block);
            }
        }
    }

    /// 解析控制信号节点（EventControl / Delay / Wait）的表达式值
    fn resolve_control_signal(
        &mut self,
        pool: &OptPool<'a>,
        node: NodeId,
        insts: &mut Vec<MIRInst>,
    ) -> ValueId {
        let kind = pool.kind(node);
        match kind {
            IRKind::EventControl { .. } | IRKind::SeqDelay | IRKind::Wait => {
                // 这些节点在 data_in 中持有实际的表达式操作数
                let data = pool.data_in(node).to_vec();
                if let Some(&op) = data.first() {
                    self.get_or_create_value(pool, op, insts)
                } else {
                    let d = self.current_func.alloc_value();
                    insts.push(MIRInst::Const {
                        dest: d,
                        value: FourStateValue::zero(),
                        ty: TypeId(0),
                    });
                    d
                }
            }
            _ => {
                // 直接作为普通值节点处理
                self.get_or_create_value(pool, node, insts)
            }
        }
    }

    // ========================================================================
    // 单节点构建
    // ========================================================================

    fn build_node(
        &mut self,
        pool: &OptPool<'a>,
        node: NodeId,
        insts: &mut Vec<MIRInst>,
    ) {
        let kind = pool.kind(node).clone();
        match kind {
            IRKind::Assign { .. } => self.build_assign(pool, node, insts),
            IRKind::BinaryOp { op, ty } => {
                self.build_binary(pool, node, op, ty, insts)
            }
            IRKind::UnaryOp { op, ty } => {
                self.build_unary(pool, node, op, ty, insts)
            }
            IRKind::Const { value, ty } => {
                self.build_const(node, value, ty, insts)
            }
            IRKind::Ref { .. } => self.build_ref(pool, node, insts),
            IRKind::Conditional { ty } => {
                self.build_conditional(pool, node, ty, insts);
            }
            IRKind::Concatenate { ty } => {
                self.build_concat(pool, node, ty, insts)
            }
            IRKind::Slice { ty } => self.build_slice(pool, node, ty, insts),
            IRKind::Replicate { ty } => {
                self.build_replicate(pool, node, ty, insts)
            }
            IRKind::Cast { ty } => self.build_cast(pool, node, ty, insts),
            IRKind::Call { target, ty } => {
                self.build_call(pool, node, target, ty, insts)
            }
            IRKind::SystemCall { name, ty } => {
                self.build_system_call(pool, node, name, ty, insts)
            }
            // 以下控制流节点由 CFG Terminator 统一处理，不在块节点列表中
            IRKind::If
            | IRKind::Case { .. }
            | IRKind::Fork
            | IRKind::Join { .. }
            | IRKind::Loop { .. }
            | IRKind::EventControl { .. }
            | IRKind::SeqDelay => {}
            IRKind::Block => {
                insts.push(MIRInst::Block);
            }
            // 跳过的节点类型
            IRKind::HIRPhi { .. }
            | IRKind::WaitFork
            | IRKind::WaitOrder
            | IRKind::MemberAccess { .. }
            | IRKind::Index { .. }
            | IRKind::Inside
            | IRKind::Dist
            | IRKind::DistItem
            | IRKind::ContinuousAssign
            | IRKind::Process { .. } => {
                // 这些节点由块结构或终止符隐式处理
            }
            _ => {
                // 未知节点类型，忽略
                eprintln!("[MIRBuilder] unknown node kind: {:?}", kind);
            }
        }
    }

    // ========================================================================
    // 表达式构建
    // ========================================================================

    fn build_assign(
        &mut self,
        pool: &OptPool<'a>,
        node: NodeId,
        insts: &mut Vec<MIRInst>,
    ) {
        let data = pool.data_in(node).to_vec();
        if data.len() < 2 {
            return;
        }
        let lhs = data[0];
        let rhs = data[1];

        let rhs_val = self.get_or_create_value(pool, rhs, insts);

        // 检查左侧是否为 Ref（信号赋值）
        if let IRKind::Ref { symbol, .. } = pool.kind(lhs) {
            let sym = *symbol;
            // 信号存储
            insts.push(MIRInst::Store { dest: rhs_val, symbol: sym });
            // 同时 Load 使后续引用可见
            let dest = self.current_func.alloc_value();
            insts.push(MIRInst::Load {
                dest,
                symbol: sym,
                ty: self.infer_ty(pool, lhs),
            });
            self.value_map.insert(lhs, dest);
        } else {
            // 非信号目标（SSA 临时）：直接 Copy
            let dest = self.current_func.alloc_value();
            insts.push(MIRInst::Copy { dest, src: rhs_val });
            self.value_map.insert(lhs, dest);
        }
    }

    fn build_binary(
        &mut self,
        pool: &OptPool<'a>,
        node: NodeId,
        op: BinaryOpKind,
        ty: TypeId,
        insts: &mut Vec<MIRInst>,
    ) {
        let data = pool.data_in(node).to_vec();
        if data.len() < 2 {
            return;
        }
        let lhs_val = self.get_or_create_value(pool, data[0], insts);
        let rhs_val = self.get_or_create_value(pool, data[1], insts);
        let dest = self.current_func.alloc_value();
        let mir_op = map_binary_op(op);
        insts.push(MIRInst::BinaryOp {
            dest,
            op: mir_op,
            lhs: lhs_val,
            rhs: rhs_val,
            ty,
        });
        self.value_map.insert(node, dest);
    }

    fn build_unary(
        &mut self,
        pool: &OptPool<'a>,
        node: NodeId,
        op: UnaryOpKind,
        ty: TypeId,
        insts: &mut Vec<MIRInst>,
    ) {
        let data = pool.data_in(node).to_vec();
        if data.is_empty() {
            return;
        }
        let src_val = self.get_or_create_value(pool, data[0], insts);
        let dest = self.current_func.alloc_value();
        if let Some(mir_op) = map_unary_op(op) {
            insts.push(MIRInst::UnaryOp { dest, op: mir_op, src: src_val, ty });
        } else {
            // 不支持的一元运算：用 Copy 代替
            insts.push(MIRInst::Copy { dest, src: src_val });
        }
        self.value_map.insert(node, dest);
    }

    fn build_const(
        &mut self,
        node: NodeId,
        value: ConstValue,
        ty: TypeId,
        insts: &mut Vec<MIRInst>,
    ) {
        let fsv = const_to_fourstate(value);
        let dest = self.current_func.alloc_value();
        insts.push(MIRInst::Const { dest, value: fsv, ty });
        self.value_map.insert(node, dest);
    }

    fn build_ref(
        &mut self,
        pool: &OptPool<'a>,
        node: NodeId,
        insts: &mut Vec<MIRInst>,
    ) {
        let sym = match pool.kind(node) {
            IRKind::Ref { symbol, .. } => *symbol,
            _ => return,
        };

        // 如果已经映射（例如 Assign 的 LHS 已经创建了 Load），直接返回
        if self.value_map.contains_key(&node) {
            return;
        }

        let ty = self.infer_ty(pool, node);
        let dest = self.current_func.alloc_value();
        insts.push(MIRInst::Load { dest, symbol: sym, ty });
        self.value_map.insert(node, dest);
    }

    fn build_conditional(
        &mut self,
        pool: &OptPool<'a>,
        node: NodeId,
        ty: TypeId,
        insts: &mut Vec<MIRInst>,
    ) {
        let data = pool.data_in(node).to_vec();
        // Conditional 的 data_in: [cond, true_val, false_val]
        let cond = self.get_or_create_value(
            pool,
            data.get(0).copied().unwrap_or(NodeId::INVALID),
            insts,
        );
        let true_val = self.get_or_create_value(
            pool,
            data.get(1).copied().unwrap_or(NodeId::INVALID),
            insts,
        );
        let false_val = self.get_or_create_value(
            pool,
            data.get(2).copied().unwrap_or(NodeId::INVALID),
            insts,
        );
        let dest = self.current_func.alloc_value();
        insts.push(MIRInst::Conditional {
            dest,
            cond,
            true_val,
            false_val,
            ty,
        });
        self.value_map.insert(node, dest);
    }

    fn build_concat(
        &mut self,
        pool: &OptPool<'a>,
        node: NodeId,
        ty: TypeId,
        insts: &mut Vec<MIRInst>,
    ) {
        let data = pool.data_in(node).to_vec();
        // 从 HIR 子节点类型中提取每个操作数的位宽
        let widths: Vec<u32> = data
            .iter()
            .map(|&child| match pool.kind(child) {
                IRKind::Ref { ty: cty, .. }
                | IRKind::BinaryOp { ty: cty, .. }
                | IRKind::UnaryOp { ty: cty, .. }
                | IRKind::Const { ty: cty, .. }
                | IRKind::Conditional { ty: cty, .. }
                | IRKind::Concatenate { ty: cty, .. }
                | IRKind::Slice { ty: cty, .. }
                | IRKind::Replicate { ty: cty, .. }
                | IRKind::Cast { ty: cty, .. }
                | IRKind::Call { ty: cty, .. }
                | IRKind::SystemCall { ty: cty, .. }
                | IRKind::HIRPhi { ty: cty, .. } => (cty.0 & 0xFF) as u32,
                _ => 64, // 未知节点默认 64 位
            })
            .collect();
        let operands: Vec<ValueId> = data
            .iter()
            .map(|&d| self.get_or_create_value(pool, d, insts))
            .collect();
        let dest = self.current_func.alloc_value();
        insts.push(MIRInst::Concatenate { dest, operands, widths, ty });
        self.value_map.insert(node, dest);
    }

    fn build_slice(
        &mut self,
        pool: &OptPool<'a>,
        node: NodeId,
        ty: TypeId,
        insts: &mut Vec<MIRInst>,
    ) {
        let data = pool.data_in(node).to_vec();
        if data.len() < 3 {
            return;
        }
        let src = self.get_or_create_value(pool, data[0], insts);
        let hi = self.get_or_create_value(pool, data[1], insts);
        let lo = self.get_or_create_value(pool, data[2], insts);
        let dest = self.current_func.alloc_value();
        insts.push(MIRInst::Slice { dest, src, hi, lo, ty });
        self.value_map.insert(node, dest);
    }

    fn build_replicate(
        &mut self,
        pool: &OptPool<'a>,
        node: NodeId,
        ty: TypeId,
        insts: &mut Vec<MIRInst>,
    ) {
        let data = pool.data_in(node).to_vec();
        if data.len() < 2 {
            return;
        }
        let count = self.get_or_create_value(pool, data[0], insts);
        let operand = self.get_or_create_value(pool, data[1], insts);
        let dest = self.current_func.alloc_value();
        insts.push(MIRInst::Replicate { dest, count, operand, ty });
        self.value_map.insert(node, dest);
    }

    fn build_cast(
        &mut self,
        pool: &OptPool<'a>,
        node: NodeId,
        ty: TypeId,
        insts: &mut Vec<MIRInst>,
    ) {
        let data = pool.data_in(node).to_vec();
        if data.is_empty() {
            return;
        }
        let src = self.get_or_create_value(pool, data[0], insts);
        let src_ty = self.infer_ty(pool, data[0]);
        let dest = self.current_func.alloc_value();
        insts.push(MIRInst::Cast { dest, src, from_ty: src_ty, to_ty: ty });
        self.value_map.insert(node, dest);
    }

    fn build_call(
        &mut self,
        pool: &OptPool<'a>,
        node: NodeId,
        target: SymbolId,
        ty: TypeId,
        insts: &mut Vec<MIRInst>,
    ) {
        let data = pool.data_in(node).to_vec();
        let args: Vec<ValueId> = data
            .iter()
            .map(|&d| self.get_or_create_value(pool, d, insts))
            .collect();
        let dest = self.current_func.alloc_value();
        insts.push(MIRInst::Call { dest, name: target, args, ty });
        self.value_map.insert(node, dest);
    }

    fn build_system_call(
        &mut self,
        pool: &OptPool<'a>,
        node: NodeId,
        name: SymbolId,
        ty: TypeId,
        insts: &mut Vec<MIRInst>,
    ) {
        let data = pool.data_in(node).to_vec();
        let args: Vec<ValueId> = data
            .iter()
            .map(|&d| self.get_or_create_value(pool, d, insts))
            .collect();
        let dest = self.current_func.alloc_value();
        insts.push(MIRInst::SystemCall { dest, name, args, ty });
        self.value_map.insert(node, dest);
    }

    // ========================================================================
    // 辅助方法
    // ========================================================================

    /// 获取或创建 HIR 节点对应的 MIR ValueId。
    /// 如果该节点还没有映射，会生成对应的 MIR 指令。
    fn get_or_create_value(
        &mut self,
        pool: &OptPool<'a>,
        node: NodeId,
        insts: &mut Vec<MIRInst>,
    ) -> ValueId {
        if node == NodeId::INVALID {
            // 返回一个零常量
            let dest = self.current_func.alloc_value();
            insts.push(MIRInst::Const {
                dest,
                value: FourStateValue::zero(),
                ty: TypeId(0),
            });
            return dest;
        }

        if let Some(&existing) = self.value_map.get(&node) {
            return existing;
        }

        // 需要生成指令
        let kind = pool.kind(node).clone();
        match kind {
            IRKind::Const { value, ty } => {
                let fsv = const_to_fourstate(value);
                let dest = self.current_func.alloc_value();
                insts.push(MIRInst::Const { dest, value: fsv, ty });
                self.value_map.insert(node, dest);
                dest
            }
            IRKind::Ref { symbol, ty } => {
                let dest = self.current_func.alloc_value();
                insts.push(MIRInst::Load { dest, symbol, ty });
                self.value_map.insert(node, dest);
                dest
            }
            IRKind::BinaryOp { op, ty } => {
                let data = pool.data_in(node).to_vec();
                let lhs = self.get_or_create_value(pool, data[0], insts);
                let rhs = self.get_or_create_value(pool, data[1], insts);
                let dest = self.current_func.alloc_value();
                insts.push(MIRInst::BinaryOp {
                    dest,
                    op: map_binary_op(op),
                    lhs,
                    rhs,
                    ty,
                });
                self.value_map.insert(node, dest);
                dest
            }
            _ => {
                // 递归构建复合节点（Conditional, UnaryOp, Concatenate 等）
                let mut tmp = Vec::new();
                self.build_node(pool, node, &mut tmp);
                // 将所有子指令推入 insts
                insts.append(&mut tmp);
                // 从 value_map 中获取 build_node 设置的 dest
                if let Some(&d) = self.value_map.get(&node) {
                    d
                } else {
                    // fallback：不应该走到这里
                    let dest = self.current_func.alloc_value();
                    insts.push(MIRInst::Const {
                        dest,
                        value: FourStateValue::x(),
                        ty: TypeId(0),
                    });
                    self.value_map.insert(node, dest);
                    dest
                }
            }
        }
    }

    /// 推断节点的类型
    fn infer_ty(&self, pool: &OptPool<'a>, node: NodeId) -> TypeId {
        match pool.kind(node) {
            IRKind::BinaryOp { ty, .. }
            | IRKind::UnaryOp { ty, .. }
            | IRKind::Const { ty, .. }
            | IRKind::Ref { ty, .. }
            | IRKind::Conditional { ty, .. }
            | IRKind::Concatenate { ty, .. }
            | IRKind::Slice { ty, .. }
            | IRKind::Replicate { ty, .. }
            | IRKind::Cast { ty, .. }
            | IRKind::Call { ty, .. }
            | IRKind::SystemCall { ty, .. }
            | IRKind::HIRPhi { ty, .. } => *ty,
            _ => TypeId(0),
        }
    }

    /// 传播控制流边（preds/succs）
    fn propagate_cf_edges(&mut self) {
        let mut succs_map: FxHashMap<BlockId, Vec<BlockId>> =
            FxHashMap::default();

        for block in &self.current_func.blocks {
            if let Some(term) = block.terminator() {
                let succs = term.successors();
                for &s in &succs {
                    succs_map.entry(block.id).or_default().push(s);
                }
            }
        }

        // 写回 succs
        for (block_id, succs) in &succs_map {
            let block = self.current_func.get_block_mut(*block_id);
            block.succs = succs.clone();
        }

        // 从 succs 推导 preds
        let mut preds_map: FxHashMap<BlockId, Vec<BlockId>> =
            FxHashMap::default();
        for (block_id, succs) in &succs_map {
            for &s in succs {
                preds_map.entry(s).or_default().push(*block_id);
            }
        }

        for (block_id, preds) in &preds_map {
            let block = self.current_func.get_block_mut(*block_id);
            block.preds = preds.clone();
        }
    }

    /// 解析所有 Phi 节点
    fn resolve_all_phis(&mut self, pool: &OptPool<'a>, ssa_info: &SSAInfo) {
        // 建立 SSAValueId -> SSAValue 索引
        let value_by_id: FxHashMap<SSAValueId, &SSAValue> =
            ssa_info.values.iter().map(|v| (v.id, v)).collect();

        // 建立 NodeId -> PhiInfo 索引
        let phi_by_node: FxHashMap<NodeId, &PhiInfo> =
            ssa_info.phis.iter().map(|p| (p.phi_node, p)).collect();

        for &(phi_node, mir_block) in &self.pending_phis {
            let phi_info = match phi_by_node.get(&phi_node) {
                Some(info) => info,
                None => continue,
            };

            let ssa_val = match value_by_id.get(&phi_info.value) {
                Some(val) => val,
                None => continue,
            };

            if !ssa_val.is_phi || ssa_val.phi_operands.is_empty() {
                continue;
            }

            // 转换操作数：BlockId, SSAValueId -> MIR ValueId
            let sources: Vec<(BlockId, ValueId)> = ssa_val
                .phi_operands
                .iter()
                .filter_map(|(pred_bb, ssa_val_id)| {
                    let pred_mir = self.block_map.get(pred_bb)?;
                    let value_sv = value_by_id.get(ssa_val_id)?;
                    let def_node = value_sv.def_node?;
                    let mir_value = self.value_map.get(&def_node)?;
                    Some((*pred_mir, *mir_value))
                })
                .collect();

            if sources.is_empty() {
                continue;
            }

            let ty = match pool.kind(phi_node) {
                IRKind::HIRPhi { ty } => *ty,
                _ => TypeId(0),
            };

            let dest =
                *self.value_map.get(&phi_node).unwrap_or(&ValueId::INVALID);
            if dest == ValueId::INVALID {
                continue;
            }

            // 在 MIR 块开头插入 Phi
            let block = self.current_func.get_block_mut(mir_block);
            block.insts.insert(0, MIRInst::Phi { dest, sources, ty });
        }
    }
}

// ============================================================================
// 类型映射
// ============================================================================

fn map_binary_op(op: BinaryOpKind) -> MIRBinaryOp {
    use BinaryOpKind::*;
    match op {
        Add => MIRBinaryOp::Add,
        Sub => MIRBinaryOp::Sub,
        Mul => MIRBinaryOp::Mul,
        Div => MIRBinaryOp::Div,
        Mod => MIRBinaryOp::Mod,
        BitAnd => MIRBinaryOp::BitAnd,
        BitOr => MIRBinaryOp::BitOr,
        BitXor => MIRBinaryOp::BitXor,
        LShift => MIRBinaryOp::LShift,
        RShift => MIRBinaryOp::RShift,
        ArithLShift => MIRBinaryOp::ArithLShift,
        ArithRShift => MIRBinaryOp::ArithRShift,
        Eq => MIRBinaryOp::Eq,
        Neq => MIRBinaryOp::Neq,
        Lt => MIRBinaryOp::Lt,
        Gt => MIRBinaryOp::Gt,
        Le => MIRBinaryOp::Le,
        Ge => MIRBinaryOp::Ge,
        LogicalAnd => MIRBinaryOp::LogicalAnd,
        LogicalOr => MIRBinaryOp::LogicalOr,
        CaseEq => MIRBinaryOp::CaseEq,
        CaseNeq => MIRBinaryOp::CaseNeq,
        WildcardEq => MIRBinaryOp::WildcardEq,
        WildcardNeq => MIRBinaryOp::WildcardNeq,
        Power => MIRBinaryOp::Power,
        _ => MIRBinaryOp::Add,
    }
}

fn map_unary_op(op: UnaryOpKind) -> Option<MIRUnaryOp> {
    match op {
        UnaryOpKind::LogicalNot => Some(MIRUnaryOp::Not),
        UnaryOpKind::BitNot => Some(MIRUnaryOp::BitNot),
        UnaryOpKind::Minus => Some(MIRUnaryOp::Neg),
        UnaryOpKind::BitAnd => Some(MIRUnaryOp::BitAnd),
        UnaryOpKind::BitOr => Some(MIRUnaryOp::BitOr),
        UnaryOpKind::BitXor => Some(MIRUnaryOp::BitXor),
        // 不支持的一元运算：返回 None
        _ => None,
    }
}

fn const_to_fourstate(value: ConstValue) -> FourStateValue {
    match value {
        ConstValue::Int(v) => FourStateValue::from_u64(v),
        ConstValue::Real(f) => {
            // 将 f64 转为 bit pattern
            FourStateValue::from_u64(f.to_bits())
        }
        ConstValue::Undefined | ConstValue::X => FourStateValue::x(),
        ConstValue::Z => FourStateValue::z(),
        _ => FourStateValue::x(),
    }
}
