//! JIT 解释器 - 执行 MIR 指令序列
//!
//! 设计：
//! 1. 每个 MIR 函数独立执行
//! 2. 4态值存储为 (value, xz_mask) 对
//! 3. 支持时间/事件调度
//! 4. 支持并行执行 (Fork/Join)

use crate::base::{FourStateValue, SymbolId, TypeId};
use crate::mir::{BlockId, MIRFunction, MIRInst, MIRModule, ValueId};
use crate::vhir::{BinaryOpKind, UnaryOpKind};
use rustc_hash::FxHashMap;
use std::collections::VecDeque;

// ============================================================================
// 执行状态
// ============================================================================

#[derive(Debug, Clone)]
pub struct ExecutionState {
    /// 当前函数
    pub func: MIRFunction,
    /// 程序计数器 (指令索引)
    pub pc: usize,
    /// 当前基本块
    pub block_id: BlockId,
    /// 下一个基本块
    pub next_block: Option<BlockId>,
    /// 值栈 (ValueId → FourStateValue)
    pub values: FxHashMap<ValueId, FourStateValue>,
    /// 活跃的 fork 分支
    pub active_forks: Vec<ForkState>,
    /// 当前时间
    pub time: u64,
    /// 事件队列
    pub event_queue: EventQueue,
    /// 是否正在等待事件
    pub waiting: bool,
}

#[derive(Debug, Clone)]
pub struct ForkState {
    pub func: MIRFunction,
    pub pc: usize,
    pub block_id: BlockId,
    pub values: FxHashMap<ValueId, FourStateValue>,
    pub join_block: BlockId,
}

// ============================================================================
// 事件队列
// ============================================================================

#[derive(Debug, Clone)]
pub struct EventQueue {
    pub events: VecDeque<Event>,
}

#[derive(Debug, Clone)]
pub struct Event {
    pub time: u64,
    pub signal: SymbolId,
    pub value: FourStateValue,
    pub kind: EventKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    Normal,
    Posedge,
    Negedge,
    Edge,
}

impl EventQueue {
    pub fn new() -> Self {
        EventQueue { events: VecDeque::new() }
    }

    pub fn push(&mut self, event: Event) {
        self.events.push_back(event);
    }

    pub fn pop_next(&mut self) -> Option<Event> {
        self.events.pop_front()
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }
}

impl Default for EventQueue {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// 解释器
// ============================================================================

pub struct Interpreter {
    /// MIR 模块
    module: MIRModule,
    /// 当前执行状态
    state: ExecutionState,
    /// 函数名索引
    func_index: FxHashMap<SymbolId, usize>,
}

impl Interpreter {
    pub fn new(module: MIRModule) -> Self {
        let mut func_index = FxHashMap::default();
        for (i, func) in module.functions.iter().enumerate() {
            func_index.insert(func.name, i);
        }
        Interpreter {
            module,
            state: ExecutionState {
                func: MIRFunction::new(SymbolId::INVALID, TypeId::INVALID),
                pc: 0,
                block_id: BlockId(0),
                next_block: None,
                values: FxHashMap::default(),
                active_forks: Vec::new(),
                time: 0,
                event_queue: EventQueue::new(),
                waiting: false,
            },
            func_index,
        }
    }

    // ========================================================================
    // 主入口
    // ========================================================================

    /// 执行指定函数
    pub fn run(&mut self, func_name: SymbolId) -> FourStateValue {
        let func_idx = self.func_index[&func_name];
        let func = self.module.functions[func_idx].clone();
        self.state.func = func;
        self.state.pc = 0;
        self.state.block_id = BlockId(0);
        self.state.values.clear();
        self.state.waiting = false;

        self.execute_current_func()
    }

    /// 执行当前函数
    // src/mir/jit/interp.rs

    // 在 execute_current_func 中，不要同时持有 block 的不可变借用和 self 的可变借用
    // 修复方案：在循环前复制指令数量

    fn execute_current_func(&mut self) -> FourStateValue {
        while !self.state.waiting {
            let block_id = self.state.block_id;
            let inst_count =
                self.state.func.blocks[block_id.0 as usize].insts.len();

            if inst_count == 0 {
                if let Some(next) = self.state.next_block {
                    self.state.block_id = next;
                    self.state.next_block = None;
                    continue;
                }
                break;
            }

            while self.state.pc < inst_count {
                let inst = self.state.func.blocks[block_id.0 as usize].insts
                    [self.state.pc]
                    .clone();
                self.execute_instruction(&inst);
                self.state.pc += 1;

                if self.state.waiting {
                    return FourStateValue::undefined();
                }
            }
        }

        FourStateValue::undefined()
    }

