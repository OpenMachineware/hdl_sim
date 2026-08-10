//! 解释执行器
//!
//! 遍历 MIR 模块中的每个函数，以四态语义逐指令解释执行。
//!
//! # 使用方式
//!
//! **方式1: 收敛仿真 (simulate)** — 自动并行执行所有函数直到信号收敛
//!
//! ```ignore
//! let mut interp = Interpreter::new(&module);
//! let stats = interp.simulate(100);
//! ```
//!
//! **方式2: 单函数执行 (execute)** — 手动逐函数执行（向后兼容）
//!
//! ```ignore
//! let mut interp = Interpreter::new(&module);
//! for func in &module.functions {
//!     interp.execute(func);
//! }
//! ```

use std::collections::VecDeque;

use rayon::prelude::*;

use crate::base::FourStateValue;
use crate::base::SymbolId;
use crate::mir::{BlockId, MIRBlock, MIRFunction, MIRInst, MIRModule};

use super::SignalStore;

/// 线程局部写入缓冲
#[derive(Debug, Clone, Default)]
pub struct LocalInterp {
    pub writes: Vec<(usize, FourStateValue)>,
}

impl LocalInterp {
    #[inline]
    pub fn push_write(&mut self, signal_idx: usize, val: FourStateValue) {
        self.writes.push((signal_idx, val));
    }

    pub fn take_writes(&mut self) -> Vec<(usize, FourStateValue)> {
        std::mem::take(&mut self.writes)
    }
}

/// 仿真统计
#[derive(Debug, Clone, Default)]
pub struct SimulationStats {
    pub iterations: usize,
}

/// 解释执行器
///
/// 信号存储使用 SoA 布局（`SignalStore`），
/// 支持收敛仿真和逐函数执行两种模式。
pub struct Interpreter<'a> {
    pub module: Option<&'a MIRModule>,
    /// SoA 信号存储（公开，向后兼容）
    pub signals: SignalStore,
    /// 追踪/调试开关
    pub trace: bool,
    /// 寄存器缓冲（复用）
    regs: Vec<FourStateValue>,
    /// 线程局部写入缓冲（复用，非并行模式用）
    local: LocalInterp,
    /// 最大时间/迭代
    max_time: usize,
}

impl<'a> Interpreter<'a> {
    /// 【新API】创建解释器并分配所有信号
    ///
    /// 传入 MIR 模块，自动分配信号索引。
    pub fn new(module: &'a MIRModule) -> Self {
        let mut signals = SignalStore::new();

        // 从所有指令中扫描 Load/Store 来收集信号
        for func in &module.functions {
            for block in &func.blocks {
                for inst in &block.insts {
                    match inst {
                        MIRInst::Load { symbol, .. }
                        | MIRInst::Store { symbol, .. } => {
                            if signals.index_of(*symbol).is_none() {
                                signals.allocate(*symbol);
                            }
                        }
                        _ => {}
                    }
                }
            }
            // 也检查 func.signals
            for &sym in &func.signals {
                if signals.index_of(sym).is_none() {
                    signals.allocate(sym);
                }
            }
        }

        Interpreter {
            module: Some(module),
            signals,
            trace: false,
            regs: Vec::new(),
            local: LocalInterp::default(),
            max_time: usize::MAX,
        }
    }

