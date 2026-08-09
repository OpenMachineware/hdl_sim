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
    Combiner, CondConstProp, ConstProp, CopyProp, DCEPass, DeadAssignElim,
    GVNPass, LicsPass, Pass, PassContext, PassResult, SimplifyPass,
};
pub use scanner::{CFGInfo, HIRScanner};
pub use ssa::{PhiInfo, SSABuilder, SSAInfo, SSAValue, SSAValueId};
pub use unssa::{UnSSABuilder, UnSSAResult};
