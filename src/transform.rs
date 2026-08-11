//! 优化变换模块
//!
//! 分为三个层级：
//! - `linear`: 线性指令列表优化（三地址码 + SSA）
//! - `graph`: Sea-of-Nodes 图优化
//! - `netlist`: LIR 网表层级优化（恒等消除、死 cell、逻辑合并等）

pub mod graph;
pub mod linear;
pub mod netlist;

use crate::hir::pool::OptPool;
use crate::mir::inst::MIRModule;

/// 运行所有线性指令列表层级优化
pub fn run_mir_passes(module: &mut MIRModule) -> linear::LinearPassStats {
    linear::run_all(module)
}

/// 运行所有 Graph 层级优化（操作 Sea-of-Nodes）
pub fn run_graph_passes(pool: &mut OptPool) -> graph::GraphPassStats {
    graph::run_all(pool)
}

/// 运行所有 LIR 网表层级优化
pub fn run_lir_passes(
    module: &mut crate::lir::module::LIRModule,
) -> netlist::LIRPassStats {
    netlist::run_lir_passes(module)
}

pub use netlist::LIRPassStats;
