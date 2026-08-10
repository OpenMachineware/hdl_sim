//! MIR 优化 Pass
//!
//! 在 MIR 指令序列上执行的优化，目标：
//! 1. 死值消除：移除未被使用的值
//! 2. 常量折叠：折叠编译期可计算的常量
//! 3. 指令合并：合并冗余指令
//! 4. 无死 Phi 消除：移除没有实际使用的 Phi 节点
//! 5. 分支简化：常量条件直接跳转
//! 6. Copy 传播：消除冗余 Copy

use crate::base::FourStateValue;
use crate::mir::MIRFunction;
use crate::mir::MIRModule;
use crate::mir::inst::*;
use rustc_hash::FxHashMap;
use rustc_hash::FxHashSet;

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
    pub copies_propagated: usize,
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

    /// 运行所有优化 Pass，返回优化结果
    pub fn optimize(&mut self, module: &mut MIRModule) -> MIROptResult {
        let mut total = MIROptResult::default();
        let max_iterations = 3;

        for _ in 0..max_iterations {
            let mut changed = false;

            // 优化顺序：
            // 1. 常量折叠（先折叠，后续 pass 可以基于结果优化）
            // 2. Copy 传播（替换无用 Copy）
            // 3. 分支简化（用已知常量简化 Branch→Jump）
            // 4. 死 Phi 消除（移除无用的 Phi 节点）
            // 5. 指令合并（合并相邻重复指令）
            // 6. 死值消除（最后清理所有无用定义）

            let r = self.constant_folding(module);
            if r.constants_folded > 0 {
                changed = true;
            }
            total.constants_folded += r.constants_folded;

            let r = self.copy_propagation(module);
            if r.copies_propagated > 0 {
                changed = true;
            }
            total.copies_propagated += r.copies_propagated;

            let r = self.simplify_branches(module);
            if r.simplified > 0 {
                changed = true;
            }
            total.simplified += r.simplified;

            let r = self.dead_phi_elimination(module);
            if r.phi_nodes_removed > 0 {
                changed = true;
            }
            total.phi_nodes_removed += r.phi_nodes_removed;

            let r = self.instruction_merging(module);
            if r.instructions_merged > 0 {
                changed = true;
            }
            total.instructions_merged += r.instructions_merged;

            let r = self.dead_value_elimination(module);
            if r.dead_values_removed > 0 {
                changed = true;
            }
            total.dead_values_removed += r.dead_values_removed;

            if !changed {
                break;
            }
        }

        total.changed = total.dead_values_removed > 0
            || total.constants_folded > 0
            || total.copies_propagated > 0
            || total.instructions_merged > 0
            || total.phi_nodes_removed > 0
            || total.simplified > 0;
        total
    }

    // ========================================================================
    // Pass 1: 死值消除
    // ========================================================================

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
                let srcs = inst.src_values();
                for s in srcs {
                    used.insert(s);
                }
                // 终止符始终保持
                if inst.is_control() {
                    if let Some(d) = inst.dest() {
                        used.insert(d);
                    }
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
            let mut retained = Vec::new();
            for inst in &block.insts {
                let keep = match inst {
                    MIRInst::Const { dest, .. }
                    | MIRInst::Copy { dest, .. }
                    | MIRInst::BinaryOp { dest, .. }
                    | MIRInst::UnaryOp { dest, .. }
                    | MIRInst::Conditional { dest, .. }
                    | MIRInst::Slice { dest, .. }
                    | MIRInst::Concatenate { dest, .. }
                    | MIRInst::Replicate { dest, .. }
                    | MIRInst::Cast { dest, .. }
                    | MIRInst::Load { dest, .. }
                    | MIRInst::Call { dest, .. }
                    | MIRInst::SystemCall { dest, .. }
                    | MIRInst::Phi { dest, .. } => used.contains(dest),
                    MIRInst::Store { .. } => true, // 副作用
                    _ => true,                     // 控制流指令保持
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
            let mut const_map: FxHashMap<ValueId, FourStateValue> =
                FxHashMap::default();

            // 收集常量
            for block in &func.blocks {
                for inst in &block.insts {
                    if let MIRInst::Const { dest, value, .. } = inst {
                        const_map.insert(*dest, *value);
                    }
                }
            }

            // 折叠
            for block in &mut func.blocks {
                let mut new_insts = Vec::new();
                for inst in &block.insts {
                    if let Some(folded) = self.try_fold(inst, &const_map) {
                        result.constants_folded += 1;
                        new_insts.push(folded);
                    } else {
                        new_insts.push(inst.clone());
                    }
                }
                block.insts = new_insts;
            }
        }
        result
    }

    fn try_fold(
        &self,
        inst: &MIRInst,
        const_map: &FxHashMap<ValueId, FourStateValue>,
    ) -> Option<MIRInst> {
        match inst {
            MIRInst::BinaryOp { dest, op, lhs, rhs, ty } => {
                if let (Some(lv), Some(rv)) =
                    (const_map.get(lhs), const_map.get(rhs))
                {
                    let result = eval_binary_fourstate(*op, *lv, *rv);
                    return Some(MIRInst::Const {
                        dest: *dest,
                        value: result,
                        ty: *ty,
                    });
                }
            }
            MIRInst::UnaryOp { dest, op, src, ty } => {
                if let Some(sv) = const_map.get(src) {
                    let result = eval_unary_fourstate(*op, *sv);
                    return Some(MIRInst::Const {
                        dest: *dest,
                        value: result,
                        ty: *ty,
                    });
                }
            }
            MIRInst::Conditional { dest, cond, true_val, false_val, ty } => {
                if let Some(cv) = const_map.get(cond) {
                    let selected =
                        if cv.value != 0 { *true_val } else { *false_val };
                    if let Some(val) = const_map.get(&selected) {
                        return Some(MIRInst::Const {
                            dest: *dest,
                            value: *val,
                            ty: *ty,
                        });
                    }
                    return Some(MIRInst::Copy { dest: *dest, src: selected });
                }
            }
            MIRInst::Slice { dest, src, hi, lo, ty } => {
                if let (Some(sv), Some(hv), Some(lv)) =
                    (const_map.get(src), const_map.get(hi), const_map.get(lo))
                {
                    let result = eval_slice(*sv, hv.value, lv.value);
                    return Some(MIRInst::Const {
                        dest: *dest,
                        value: result,
                        ty: *ty,
                    });
                }
            }
            _ => {}
        }
        None
    }

    // ========================================================================
    // Pass 3: Copy 传播
    // ========================================================================

    fn copy_propagation(&self, module: &mut MIRModule) -> MIROptResult {
        let mut result = MIROptResult::default();
        for func in &mut module.functions {
            for block in &mut func.blocks {
                // 建立 Copy dest -> src 的映射
                let mut copy_map: FxHashMap<ValueId, ValueId> =
                    FxHashMap::default();
                let mut to_remove = Vec::new();

                for (idx, inst) in block.insts.iter().enumerate() {
                    if let MIRInst::Copy { dest, src } = inst {
                        // 检查 dest 是否在后续指令中被使用
                        // 如果只使用一次且是 Copy，可以传播
                        copy_map.insert(*dest, *src);
                        to_remove.push(idx);
                    }
                }

                // 替换后续 Copy 中的使用
                let mut new_insts = Vec::new();
                for (idx, inst) in block.insts.iter().enumerate() {
                    if to_remove.contains(&idx) {
                        continue;
                    }
                    let mut inst = inst.clone();
                    self.replace_srcs(&mut inst, &copy_map);
                    new_insts.push(inst);
                }

                result.copies_propagated += to_remove.len();
                block.insts = new_insts;
            }
        }
        result
    }

    fn replace_srcs(
        &self,
        inst: &mut MIRInst,
        copy_map: &FxHashMap<ValueId, ValueId>,
    ) {
        match inst {
            MIRInst::Copy { src, .. } => {
                if let Some(&new_src) = copy_map.get(src) {
                    *src = new_src;
                }
            }
            MIRInst::BinaryOp { lhs, rhs, .. } => {
                if let Some(&n) = copy_map.get(lhs) {
                    *lhs = n;
                }
                if let Some(&n) = copy_map.get(rhs) {
                    *rhs = n;
                }
            }
            MIRInst::UnaryOp { src, .. } => {
                if let Some(&n) = copy_map.get(src) {
                    *src = n;
                }
            }
            MIRInst::Conditional { cond, true_val, false_val, .. } => {
                if let Some(&n) = copy_map.get(cond) {
                    *cond = n;
                }
                if let Some(&n) = copy_map.get(true_val) {
                    *true_val = n;
                }
                if let Some(&n) = copy_map.get(false_val) {
                    *false_val = n;
                }
            }
            MIRInst::Slice { src, hi, lo, .. } => {
                if let Some(&n) = copy_map.get(src) {
                    *src = n;
                }
                if let Some(&n) = copy_map.get(hi) {
                    *hi = n;
                }
                if let Some(&n) = copy_map.get(lo) {
                    *lo = n;
                }
            }
            MIRInst::Concatenate { operands, .. } => {
                for op in operands {
                    if let Some(&n) = copy_map.get(op) {
                        *op = n;
                    }
                }
            }
            MIRInst::Replicate { count, operand, .. } => {
                if let Some(&n) = copy_map.get(count) {
                    *count = n;
                }
                if let Some(&n) = copy_map.get(operand) {
                    *operand = n;
                }
            }
            MIRInst::Cast { src, .. } => {
                if let Some(&n) = copy_map.get(src) {
                    *src = n;
                }
            }
            MIRInst::Store { dest, .. } => {
                if let Some(&n) = copy_map.get(dest) {
                    *dest = n;
                }
            }
            _ => {}
        }
    }

    // ========================================================================
    // Pass 4: 指令合并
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
                    } else {
                        i += 1;
                    }
                }
            }
        }
        result
    }

    fn try_merge(&self, a: &MIRInst, b: &MIRInst) -> Option<MIRInst> {
        // 合并连续的 Load + Store（Load 后立刻 Store 到同一信号，可消掉 Load）
        match (a, b) {
            (
                MIRInst::Load { dest: load_dest, symbol: sym_a, .. },
                MIRInst::Store { dest: store_dest, symbol: sym_b },
            ) if sym_a == sym_b && load_dest == store_dest => {
                // Load 后立刻 Store 到同一信号 → 保持 Store
                Some(MIRInst::Store { dest: *store_dest, symbol: *sym_b })
            }
            _ => None,
        }
    }

    // ========================================================================
    // Pass 5: 死 Phi 消除
    // ========================================================================

    fn dead_phi_elimination(&self, module: &mut MIRModule) -> MIROptResult {
        let mut result = MIROptResult::default();
        for func in &mut module.functions {
            // 预先计算所有被使用的值（避免 retain 闭包中的借用冲突）
            let used_values = self.collect_used_values(func);

            for block in &mut func.blocks {
                let before = block.insts.len();
                block.insts.retain(|inst| {
                    if let MIRInst::Phi { dest, sources, .. } = inst {
                        if sources.len() <= 1 {
                            return false;
                        }
                        used_values.contains(dest)
                    } else {
                        true
                    }
                });
                result.phi_nodes_removed += before - block.insts.len();
            }
        }
        result
    }

    fn collect_used_values(&self, func: &MIRFunction) -> FxHashSet<ValueId> {
        let mut used = FxHashSet::default();
        for block in &func.blocks {
            for inst in &block.insts {
                for v in inst.src_values() {
                    used.insert(v);
                }
            }
        }
        used
    }

    // ========================================================================
    // Pass 6: 分支简化
    // ========================================================================

    fn simplify_branches(&self, module: &mut MIRModule) -> MIROptResult {
        let mut result = MIROptResult::default();
        for func in &mut module.functions {
            for block in &mut func.blocks {
                let mut i = 0;
                while i < block.insts.len() {
                    if let MIRInst::Branch { cond, true_block, false_block } =
                        block.insts[i]
                    {
                        let const_val = self.find_const_in_block(block, cond);
                        if let Some(cv) = const_val {
                            let target = if cv.value != 0 {
                                true_block
                            } else {
                                false_block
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

    fn find_const_in_block(
        &self,
        block: &MIRBlock,
        value: ValueId,
    ) -> Option<FourStateValue> {
        for inst in &block.insts {
            if let MIRInst::Const { dest, value: v, .. } = inst {
                if *dest == value {
                    return Some(*v);
                }
            }
            if let MIRInst::Copy { dest, src } = inst {
                if *dest == value {
                    return self.find_const_in_block(block, *src);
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
