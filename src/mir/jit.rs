//! JIT 解释器 - 执行 MIR 指令序列

pub mod interp;

pub use interp::{
    Event, EventKind, EventQueue, ExecutionState, ForkState, Interpreter,
};