    /// 【旧API兼容】创建空解释器，用于逐函数执行模式
    ///
    /// 信号槽位在首次 Store 时自动分配。
    pub fn new_empty() -> Interpreter<'static> {
        Interpreter {
            module: None,
            signals: SignalStore::new(),
            trace: false,
            regs: Vec::new(),
            local: LocalInterp::default(),
            max_time: usize::MAX,
        }
    }

    /// 设置信号初始值
    pub fn set_initial(&mut self, sym: SymbolId, val: FourStateValue) {
        // 确保信号有槽位
        if self.signals.index_of(sym).is_none() {
            self.signals.allocate(sym);
        }
        self.signals.set(sym, val);
    }

    /// 读取信号值
    pub fn get_signal(&self, sym: SymbolId) -> FourStateValue {
        self.signals.get(sym)
    }

    /// 获取 SoA 信号存储引用
    pub fn signal_store(&self) -> &SignalStore {
        &self.signals
    }

    /// 设置最大时间/迭代次数
    pub fn set_max_time(&mut self, time: usize) {
        self.max_time = time;
    }

    // ====================================================================
    // 新API：收敛仿真
    // ====================================================================

    /// 执行仿真直到收敛或达到最大迭代次数
    ///
    /// 每个迭代：
    /// 1. 快照当前信号状态
    /// 2. 并行执行所有函数，写入线程局部缓冲
    /// 3. 合并写入 → 冲突位设为 X
    /// 4. 检查收敛
    pub fn simulate(&mut self, max_iters: usize) -> SimulationStats {
        let module = match self.module {
            Some(m) => m,
            None => return SimulationStats::default(),
        };
        // 确保所有信号已分配
        for func in &module.functions {
            for block in &func.blocks {
                for inst in &block.insts {
                    if let MIRInst::Load { symbol, .. }
                    | MIRInst::Store { symbol, .. } = inst
                    {
                        if self.signals.index_of(*symbol).is_none() {
                            self.signals.allocate(*symbol);
                        }
                    }
                }
            }
        }

        let effective_max = max_iters.min(self.max_time);
        let mut iterations = 0usize;

        for _ in 0..effective_max {
            iterations += 1;
            let snapshot = self.signals.snapshot();

            // 并行执行所有函数
            let all_writes: Vec<Vec<(usize, FourStateValue)>> = module
                .functions
                .par_iter()
                .filter(|f| !f.blocks.is_empty())
                .map(|func| {
                    let mut regs =
                        vec![FourStateValue::x(); func.value_count as usize];
                    let mut local = LocalInterp::default();
                    Self::execute_function(
                        func,
                        &self.signals,
                        &mut regs,
                        &mut local,
                    );
                    local.take_writes()
                })
                .collect();

            // 合并写入
            for writes in all_writes {
                for (idx, val) in writes {
                    self.signals.set_idx(idx, val.value, val.xz_mask);
                }
            }

            // 冲突合并
            snapshot.merge_into(&mut self.signals);

            // 收敛检查
            if self.signals.values_slice() == snapshot.values.as_slice()
                && self.signals.xz_masks_slice() == snapshot.xz_masks.as_slice()
            {
                break;
            }
        }

        SimulationStats { iterations }
    }

    // ====================================================================
    // 旧API兼容：单函数执行
    // ====================================================================

    /// 执行单个 MIRFunction（向后兼容）
    ///
    /// 直接写入 signals，不做快照/冲突检测。
    pub fn execute(&mut self, func: &MIRFunction) {
        if func.blocks.is_empty() {
            return;
        }

        // 确保寄存器足够
        let vc = func.value_count as usize;
        if self.regs.len() < vc {
            self.regs.resize(vc, FourStateValue::x());
        } else {
            self.regs.fill(FourStateValue::x());
        }

        // 从指令中预先扫描所有信号并分配槽位
        for block in &func.blocks {
            for inst in &block.insts {
                match inst {
                    MIRInst::Load { symbol, .. }
                    | MIRInst::Store { symbol, .. } => {
                        if self.signals.index_of(*symbol).is_none() {
                            self.signals.allocate(*symbol);
                        }
                    }
                    _ => {}
                }
            }
        }

        // 也检查 func.signals（如果 builder 填充了的话）
        for &sym in &func.signals {
            if self.signals.index_of(sym).is_none() {
                self.signals.allocate(sym);
            }
        }

        self.local = LocalInterp::default();

        // 使用临时变量避免 borrow 冲突
        {
            let signals_ref = &self.signals;
            Self::execute_function(
                func,
                signals_ref,
                &mut self.regs,
                &mut self.local,
            );
        }

        // 应用写入
        let writes = self.local.take_writes();
        for (idx, val) in writes {
            self.signals.set_idx(idx, val.value, val.xz_mask);
        }
    }

    // ====================================================================
    // 内部静态方法
    // ====================================================================

    fn execute_function(
        func: &MIRFunction,
        signals: &SignalStore,
        regs: &mut Vec<FourStateValue>,
        local: &mut LocalInterp,
    ) {
        let mut queue = VecDeque::new();
        let mut visited = vec![false; func.blocks.len()];
        queue.push_back(func.entry);

        while let Some(block_id) = queue.pop_front() {
            let bidx = block_id.0 as usize;
            if bidx >= visited.len() || visited[bidx] {
                continue;
            }
            visited[bidx] = true;

            let block = &func.blocks[bidx];
            Self::execute_block(block, signals, regs, local, &mut queue);
        }
    }

    #[allow(clippy::too_many_lines)]
    fn execute_block(
        block: &MIRBlock,
        signals: &SignalStore,
        regs: &mut Vec<FourStateValue>,
        local: &mut LocalInterp,
        queue: &mut VecDeque<BlockId>,
    ) {
        for inst in &block.insts {
            match inst {
                MIRInst::Const { dest, value, .. } => {
                    regs[dest.0 as usize] = *value;
                }
                MIRInst::Copy { dest, src } => {
                    regs[dest.0 as usize] = regs[src.0 as usize];
                }
                MIRInst::BinaryOp { dest, op, lhs, rhs, .. } => {
                    let lv = regs[lhs.0 as usize];
                    let rv = regs[rhs.0 as usize];
                    regs[dest.0 as usize] =
                        crate::mir::inst::eval_binary_fourstate(*op, lv, rv);
                }
                MIRInst::UnaryOp { dest, op, src, .. } => {
                    let sv = regs[src.0 as usize];
                    regs[dest.0 as usize] =
                        crate::mir::inst::eval_unary_fourstate(*op, sv);
                }
                MIRInst::Conditional {
                    dest,
                    cond,
                    true_val,
                    false_val,
                    ..
                } => {
                    let cv = regs[cond.0 as usize];
                    let tv = regs[true_val.0 as usize];
                    let fv = regs[false_val.0 as usize];
                    regs[dest.0 as usize] = mux_fourstate(cv, tv, fv);
                }
                MIRInst::Slice { dest, src, hi, lo, .. } => {
                    let sv = regs[src.0 as usize];
                    let hv = regs[hi.0 as usize].value;
                    let lv = regs[lo.0 as usize].value;
                    regs[dest.0 as usize] =
                        crate::mir::inst::eval_slice(sv, hv, lv);
                }
                MIRInst::Concatenate { dest, operands, widths, .. } => {
                    let ops: Vec<_> =
                        operands.iter().map(|o| regs[o.0 as usize]).collect();
                    regs[dest.0 as usize] =
                        crate::mir::inst::eval_concatenate(&ops, widths);
                }
                MIRInst::Replicate { dest, count, operand, .. } => {
                    let cnt = regs[count.0 as usize].value;
                    let opv = regs[operand.0 as usize];
                    regs[dest.0 as usize] =
                        crate::mir::inst::eval_replicate(cnt, opv);
                }
                MIRInst::Cast { dest, src, from_ty, to_ty } => {
                    let sv = regs[src.0 as usize];
                    let fw = (from_ty.0 & 0xFF) as u32;
                    let tw = (to_ty.0 & 0xFF) as u32;
                    regs[dest.0 as usize] =
                        crate::mir::inst::eval_cast(sv, fw, tw, false);
                }
                MIRInst::Load { dest, symbol, .. } => {
                    regs[dest.0 as usize] = signals.get(*symbol);
                }
                MIRInst::Store { dest, symbol, .. } => {
                    let val = regs[dest.0 as usize];
                    if let Some(&idx) = signals.index_of(*symbol).as_ref() {
                        local.push_write(idx, val);
                    }
                }
                MIRInst::Call { dest, .. }
                | MIRInst::SystemCall { dest, .. } => {
                    regs[dest.0 as usize] = FourStateValue::x();
                }
                MIRInst::Phi { .. } => {}

                // ---- 控制流 ----
                MIRInst::Jump { target } => {
                    queue.push_back(*target);
                }
                MIRInst::Branch { cond, true_block, false_block } => {
                    let cv = regs[cond.0 as usize];
                    // is_false: known and value == 0
                    if cv.xz_mask == 0 && cv.value == 0 {
                        queue.push_back(*false_block);
                    } else {
                        queue.push_back(*true_block);
                        if cv.xz_mask != 0 {
                            queue.push_back(*false_block);
                        }
                    }
                }
                MIRInst::Switch { expr, cases, default } => {
                    let ev = regs[expr.0 as usize];
                    let mut matched = false;
                    for (val, block) in cases {
                        if regs[val.0 as usize] == ev {
                            queue.push_back(*block);
                            matched = true;
                            break;
                        }
                    }
                    if !matched {
                        if let Some(d) = default {
                            queue.push_back(*d);
                        }
                    }
                }
                MIRInst::Return => return,
                MIRInst::Fork { branches, .. } => {
                    for b in branches {
                        queue.push_back(*b);
                    }
                }
                MIRInst::Join { next_block } => {
                    queue.push_back(*next_block);
                }
                MIRInst::EventControl { target, .. }
                | MIRInst::Delay { target, .. }
                | MIRInst::Wait { target, .. } => {
                    queue.push_back(*target);
                }
                MIRInst::Block => {}
            }
        }
    }
}

/// MUX: result = cond ? a : b（四态传播）
#[inline]
fn mux_fourstate(
    cond: FourStateValue,
    a: FourStateValue,
    b: FourStateValue,
) -> FourStateValue {
    let c_known = !cond.xz_mask;
    let c_ones = cond.value & c_known;
    let c_zeros = c_known ^ c_ones;

    let rv = (c_ones & a.value) | (c_zeros & b.value);
    let rx = cond.xz_mask | (c_ones & a.xz_mask) | (c_zeros & b.xz_mask);

    FourStateValue { value: rv, xz_mask: rx }
}
