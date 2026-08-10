//! HIR → MIR 降级器
//!
//! 将 HIR（SSA + CFG）降级为线性 MIR 指令序列。
//!
//! 降级策略：
//! 1. 基本块直接映射：每个 HIR 基本块 → MIR 基本块
//! 2. Phi 节点 → MUX (Select 指令)
//! 3. 赋值 → Store/Load
//! 4. 控制流 → Branch/Jump
//! 5. 时间/事件 → Delay/EventWait
//! 6. 并行 → Fork/Join

use crate::base::{SymbolId, TypeId};
use crate::hir::CFGInfo;
use crate::hir::cfg::{BasicBlockId, Terminator};
use crate::mir::{BlockId, MIRBlock, MIRFunction, MIRInst, MIRModule, ValueId};
use crate::vhir::pool::PoolReader;
use crate::vhir::{BinaryOpKind, ConstValue, IRKind, NodeId, UnaryOpKind};
use rustc_hash::FxHashMap;

/// MIR 构建器
pub struct MIRBuilder<'a> {
    reader: &'a PoolReader,
    /// 每个 HIR 基本块 → MIR 基本块 ID
    block_map: FxHashMap<BasicBlockId, BlockId>,
    /// 每个 VHIR 节点 → MIR ValueId
    value_map: FxHashMap<NodeId, ValueId>,
    /// 当前正在构建的 MIR 函数
    current_func: MIRFunction,
    /// 下一个 ValueId
    next_value_id: u32,
    /// 类型池（用于获取类型信息）
    types: &'a crate::base::type_pool::TypePool,
}

impl<'a> MIRBuilder<'a> {
    pub fn new(
        reader: &'a PoolReader,
        types: &'a crate::base::type_pool::TypePool,
    ) -> Self {
        MIRBuilder {
            reader,
            block_map: FxHashMap::default(),
            value_map: FxHashMap::default(),
            current_func: MIRFunction::new(SymbolId::INVALID, TypeId::INVALID),
            next_value_id: 0,
            types,
        }
    }

    // ========================================================================
    // 主入口
    // ========================================================================

    /// 从 HIR CFG 构建 MIR 函数
    pub fn build_from_cfg(&mut self, cfg_info: &CFGInfo) -> MIRFunction {
        // 1. 创建 MIR 函数
        let name = SymbolId::INVALID; // TODO: 从 Process 获取名称
        let return_ty = TypeId::INVALID;
        let mut func = MIRFunction::new(name, return_ty);

        // 2. 映射基本块
        self.block_map.clear();
        for block in &cfg_info.blocks {
            let mir_block_id = BlockId(func.blocks.len() as u32);
            self.block_map.insert(block.id, mir_block_id);
            func.blocks.push(MIRBlock::new(mir_block_id));
        }

        // 3. 填充每个基本块
        for hir_block in &cfg_info.blocks {
            self.build_block(hir_block, cfg_info);
        }

        // 4. 解析 Phi 节点
        self.resolve_phis(&mut func, cfg_info);

        self.current_func = func;
        self.current_func.clone()
    }

    // ========================================================================
    // 基本块降级
    // ========================================================================

    fn build_block(
        &mut self,
        hir_block: &crate::hir::BasicBlock,
        cfg_info: &CFGInfo,
    ) {
        let mir_block_id = self.block_map[&hir_block.id];
        let mut insts = Vec::new();

        for &node_id in &hir_block.nodes {
            if self.reader.is_dead(node_id) {
                continue;
            }
            match self.reader.kind(node_id) {
                #[allow(unused_variables)]
                IRKind::Assign { kind } => {
                    self.build_assign(node_id, &mut insts);
                }
                IRKind::BinaryOp { op, ty, .. } => {
                    self.build_binary(node_id, *op, *ty, &mut insts);
                }
                IRKind::UnaryOp { op, ty, .. } => {
                    self.build_unary(node_id, *op, *ty, &mut insts);
                }
                IRKind::Const { value, ty } => {
                    self.build_const(node_id, value, *ty, &mut insts);
                }
                IRKind::Ref { symbol, ty } => {
                    self.build_ref(node_id, *symbol, *ty, &mut insts);
                }
                IRKind::Conditional { ty } => {
                    self.build_conditional(node_id, *ty, &mut insts);
                }
                IRKind::Call { target, ty } => {
                    self.build_call(node_id, *target, *ty, &mut insts);
                }
                IRKind::SystemCall { name, ty } => {
                    self.build_system_call(node_id, *name, *ty, &mut insts);
                }
                #[allow(unused_variables)]
                IRKind::HIRPhi { ty } => {
                    let dest = self.alloc_value();
                    self.value_map.insert(node_id, dest);
                }
                _ => {}
            }
        }

        if let Some(terminator) = &hir_block.terminator {
            self.build_terminator(terminator, &mut insts, cfg_info);
        }

        // 一次性写入 block
        let block = self.current_func.get_block_mut(mir_block_id);
        block.insts = insts;
    }

