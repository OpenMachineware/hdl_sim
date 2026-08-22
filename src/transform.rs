// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu & HDLSim Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later
//
// This file is part of hdl_sim.
//
// hdl_sim is free software: you can redistribute it and/or modify
// it under the terms of the GNU Affero General Public License as
// published by the Free Software Foundation, either version 3 of
// the License, or (at your option) any later version.
//
// hdl_sim is also available under a commercial license.
// See COMMERCIAL-LICENSE.md for details.
// For commercial licensing inquiries, please contact the author.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
// GNU Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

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
