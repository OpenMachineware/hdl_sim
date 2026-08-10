//! MIR 优化 Pass
//!
//! 在 MIR 指令序列上执行的优化，目标：
//! 1. 死值消除：移除未被使用的值
//! 2. 指令合并：合并连续的运算
//! 3. 常量折叠：折叠编译期可计算的常量
//! 4. 无死 Phi 消除：移除没有实际使用的 Phi 节点

use crate::base::{FourStateValue, SymbolId, TypeId};
use crate::mir::{MIRBlock, MIRFunction, MIRInst, MIRModule, ValueId};
use crate::vhir::{BinaryOpKind, ConstValue, UnaryOpKind};
use rustc_hash::{FxHashMap, FxHashSet};

// ============================================================================
// 优化结果
// ============================================================================

#[derive(Debug, Clone, Default)]
pub struct MIROptResult {
    pub dead_values_removed: usize,
    pub instructions_merged: usize,
    pub constants_folded: usize,
    pub phi_nodes_removed: usize,
    pub simplified: usize,
    pub changed: bool,
}

// ============================================================================
// MIR 优化器
// ============================================================================

pub struct MIROptimizer;

impl MIROptimizer {
    pub fn new() -> Self {
        MIROptimizer
    }

    /// 运行所有优化 Pass
    pub fn optimize(&mut self, module: &mut MIRModule) -> MIROptResult {
        let mut total = MIROptResult::default();
        let max_iterations = 3;

        for _ in 0..max_iterations {
            let mut changed = false;

            // Pass 1: 死值消除
            let r = self.dead_value_elimination(module);
            if r.dead_values_removed > 0 {
                changed = true;
            }
            total.dead_values_removed += r.dead_values_removed;

            // Pass 2: 常量折叠
            let r = self.constant_folding(module);
            if r.constants_folded > 0 {
                changed = true;
            }
            total.constants_folded += r.constants_folded;

            // Pass 3: 指令合并
            let r = self.instruction_merging(module);
            if r.instructions_merged > 0 {
                changed = true;
            }
            total.instructions_merged += r.instructions_merged;

            // Pass 4: 无死 Phi 消除
            let r = self.dead_phi_elimination(module);
            if r.phi_nodes_removed > 0 {
                changed = true;
            }
            total.phi_nodes_removed += r.phi_nodes_removed;

            // Pass 5: 分支简化
            let r = self.simplify_branches(module);
            if r.simplified > 0 {
                changed = true;
            }
            total.simplified += r.simplified;

            if !changed {
                break;
            }
        }

        total.changed = total.dead_values_removed > 0
            || total.constants_folded > 0
            || total.instructions_merged > 0
            || total.phi_nodes_removed > 0
            || total.simplified > 0;
        total
    }

    // ========================================================================
    // Pass 1: 死值消除
    // ========================================================================

    /// 标记所有被使用的值，移除未被使用的定义
    fn dead_value_elimination(&self, module: &mut MIRModule) -> MIROptResult {
        let mut result = MIROptResult::default();

        for func in &mut module.functions {
            let used = self.mark_used_values(func);
            let removed = self.remove_unused_defs(func, &used);
            result.dead_values_removed += removed;
        }

        result
    }

    fn mark_used_values(&self, func: &MIRFunction) -> FxHashSet<ValueId> {
        let mut used = FxHashSet::default();

        for block in &func.blocks {
            for inst in &block.insts {
                match inst {
                    MIRInst::Binary { lhs, rhs, .. } => {
                        used.insert(*lhs);
                        used.insert(*rhs);
                    }
                    MIRInst::Unary { operand, .. } => {
                        used.insert(*operand);
                    }
                    MIRInst::Select { cond, true_val, false_val, .. } => {
                        used.insert(*cond);
                        used.insert(*true_val);
                        used.insert(*false_val);
                    }
                    MIRInst::Branch { cond, .. } => {
                        used.insert(*cond);
                    }
                    MIRInst::Store { src, .. } => {
                        used.insert(*src);
                    }
                    MIRInst::Call { args, ret, .. } => {
                        for arg in args {
                            used.insert(*arg);
                        }
                        if let Some(ret_val) = ret {
                            used.insert(*ret_val);
                        }
                    }
                    MIRInst::Return { value } => {
                        if let Some(v) = value {
                            used.insert(*v);
                        }
                    }
                    MIRInst::Delay { amount } => {
                        used.insert(*amount);
                    }
                    MIRInst::EventWait { event } => {
                        used.insert(*event);
                    }
                    MIRInst::WaitOrder { events } => {
                        for e in events {
                            used.insert(*e);
                        }
                    }
                    MIRInst::Assert { cond, .. } => {
                        used.insert(*cond);
                    }
                    MIRInst::Phi { operands, .. } => {
                        for (_, val) in operands {
                            used.insert(*val);
                        }
                    }
                    #[allow(unused_variables)]
                    MIRInst::Const { dest, .. } => {
                        // Const 的定义可以被使用，但 dest 本身在被使用时才标记
                    }
                    #[allow(unused_variables)]
                    MIRInst::Load { dest, .. } => {
                        // Load 的定义可以被使用
                    }
                    MIRInst::Debug { values, .. } => {
                        for v in values {
                            used.insert(*v);
                        }
                    }
                    _ => {}
                }
            }
        }

        used
    }