    // ========================================================================
    // 指令降级
    // ========================================================================

    fn build_assign(&mut self, node_id: NodeId, insts: &mut Vec<MIRInst>) {
        let data = self.reader.data_in(node_id).to_vec();
        if data.len() < 2 {
            return;
        }
        let lhs = data[0];
        let rhs = data[1];

        let rhs_value = self.get_or_create_value(rhs);
        if let IRKind::Ref { symbol, .. } = self.reader.kind(lhs) {
            insts.push(MIRInst::Store { symbol: *symbol, src: rhs_value });
            let dest = self.alloc_value();
            self.value_map.insert(node_id, dest);
            insts.push(MIRInst::Load { dest, symbol: *symbol });
        }
    }

    fn build_binary(
        &mut self,
        node_id: NodeId,
        op: BinaryOpKind,
        ty: TypeId,
        insts: &mut Vec<MIRInst>,
    ) {
        let data = self.reader.data_in(node_id).to_vec();
        if data.len() < 2 {
            return;
        }
        let lhs = self.get_or_create_value(data[0]);
        let rhs = self.get_or_create_value(data[1]);
        let dest = self.alloc_value();

        insts.push(MIRInst::Binary { dest, op, lhs, rhs, ty });

        self.value_map.insert(node_id, dest);
    }

    fn build_unary(
        &mut self,
        node_id: NodeId,
        op: UnaryOpKind,
        ty: TypeId,
        insts: &mut Vec<MIRInst>,
    ) {
        let data = self.reader.data_in(node_id).to_vec();
        if data.is_empty() {
            return;
        }
        let operand = self.get_or_create_value(data[0]);
        let dest = self.alloc_value();

        insts.push(MIRInst::Unary { dest, op, operand, ty });

        self.value_map.insert(node_id, dest);
    }

    fn build_const(
        &mut self,
        node_id: NodeId,
        value: &ConstValue,
        ty: TypeId,
        insts: &mut Vec<MIRInst>,
    ) {
        let dest = self.alloc_value();
        insts.push(MIRInst::Const { dest, value: value.clone(), ty });
        self.value_map.insert(node_id, dest);
    }

    fn build_ref(
        &mut self,
        node_id: NodeId,
        symbol: SymbolId,
        #[allow(unused_variables)] ty: TypeId,
        insts: &mut Vec<MIRInst>,
    ) {
        let dest = self.alloc_value();
        insts.push(MIRInst::Load { dest, symbol });
        self.value_map.insert(node_id, dest);
    }

    fn build_conditional(
        &mut self,
        node_id: NodeId,
        ty: TypeId,
        insts: &mut Vec<MIRInst>,
    ) {
        let data = self.reader.data_in(node_id).to_vec();
        if data.len() < 3 {
            return;
        }
        let cond = self.get_or_create_value(data[0]);
        let true_val = self.get_or_create_value(data[1]);
        let false_val = self.get_or_create_value(data[2]);
        let dest = self.alloc_value();

        insts.push(MIRInst::Select { dest, cond, true_val, false_val, ty });

        self.value_map.insert(node_id, dest);
    }

