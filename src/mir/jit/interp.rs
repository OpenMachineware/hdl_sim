//! MIR 解释器核心

use crate::base::{FourStateValue, SymbolId};
use crate::mir::MIRModule;
use crate::mir::inst::*;
use rustc_hash::FxHashMap;
use std::collections::BTreeMap;

/// 事件类型
#[derive(Debug, Clone)]
pub enum SimEvent {
    /// 延迟到期
    Delay(u64),
    /// 信号变化触发
    SignalChange(SymbolId),
    /// 条件满足
    ConditionTrue,
    /// 时钟沿
    Posedge(SymbolId),
    Negedge(SymbolId),
}

/// 事件条目
#[derive(Debug, Clone)]
#[allow(dead_code)]
struct EventEntry {
    pub time: u64,
    pub event: SimEvent,
    pub process_name: SymbolId,
}

/// 解释器执行状态
#[derive(Debug, Clone)]
pub struct Interpreter {
    /// 信号表: 信号名 → (类型, 当前值)
    pub signals: FxHashMap<SymbolId, FourStateValue>,
    /// 事件队列（按时间排序）
    event_queue: BTreeMap<u64, Vec<EventEntry>>,
    /// 当前仿真时间
    pub current_time: u64,
    /// 最大仿真时间（防无限循环）
    max_time: u64,
    /// 日志开关
    pub trace: bool,
}

impl Interpreter {
    pub fn new() -> Self {
        Interpreter {
            signals: FxHashMap::default(),
            event_queue: BTreeMap::new(),
            current_time: 0,
            max_time: 1000000,
            trace: false,
        }
    }

    /// 设置最大仿真时间
    pub fn set_max_time(&mut self, t: u64) {
        self.max_time = t;
    }

    // ========================================================================
    // 信号访问
    // ========================================================================

    /// 读取信号当前值
    pub fn read_signal(&self, sym: SymbolId) -> FourStateValue {
        self.signals.get(&sym).copied().unwrap_or(FourStateValue::x())
    }

    /// 写入信号值，记录变化
    pub fn write_signal(&mut self, sym: SymbolId, value: FourStateValue) {
        let old = self.signals.get(&sym).copied();
        if old != Some(value) {
            if self.trace {
                eprintln!(
                    "[INTERP] t={} sig{} = {:?}",
                    self.current_time, sym.0, value
                );
            }
            self.signals.insert(sym, value);
            // 信号变化可触发敏感事件
        }
    }

    // ========================================================================
    // 事件调度
    // ========================================================================

    /// 调度一个未来事件
    pub fn schedule_event(
        &mut self,
        time: u64,
        event: SimEvent,
        process: SymbolId,
    ) {
        let abs_time = self.current_time + time;
        self.event_queue.entry(abs_time).or_default().push(EventEntry {
            time: abs_time,
            event,
            process_name: process,
        });
    }

    /// 检查是否有到期的条件事件
    pub fn check_event_triggered(&self, event: &SimEvent) -> bool {
        match event {
            SimEvent::Delay(_) => true, // delay 总是在到期时触发
            SimEvent::SignalChange(_) => true, // 简化：总是触发
            SimEvent::ConditionTrue => true,
            SimEvent::Posedge(sym) => {
                // 检查是否为正时钟沿
                let val = self
                    .signals
                    .get(sym)
                    .copied()
                    .unwrap_or(FourStateValue::zero());
                val.value == 1 && val.xz_mask == 0
            }
            SimEvent::Negedge(sym) => {
                let val = self
                    .signals
                    .get(sym)
                    .copied()
                    .unwrap_or(FourStateValue::zero());
                val.value == 0 && val.xz_mask == 0
            }
        }
    }

    /// 推进仿真时间到下一个事件
    pub fn advance_time(&mut self) -> Option<u64> {
        let next_time = self.event_queue.keys().next().copied();
        if let Some(t) = next_time {
            if t <= self.current_time {
                return Some(self.current_time);
            }
            self.current_time = t;
            if self.current_time > self.max_time {
                return None;
            }
            Some(t)
        } else {
            None
        }
    }