    fn remove_unused_defs(
        &self,
        func: &mut MIRFunction,
        used: &FxHashSet<ValueId>,
    ) -> usize {
        let mut removed = 0;

        for block in &mut func.blocks {
            // 需要保留的指令
            let mut retained = Vec::new();

            for inst in &block.insts {
                let keep = match inst {
                    MIRInst::Const { dest, .. } => used.contains(dest),
                    MIRInst::Load { dest, .. } => used.contains(dest),
                    MIRInst::Binary { dest, .. } => used.contains(dest),
                    MIRInst::Unary { dest, .. } => used.contains(dest),
                    MIRInst::Select { dest, .. } => used.contains(dest),
                    MIRInst::Phi { dest, .. } => used.contains(dest),
                    MIRInst::Store { .. } => true, // Store 有副作用
                    MIRInst::Branch { .. } => true,
                    MIRInst::Jump { .. } => true,
                    MIRInst::Call { .. } => true,
                    MIRInst::Return { .. } => true,
                    MIRInst::Delay { .. } => true,
                    MIRInst::EventWait { .. } => true,
                    MIRInst::WaitFork => true,
                    MIRInst::WaitOrder { .. } => true,
                    MIRInst::Fork { .. } => true,
                    MIRInst::Join { .. } => true,
                    MIRInst::Assert { .. } => true,
                    MIRInst::Debug { .. } => true,
                    MIRInst::Label { .. } => true,
                    MIRInst::Nop => false,
                };

                if keep {
                    retained.push(inst.clone());
                } else {
                    removed += 1;
                }
            }

            block.insts = retained;
        }

        removed
    }

    // ========================================================================
    // Pass 2: 常量折叠
    // ========================================================================

    fn constant_folding(&self, module: &mut MIRModule) -> MIROptResult {
        let mut result = MIROptResult::default();

        for func in &mut module.functions {
            // 建立值 → 常量映射
            let mut const_map: FxHashMap<ValueId, ConstValue> =
                FxHashMap::default();
            let mut value_ty: FxHashMap<ValueId, TypeId> = FxHashMap::default();

            // 第一遍：收集常量
            for block in &func.blocks {
                for inst in &block.insts {
                    if let MIRInst::Const { dest, value, ty } = inst {
                        const_map.insert(*dest, value.clone());
                        value_ty.insert(*dest, *ty);
                    }
                }
            }

            // 第二遍：折叠运算
            for block in &mut func.blocks {
                let mut new_insts = Vec::new();
                for inst in &block.insts {
                    let folded = self.fold_instruction(inst, &const_map);
                    if let Some((new_inst, folded_const)) = folded {
                        if let Some((dest, value)) = folded_const {
                            const_map.insert(dest, value);
                            result.constants_folded += 1;
                        }
                        new_insts.push(new_inst);
                    } else {
                        new_insts.push(inst.clone());
                    }
                }
                block.insts = new_insts;
            }
        }

        result
    }