    fn build_call(
        &mut self,
        node_id: NodeId,
        target: SymbolId,
        ty: TypeId,
        insts: &mut Vec<MIRInst>,
    ) {
        let data = self.reader.data_in(node_id).to_vec();
        let mut args = Vec::new();
        for &arg_node in &data {
            args.push(self.get_or_create_value(arg_node));
        }
        let dest = if ty.is_valid() { Some(self.alloc_value()) } else { None };

        insts.push(MIRInst::Call { func: target, args, ret: dest });

        if let Some(d) = dest {
            self.value_map.insert(node_id, d);
        }
    }

    fn build_system_call(
        &mut self,
        node_id: NodeId,
        name: SymbolId,
        ty: TypeId,
        insts: &mut Vec<MIRInst>,
    ) {
        let data = self.reader.data_in(node_id).to_vec();
        let mut args = Vec::new();
        for &arg_node in &data {
            args.push(self.get_or_create_value(arg_node));
        }

        // 系统调用在 MIR 中作为特殊的 Call 指令
        // 实际上，系统调用（如 $display）在仿真中直接执行副作用
        // 这里简化：当作无返回值的 Call
        insts.push(MIRInst::Call { func: name, args, ret: None });

        // 系统调用通常不产生值，但某些系统函数（如 $time）有返回值
        if ty.is_valid() {
            let dest = self.alloc_value();
            // 对于有返回值的系统函数，需要生成一个 Load 或特殊指令
            // 这里简化：把 dest 插入 value_map 以便后续引用
            self.value_map.insert(node_id, dest);
        }
    }

    // ========================================================================
    // 终止符降级
    // ========================================================================

    fn build_terminator(
        &mut self,
        terminator: &Terminator,
        insts: &mut Vec<MIRInst>,
        #[allow(unused_variables)] cfg_info: &CFGInfo,
    ) {
        match terminator {
            Terminator::Jump { target } => {
                let mir_target = self.block_map[target];
                insts.push(MIRInst::Jump { target: mir_target });
            }
            Terminator::Branch { cond, true_block, false_block } => {
                let cond_value = self.get_or_create_value(*cond);
                let mir_true = self.block_map[true_block];
                let mir_false = self.block_map[false_block];
                insts.push(MIRInst::Branch {
                    cond: cond_value,
                    true_target: mir_true,
                    false_target: mir_false,
                });
            }
            Terminator::Switch { expr, cases, default } => {
                // Switch 降级为多个 Branch
                let expr_value = self.get_or_create_value(*expr);
                // 简化：将 cases 转换为条件链
                // 实际可以生成跳转表或二分查找
                for case in cases {
                    let case_value = self.get_or_create_value(case.pattern);
                    #[allow(unused_variables)]
                    let mir_target = self.block_map[&case.target];
                    // 比较 expr_value == case_value
                    let cmp_dest = self.alloc_value();
                    insts.push(MIRInst::Binary {
                        dest: cmp_dest,
                        op: BinaryOpKind::Eq,
                        lhs: expr_value,
                        rhs: case_value,
                        ty: self.types.bit(),
                    });
                    // 暂时使用 fallthrough，后面需要添加跳转
                    // 简化实现，保留给后续优化
                }
                if let Some(default) = default {
                    let mir_target = self.block_map[default];
                    insts.push(MIRInst::Jump { target: mir_target });
                }
            }
            Terminator::EventControl { event, target } => {
                let event_value = self.get_or_create_value(*event);
                let mir_target = self.block_map[target];
                insts.push(MIRInst::EventWait { event: event_value });
                insts.push(MIRInst::Jump { target: mir_target });
            }
            Terminator::Delay { delay, target } => {
                let delay_value = self.get_or_create_value(*delay);
                let mir_target = self.block_map[target];
                insts.push(MIRInst::Delay { amount: delay_value });
                insts.push(MIRInst::Jump { target: mir_target });
            }
            Terminator::Wait { cond, target } => {
                let cond_value = self.get_or_create_value(*cond);
                let mir_target = self.block_map[target];
                // wait(cond) 等价于 while(!cond) { wait }
                // 在 MIR 中表示为：循环等待
                insts.push(MIRInst::Branch {
                    cond: cond_value,
                    true_target: mir_target,
                    false_target: BlockId(0), // 需要创建等待块
                });
            }
            Terminator::Fork { branches, join_block } => {
                let mut mir_branches = Vec::new();
                for branch in branches {
                    mir_branches.push(self.block_map[branch]);
                }
                let mir_join = self.block_map[join_block];
                insts.push(MIRInst::Fork {
                    branches: mir_branches,
                    join: mir_join,
                });
            }
            Terminator::Join { next_block } => {
                let mir_next = self.block_map[next_block];
                insts.push(MIRInst::Join { next: mir_next });
            }
            Terminator::Return => {
                insts.push(MIRInst::Return { value: None });
            }
            Terminator::Block => {
                // 阻塞，无后继
                insts.push(MIRInst::Nop);
            }
        }
    }

