//! HIR - 高层中间表示
//!
//! 在 VHIR 基础上构建控制流图 (CFG) 和 SSA

pub mod cfg;
pub mod opt;
pub mod scanner;
pub mod ssa;
pub mod unssa;

pub use cfg::{BasicBlock, BasicBlockId, CFGBuilder, SwitchCase, Terminator};
pub use opt::{
    AlgebraicSimplifier, Combiner, ConditionalConstantPropagation,
    ConstantPropagation, CopyPropagation, DeadAssignmentElimination,
    DeadCodeElimination, GlobalValueNumbering, LoopInvariantCodeMotion,
    OptimizationStats, Pass, PassResult,
};
pub use scanner::{CFGInfo, HIRScanner};
pub use ssa::{PhiInfo, SSABuilder, SSAInfo, SSAValue, SSAValueId};
pub use unssa::{UnSSABuilder, UnSSAResult};