    fn fold_instruction(
        &self,
        inst: &MIRInst,
        const_map: &FxHashMap<ValueId, ConstValue>,
    ) -> Option<(MIRInst, Option<(ValueId, ConstValue)>)> {
        match inst {
            MIRInst::Binary { dest, op, lhs, rhs, ty } => {
                if let (Some(lv), Some(rv)) =
                    (const_map.get(lhs), const_map.get(rhs))
                {
                    if let Some(folded) = self.eval_binary_const(*op, lv, rv) {
                        let new_inst = MIRInst::Const {
                            dest: *dest,
                            // TODO 尝试去掉 .clone()
                            value: folded.clone(),
                            ty: *ty,
                        };
                        return Some((new_inst, Some((*dest, folded))));
                    }
                }
            }
            MIRInst::Unary { dest, op, operand, ty } => {
                if let Some(v) = const_map.get(operand) {
                    if let Some(folded) = self.eval_unary_const(*op, v) {
                        let new_inst = MIRInst::Const {
                            dest: *dest,
                            // TODO 尝试去掉 .clone()
                            value: folded.clone(),
                            ty: *ty,
                        };
                        return Some((new_inst, Some((*dest, folded))));
                    }
                }
            }
            MIRInst::Select { dest, cond, true_val, false_val, ty } => {
                if let Some(cv) = const_map.get(cond) {
                    let selected = match cv {
                        ConstValue::Int(0) => *false_val,
                        ConstValue::Int(_) => *true_val,
                        _ => *false_val,
                    };
                    // 如果选中的值也是常量，直接变成 Const
                    if let Some(val) = const_map.get(&selected) {
                        let new_inst = MIRInst::Const {
                            dest: *dest,
                            value: val.clone(),
                            ty: *ty,
                        };
                        return Some((new_inst, Some((*dest, val.clone()))));
                    }
                    // 否则变成 Copy (Load)
                    let new_inst = MIRInst::Load {
                        dest: *dest,
                        symbol: SymbolId::INVALID,
                    };
                    return Some((new_inst, None));
                }
            }
            _ => {}
        }
        None
    }

    fn eval_binary_const(
        &self,
        op: BinaryOpKind,
        lhs: &ConstValue,
        rhs: &ConstValue,
    ) -> Option<ConstValue> {
        use BinaryOpKind::*;
        match (lhs, rhs) {
            (ConstValue::Int(l), ConstValue::Int(r)) => {
                let result = match op {
                    Add => l.wrapping_add(*r),
                    Sub => l.wrapping_sub(*r),
                    Mul => l.wrapping_mul(*r),
                    Div if *r == 0 => *l,
                    Div => l / r,
                    Mod if *r == 0 => *l,
                    Mod => l % r,
                    BitAnd => l & r,
                    BitOr => l | r,
                    BitXor => l ^ r,
                    LShift => l.wrapping_shl(*r as u32),
                    RShift => l.wrapping_shr(*r as u32),
                    Eq => {
                        if l == r {
                            1
                        } else {
                            0
                        }
                    }
                    Neq => {
                        if l != r {
                            1
                        } else {
                            0
                        }
                    }
                    Lt => {
                        if l < r {
                            1
                        } else {
                            0
                        }
                    }
                    Gt => {
                        if l > r {
                            1
                        } else {
                            0
                        }
                    }
                    Le => {
                        if l <= r {
                            1
                        } else {
                            0
                        }
                    }
                    Ge => {
                        if l >= r {
                            1
                        } else {
                            0
                        }
                    }
                    LogicalAnd => {
                        if *l != 0 && *r != 0 {
                            1
                        } else {
                            0
                        }
                    }
                    LogicalOr => {
                        if *l != 0 || *r != 0 {
                            1
                        } else {
                            0
                        }
                    }
                    _ => return None,
                };
                Some(ConstValue::Int(result))
            }
            _ => None,
        }
    }

    fn eval_unary_const(
        &self,
        op: UnaryOpKind,
        v: &ConstValue,
    ) -> Option<ConstValue> {
        use UnaryOpKind::*;
        match v {
            ConstValue::Int(i) => {
                let result = match op {
                    LogicalNot => {
                        if *i == 0 {
                            1
                        } else {
                            0
                        }
                    }
                    BitNot => !i,
                    Plus => *i,
                    Minus => (-((*i as i64) as i128)) as u64,
                    _ => return None,
                };
                Some(ConstValue::Int(result))
            }
            _ => None,
        }
    }

    // ========================================================================
    // Pass 3: 指令合并
    // ========================================================================

    fn instruction_merging(&self, module: &mut MIRModule) -> MIROptResult {
        let mut result = MIROptResult::default();

        for func in &mut module.functions {
            for block in &mut func.blocks {
                let mut i = 0;
                while i + 1 < block.insts.len() {
                    if let Some(merged) =
                        self.try_merge(&block.insts[i], &block.insts[i + 1])
                    {
                        block.insts[i] = merged;
                        block.insts.remove(i + 1);
                        result.instructions_merged += 1;
                        // 不增加 i，继续尝试合并
                    } else {
                        i += 1;
                    }
                }
            }
        }

        result
    }