    // ========================================================================
    // Phi 节点解析
    // ========================================================================

    #[allow(unused_variables)]
    fn resolve_phis(&mut self, func: &mut MIRFunction, cfg_info: &CFGInfo) {
        // 遍历所有基本块，收集 Phi 节点
        // 使用 SSAInfo 中的 Phi 信息
        // 这里简化：直接根据 value_map 中的 HIRPhi 节点生成 Phi 指令
        let mut phis: Vec<(NodeId, Vec<(BasicBlockId, ValueId)>, TypeId)> =
            Vec::new();

        #[allow(unused_variables)]
        for (node_id, value_id) in &self.value_map {
            if let IRKind::HIRPhi { ty } = self.reader.kind(*node_id) {
                // 查找 Phi 的操作数
                // 需要从 SSA 信息中获取 phi_operands
                // 这里简化：从 data_in 获取操作数
                #[allow(unused_variables)]
                let data = self.reader.data_in(*node_id).to_vec();
                #[allow(unused_mut)]
                let mut operands = Vec::new();
                // 假设 data_in 的顺序是 [block0_value, block0_id, block1_value, block1_id, ...]
                // 简化：直接使用 data_in 中的值
                // 实际需要从 SSA 信息中获取 phi_operands
                #[allow(unused_variables)]
                phis.push((*node_id, operands, *ty));
            }
        }

        // 在基本块开头插入 Phi 指令
        for (phi_node, operands, ty) in phis {
            #[allow(unused_variables)]
            let dest = self.value_map[&phi_node];
            // 找到 phi_node 所在的块
            #[allow(unused_variables)]
            for block in &mut func.blocks {
                // 检查该块是否包含 phi_node
                // 简化：将 Phi 指令插入第一个块
                // 实际应该插入到对应 Phi 节点的基本块开头
                // 这里简化，留给后续实现
            }
        }
    }

    // ========================================================================
    // 辅助方法
    // ========================================================================

    fn alloc_value(&mut self) -> ValueId {
        let id = ValueId(self.next_value_id);
        self.next_value_id += 1;
        id
    }

    fn get_or_create_value(&mut self, node_id: NodeId) -> ValueId {
        if let Some(&value_id) = self.value_map.get(&node_id) {
            return value_id;
        }

        match self.reader.kind(node_id) {
            #[allow(unused_variables)]
            IRKind::Const { value, ty } => {
                let dest = self.alloc_value();
                // 获取 entry block 的 insts
                // 由于我们不再直接操作 block，需要在外部处理
                // 这里返回 dest，由调用者决定何时插入
                self.value_map.insert(node_id, dest);
                dest
            }
            #[allow(unused_variables)]
            IRKind::Ref { symbol, .. } => {
                let dest = self.alloc_value();
                self.value_map.insert(node_id, dest);
                dest
            }
            _ => {
                let dest = self.alloc_value();
                self.value_map.insert(node_id, dest);
                dest
            }
        }
    }
}

// ============================================================================
// 顶层构建函数
// ============================================================================

/// 从 HIR 扫描结果构建 MIR 模块
pub fn build_mir_from_hir(
    reader: &PoolReader,
    cfg_infos: &[CFGInfo],
    types: &crate::base::type_pool::TypePool,
) -> MIRModule {
    let mut module = MIRModule::new(SymbolId::INVALID);

    for cfg_info in cfg_infos {
        let mut builder = MIRBuilder::new(reader, types);
        let func = builder.build_from_cfg(cfg_info);
        module.add_function(func);
    }

    module
}