    // ========================================================================
    // 主执行入口
    // ========================================================================

    /// 执行指定函数
    pub fn execute(&mut self, func: &MIRFunction) {
        if func.blocks.is_empty() {
            return;
        }

        // 值寄存器
        let mut regs: Vec<FourStateValue> =
            vec![FourStateValue::zero(); func.value_count as usize];

        // 设置 Phi 初始值的来源块
        let mut phi_block: Option<BlockId> = None;

        // 从入口块开始
        let mut pc = func.entry;

        loop {
            if self.current_time > self.max_time {
                break;
            }

            let block = func.get_block(pc);
            if self.trace {
                eprintln!(
                    "[INTERP] t={} b{} ({}) entered",
                    self.current_time,
                    pc.0,
                    block.name.as_deref().unwrap_or("")
                );
            }

            let mut next_pc: Option<BlockId> = None;

            for inst in &block.insts {
                match inst {
                    MIRInst::Const { dest, value, .. } => {
                        regs[dest.0 as usize] = *value;
                    }
                    MIRInst::Copy { dest, src } => {
                        regs[dest.0 as usize] = regs[src.0 as usize];
                    }
                    MIRInst::BinaryOp { dest, op, lhs, rhs, .. } => {
                        let left = regs[lhs.0 as usize];
                        let right = regs[rhs.0 as usize];
                        regs[dest.0 as usize] =
                            eval_binary_fourstate(*op, left, right);
                    }
                    MIRInst::UnaryOp { dest, op, src, .. } => {
                        let operand = regs[src.0 as usize];
                        regs[dest.0 as usize] =
                            eval_unary_fourstate(*op, operand);
                    }
                    MIRInst::Conditional {
                        dest,
                        cond,
                        true_val,
                        false_val,
                        ..
                    } => {
                        let c = regs[cond.0 as usize];
                        regs[dest.0 as usize] = if c.to_bool() {
                            regs[true_val.0 as usize]
                        } else {
                            regs[false_val.0 as usize]
                        };
                    }
                    MIRInst::Slice { dest, src, hi, lo, .. } => {
                        let operand = regs[src.0 as usize];
                        let h = regs[hi.0 as usize].value;
                        let l = regs[lo.0 as usize].value;
                        regs[dest.0 as usize] = eval_slice(operand, h, l);
                    }
                    MIRInst::Concatenate { dest, operands, .. } => {
                        let vals: Vec<FourStateValue> = operands
                            .iter()
                            .map(|&v| regs[v.0 as usize])
                            .collect();
                        regs[dest.0 as usize] = eval_concatenate(&vals);
                    }
                    MIRInst::Replicate { dest, count, operand, .. } => {
                        let cnt = regs[count.0 as usize].value;
                        regs[dest.0 as usize] =
                            eval_replicate(cnt, regs[operand.0 as usize]);
                    }
                    MIRInst::Cast { dest, src, .. } => {
                        // 简单拷贝（类型信息已编码在 ty 中）
                        regs[dest.0 as usize] = regs[src.0 as usize];
                    }
                    MIRInst::Load { dest, symbol, .. } => {
                        let val = self.read_signal(*symbol);
                        regs[dest.0 as usize] = val;
                    }
                    MIRInst::Store { dest, symbol } => {
                        let val = regs[dest.0 as usize];
                        self.write_signal(*symbol, val);
                    }
                    MIRInst::Call { dest, name, args, .. } => {
                        // 函数调用：目前仅支持 $display 等系统函数外挂
                        if self.trace {
                            eprintln!(
                                "[INTERP] t={} call func_{} with {} args",
                                self.current_time,
                                name.0,
                                args.len()
                            );
                        }
                        regs[dest.0 as usize] = FourStateValue::zero();
                    }
                    MIRInst::SystemCall { dest, name, args, .. } => {
                        if self.trace {
                            eprintln!(
                                "[INTERP] t={} syscall sys_{} with {} args",
                                self.current_time,
                                name.0,
                                args.len()
                            );
                        }
                        regs[dest.0 as usize] = FourStateValue::zero();
                    }
                    MIRInst::Phi { dest, sources, .. } => {
                        // 根据前驱块选择值
                        let pred = phi_block;
                        let mut val = FourStateValue::x();
                        if let Some(pb) = pred {
                            for &(b, v) in sources {
                                if b == pb {
                                    val = regs[v.0 as usize];
                                    break;
                                }
                            }
                        }
                        regs[dest.0 as usize] = val;
                    }
                    // 控制流
                    MIRInst::Jump { target } => {
                        phi_block = Some(pc);
                        next_pc = Some(*target);
                    }
                    MIRInst::Branch { cond, true_block, false_block } => {
                        let c = regs[cond.0 as usize];
                        phi_block = Some(pc);
                        if c.to_bool() {
                            next_pc = Some(*true_block);
                        } else {
                            next_pc = Some(*false_block);
                        }
                    }
                    MIRInst::Switch { expr, cases, default } => {
                        let e = regs[expr.0 as usize];
                        phi_block = Some(pc);
                        let mut matched = false;
                        for &(case_val, target) in cases {
                            let cv = regs[case_val.0 as usize];
                            if e == cv {
                                next_pc = Some(target);
                                matched = true;
                                break;
                            }
                        }
                        if !matched {
                            if let Some(def) = default {
                                next_pc = Some(*def);
                            }
                        }
                    }
                    MIRInst::Return => {
                        return;
                    }
                    MIRInst::EventControl { event, target } => {
                        self.schedule_event(
                            1,
                            SimEvent::SignalChange(SymbolId(event.0)),
                            func.name,
                        );
                        // 阻塞：实际会等待事件
                        next_pc = Some(*target);
                    }
                    MIRInst::Delay { delay, target } => {
                        let delay_val = regs[delay.0 as usize].value;
                        self.schedule_event(
                            delay_val,
                            SimEvent::Delay(delay_val),
                            func.name,
                        );
                        next_pc = Some(*target);
                    }
                    MIRInst::Wait { cond, target } => {
                        let c = regs[cond.0 as usize];
                        if c.to_bool() {
                            next_pc = Some(*target);
                        } else {
                            self.schedule_event(
                                1,
                                SimEvent::ConditionTrue,
                                func.name,
                            );
                            // 阻塞
                            return;
                        }
                    }
                    MIRInst::Fork { branches, .. } => {
                        // 简化：Fork 只取第一个分支（完整需要并行线程）
                        if !branches.is_empty() {
                            phi_block = Some(pc);
                            next_pc = Some(branches[0]);
                        }
                    }
                    MIRInst::Join { next_block } => {
                        phi_block = Some(pc);
                        next_pc = Some(*next_block);
                    }
                    MIRInst::Block => {
                        // 阻塞等待
                        return;
                    }
                }
            }

            // 转移到下一个块
            match next_pc {
                Some(target) => pc = target,
                None => break, // 没有显式转移，函数结束
            }
        }
    }

    // ========================================================================
    // 完整仿真循环
    // ========================================================================

    /// 运行完整的仿真循环，执行模块中的所有函数
    pub fn simulate(&mut self, module: &MIRModule) {
        // 初始阶段：执行所有 initial block
        // 当前所有函数被视为 always_comb（简化）

        loop {
            // 执行所有函数一轮
            let mut any_signal_changed = false;

            for func in &module.functions {
                // 记录执行前的信号快照
                let before: FxHashMap<SymbolId, FourStateValue> =
                    self.signals.clone();

                self.execute(func);

                // 检查信号变化
                for (&sym, &val) in &self.signals {
                    if before.get(&sym).copied() != Some(val) {
                        any_signal_changed = true;
                        break;
                    }
                }
            }

            if !any_signal_changed {
                break; // 稳定状态
            }
        }
    }
}

impl Default for Interpreter {
    fn default() -> Self {
        Self::new()
    }
}
