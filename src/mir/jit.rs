//! MIR JIT 解释器
//!
//! 解释执行 MIR 函数，使用 4 态值系统。
//!
//! # 架构
//!
//! 解释器维护：
//! - 信号表：每个信号 (SymbolId, TypeId) → FourStateValue
//! - 值寄存器：每个 MIRFunction 的 ValueId → FourStateValue
//! - 事件队列：时间戳 + 触发信号/条件
//! - 当前时间：64 位整数
//!
//! # 执行模型
//!
//! 1. always_comb: 每次信号变化后重新执行
//! 2. always_ff: 时钟沿触发时执行
//! 3. always_latch: 锁存器行为
//! 4. initial: 只执行一次

pub mod interp;
pub use interp::Interpreter;