    // ========================================================================
    // 指令执行
    // ========================================================================

    fn execute_instruction(&mut self, inst: &MIRInst) {
        match inst {
            MIRInst::Const { dest, value, ty: _ } => {
                let v = FourStateValue::from_const(value);
                self.state.values.insert(*dest, v);
            }
            MIRInst::Load { dest, symbol } => {
                // 从全局信号表加载
                let v = self.load_signal(*symbol);
                self.state.values.insert(*dest, v);
            }
            MIRInst::Store { symbol, src } => {
                let v = self.state.values[src];
                self.store_signal(*symbol, v);
            }
            MIRInst::Binary { dest, op, lhs, rhs, ty: _ } => {
                let l = self.state.values[lhs];
                let r = self.state.values[rhs];
                let v = self.eval_binary(*op, &l, &r);
                self.state.values.insert(*dest, v);
            }
            MIRInst::Unary { dest, op, operand, ty: _ } => {
                let v = self.state.values[operand];
                let result = self.eval_unary(*op, &v);
                self.state.values.insert(*dest, result);
            }
            MIRInst::Select { dest, cond, true_val, false_val, ty: _ } => {
                let c = self.state.values[cond];
                let v = if c.to_bool() {
                    self.state.values[true_val]
                } else {
                    self.state.values[false_val]
                };
                self.state.values.insert(*dest, v);
            }
            MIRInst::Branch { cond, true_target, false_target } => {
                let c = self.state.values[cond];
                let target =
                    if c.to_bool() { *true_target } else { *false_target };
                self.state.block_id = target;
                self.state.pc = 0;
                self.state.next_block = None;
            }
            MIRInst::Jump { target } => {
                self.state.block_id = *target;
                self.state.pc = 0;
                self.state.next_block = None;
            }
            #[allow(unused_variables)]
            MIRInst::Call { func, args, ret } => {
                let mut arg_values = Vec::new();
                for arg in args {
                    arg_values.push(self.state.values[arg]);
                }
                // 执行函数调用（简化：直接执行）
                // TODO: 实现函数调用
                if let Some(ret_val) = ret {
                    self.state
                        .values
                        .insert(*ret_val, FourStateValue::undefined());
                }
            }
            MIRInst::Return { value } => {
                if let Some(v) = value {
                    // 设置返回值
                    #[allow(unused_variables)]
                    let ret_val = self.state.values[v];
                    // 返回到调用者
                    self.state.waiting = true;
                }
            }
            MIRInst::Delay { amount } => {
                let ticks = self.state.values[amount].to_u64();
                self.state.time += ticks;
                // 触发事件调度
                self.schedule_events();
            }
            MIRInst::EventWait { event } => {
                let ev = self.state.values[event];
                // 检查事件是否已触发
                if !self.check_event_triggered(&ev) {
                    self.state.waiting = true;
                }
            }
            MIRInst::WaitFork => {
                // 等待所有 fork 分支完成
                self.state.waiting = !self.state.active_forks.is_empty();
            }
            MIRInst::WaitOrder { events } => {
                // 按序等待事件
                // 简化：等待所有事件
                for event in events {
                    let ev = self.state.values[event];
                    if !self.check_event_triggered(&ev) {
                        self.state.waiting = true;
                        return;
                    }
                }
            }
            MIRInst::Fork { branches, join } => {
                // 创建分支
                #[allow(unused_variables)]
                let current_pc = self.state.pc + 1;
                #[allow(unused_variables)]
                let current_block = self.state.block_id;
                let current_values = self.state.values.clone();

                for branch in branches {
                    let mut fork_state = ForkState {
                        func: self.state.func.clone(),
                        pc: 0,
                        block_id: *branch,
                        values: current_values.clone(),
                        join_block: *join,
                    };
                    // 执行分支（串行或并行）
                    self.execute_fork(&mut fork_state);
                    self.state.active_forks.push(fork_state);
                }
                // 跳转到 join 块
                self.state.block_id = *join;
                self.state.pc = 0;
            }
            MIRInst::Join { next } => {
                // 合并 fork 分支
                // 简化：直接继续
                self.state.block_id = *next;
                self.state.pc = 0;
            }
            MIRInst::Phi { dest, operands, ty: _ } => {
                // 选择操作数
                let current_block = self.state.block_id;
                for (block, value) in operands {
                    if *block == current_block {
                        let v = self.state.values[value];
                        self.state.values.insert(*dest, v);
                        break;
                    }
                }
            }
            MIRInst::Assert { cond, label: _, then_block, else_block } => {
                let c = self.state.values[cond];
                if !c.to_bool() {
                    // 断言失败
                    if let Some(then_block) = then_block {
                        self.state.block_id = *then_block;
                        self.state.pc = 0;
                    }
                } else {
                    if let Some(else_block) = else_block {
                        self.state.block_id = *else_block;
                        self.state.pc = 0;
                    }
                }
            }
            MIRInst::Label { block: _ } => {}
            MIRInst::Nop => {}
            MIRInst::Debug { msg, values } => {
                println!("[DEBUG] {}", msg);
                for v in values {
                    if let Some(val) = self.state.values.get(v) {
                        println!("  value_{}: {}", v.0, val);
                    }
                }
            }
        }
    }

