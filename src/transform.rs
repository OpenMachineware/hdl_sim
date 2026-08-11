// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! Optimization and transformation passes
//!
//! Organized into three tiers:
//! - `linear`: linear instruction-list optimizations (3-address code + SSA)
//! - `graph`: Sea-of-Nodes graph optimizations
//! - `netlist`: LIR netlist-level optimizations (identity elimination,
//!   dead cells, logic merging, etc.)

pub mod graph;
pub mod linear;
pub mod netlist;

use crate::hir::pool::OptPool;
use crate::mir::inst::MIRModule;

/// Run all linear instruction-list-level optimizations
pub fn run_mir_passes(module: &mut MIRModule) -> linear::LinearPassStats {
    linear::run_all(module)
}

/// Run all graph-level optimizations (Sea-of-Nodes operations)
pub fn run_graph_passes(pool: &mut OptPool) -> graph::GraphPassStats {
    graph::run_all(pool)
}

/// Run all LIR netlist-level optimizations
pub fn run_lir_passes(
    module: &mut crate::lir::module::LIRModule,
) -> netlist::LIRPassStats {
    netlist::run_lir_passes(module)
}

pub use netlist::LIRPassStats;