    fn try_merge(&self, a: &MIRInst, b: &MIRInst) -> Option<MIRInst> {
        // 合并 Const + Binary → 简化 Binary
        // 例如：Load(a) + Const(1) → Add(a, 1)
        match (a, b) {
            (
                MIRInst::Load { dest: a_dest, symbol },
                MIRInst::Binary { dest: b_dest, op, lhs, rhs, ty },
            ) if *a_dest == *lhs => {
                // 可以把 Load 合并到 Binary 中
                // 但需要保留 Load 的副作用？在 MIR 中 Load 只是取值，没有副作用
                // 所以可以合并
                Some(MIRInst::Binary {
                    dest: *b_dest,
                    op: *op,
                    lhs: *a_dest,
                    rhs: *rhs,
                    ty: *ty,
                })
            }
            (
                MIRInst::Const { dest: a_dest, value, ty },
                MIRInst::Binary { dest: b_dest, op, lhs, rhs, .. },
            ) if *a_dest == *lhs || *a_dest == *rhs => {
                // Const + Binary 已经在常量折叠中处理
                None
            }
            _ => None,
        }
    }

    // ========================================================================
    // Pass 4: 无死 Phi 消除
    // ========================================================================

    fn dead_phi_elimination(&self, module: &mut MIRModule) -> MIROptResult {
        let mut result = MIROptResult::default();

        for func in &mut module.functions {
            let mut to_remove = Vec::new();

            for (idx, block) in func.blocks.iter().enumerate() {
                for inst in &block.insts {
                    if let MIRInst::Phi { dest, operands, .. } = inst {
                        // 检查 dest 是否被使用
                        let used = self.is_value_used(func, *dest);
                        if !used {
                            to_remove.push((idx, inst.clone()));
                        } else if operands.len() <= 1 {
                            // 单操作数的 Phi 可以替换为 Load
                            // 注意：保留给后续优化
                            to_remove.push((idx, inst.clone()));
                        }
                    }
                }
            }

            // 移除死 Phi
            for (block_idx, _) in to_remove {
                // 从块中移除 Phi 节点
                if let Some(block) = func.blocks.get_mut(block_idx) {
                    let before = block.insts.len();
                    block
                        .insts
                        .retain(|inst| !matches!(inst, MIRInst::Phi { .. }));
                    result.phi_nodes_removed += before - block.insts.len();
                }
            }
        }

        result
    }

    fn is_value_used(&self, func: &MIRFunction, value: ValueId) -> bool {
        for block in &func.blocks {
            for inst in &block.insts {
                if self.inst_uses_value(inst, value) {
                    return true;
                }
            }
        }
        false
    }

    fn inst_uses_value(&self, inst: &MIRInst, value: ValueId) -> bool {
        match inst {
            MIRInst::Binary { lhs, rhs, .. } => *lhs == value || *rhs == value,
            MIRInst::Unary { operand, .. } => *operand == value,
            MIRInst::Select { cond, true_val, false_val, .. } => {
                *cond == value || *true_val == value || *false_val == value
            }
            MIRInst::Branch { cond, .. } => *cond == value,
            MIRInst::Store { src, .. } => *src == value,
            MIRInst::Call { args, .. } => args.contains(&value),
            MIRInst::Return { value: ret } => ret.map_or(false, |v| v == value),
            MIRInst::Delay { amount } => *amount == value,
            MIRInst::EventWait { event } => *event == value,
            MIRInst::Assert { cond, .. } => *cond == value,
            MIRInst::Phi { operands, .. } => {
                operands.iter().any(|(_, v)| *v == value)
            }
            _ => false,
        }
    }

    // ========================================================================
    // Pass 5: 分支简化
    // ========================================================================

    /// 简化分支：如果条件为常量，直接跳转
    fn simplify_branches(&self, module: &mut MIRModule) -> MIROptResult {
        let mut result = MIROptResult::default();
        // 使用索引遍历，避免同时借用 func 多次
        for func_idx in 0..module.functions.len() {
            let func = &mut module.functions[func_idx];
            for block in &mut func.blocks {
                let mut i = 0;
                while i < block.insts.len() {
                    if let MIRInst::Branch { cond, true_target, false_target } =
                        &block.insts[i]
                    {
                        // 在循环外查找常量值
                        let const_val =
                            self.find_const_value_in_block(block, *cond);
                        if let Some(cv) = const_val {
                            let target = if cv.to_bool() {
                                *true_target
                            } else {
                                *false_target
                            };
                            block.insts[i] = MIRInst::Jump { target };
                            result.simplified += 1;
                        }
                    }
                    i += 1;
                }
            }
        }
        result
    }

    /// 查找常量值
    fn find_const_value_in_block(
        &self,
        block: &MIRBlock,
        value: ValueId,
    ) -> Option<FourStateValue> {
        for inst in &block.insts {
            if let MIRInst::Const { dest, value: const_val, .. } = inst {
                if dest == &value {
                    return Some(FourStateValue::from_const(const_val));
                }
            }
        }
        None
    }
}

impl Default for MIROptimizer {
    fn default() -> Self {
        Self::new()
    }
}