    // ========================================================================
    // 4态运算
    // ========================================================================

    fn eval_binary(
        &self,
        op: BinaryOpKind,
        lhs: &FourStateValue,
        rhs: &FourStateValue,
    ) -> FourStateValue {
        use BinaryOpKind::*;
        match op {
            Add => lhs.add(rhs, None),
            Sub => lhs.sub(rhs, None),
            Mul => lhs.mul(rhs, None),
            Div => lhs.div(rhs, None),
            Mod => lhs.modulo(rhs, None),
            BitAnd => lhs.bit_and(rhs),
            BitOr => lhs.bit_or(rhs),
            BitXor => lhs.bit_xor(rhs),
            LShift => lhs.lshift(rhs, None),
            RShift => lhs.rshift(rhs, None),
            Eq => FourStateValue::from_bool(lhs.eq(rhs)),
            Neq => FourStateValue::from_bool(lhs.neq(rhs)),
            Lt => FourStateValue::from_bool(lhs.lt(rhs)),
            Gt => FourStateValue::from_bool(lhs.gt(rhs)),
            Le => FourStateValue::from_bool(lhs.le(rhs)),
            Ge => FourStateValue::from_bool(lhs.ge(rhs)),
            LogicalAnd => FourStateValue::from_bool(lhs.logical_and(rhs)),
            LogicalOr => FourStateValue::from_bool(lhs.logical_or(rhs)),
            _ => FourStateValue::undefined(),
        }
    }

    fn eval_unary(
        &self,
        op: UnaryOpKind,
        v: &FourStateValue,
    ) -> FourStateValue {
        use UnaryOpKind::*;
        match op {
            LogicalNot => FourStateValue::from_bool(!v.to_bool()),
            BitNot => v.bit_not(),
            Plus => v.clone(),
            Minus => v.neg(),
            BitAnd => v.clone(), // 归约与
            BitOr => v.clone(),  // 归约或
            _ => FourStateValue::undefined(),
        }
    }

    // ========================================================================
    // 信号访问
    // ========================================================================

    fn load_signal(&self, _symbol: SymbolId) -> FourStateValue {
        // TODO: 从全局信号表加载
        FourStateValue::undefined()
    }

    fn store_signal(&mut self, _symbol: SymbolId, _value: FourStateValue) {
        // TODO: 存储到全局信号表
    }

    // ========================================================================
    // 事件调度
    // ========================================================================

    fn schedule_events(&mut self) {
        // TODO: 调度事件
    }

    fn check_event_triggered(&self, _event: &FourStateValue) -> bool {
        // TODO: 检查事件是否已触发
        false
    }

    // ========================================================================
    // Fork 执行
    // ========================================================================

    fn execute_fork(&mut self, fork: &mut ForkState) {
        // 简化：直接执行分支
        // 实际应该放到线程池中并行执行
        let mut interp = Interpreter {
            module: self.module.clone(),
            state: ExecutionState {
                func: fork.func.clone(),
                pc: fork.pc,
                block_id: fork.block_id,
                next_block: None,
                values: fork.values.clone(),
                active_forks: Vec::new(),
                time: self.state.time,
                event_queue: self.state.event_queue.clone(),
                waiting: false,
            },
            func_index: self.func_index.clone(),
        };
        interp.execute_current_func();
        // 合并结果
        fork.values = interp.state.values;
        fork.pc = interp.state.pc;
        fork.block_id = interp.state.block_id;
    }
}
