// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 xxx & HDLSim Contributors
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

//! MIR integration tests — module dispatch entry point
//!
//! Tests HIR → MIR lowering, MIR optimizations, and MIR instruction
//! semantics. Each test module resides under `tests/mir/`.

// ================================================================
// Expression tests
// ================================================================
#[cfg(test)]
#[path = "mir/expr_test.rs"]
mod mir_expr_test;

// ================================================================
// Statement tests
// ================================================================
#[cfg(test)]
#[path = "mir/stmt_test.rs"]
mod mir_stmt_test;

// ================================================================
// Module/function tests
// ================================================================
#[cfg(test)]
#[path = "mir/module_test.rs"]
mod mir_module_test;

// ================================================================
// Optimization tests
// ================================================================
#[cfg(test)]
#[path = "mir/opt_test.rs"]
mod mir_opt_test;

// ================================================================
// Four-state value tests
// ================================================================
#[cfg(test)]
#[path = "mir/fourstate_test.rs"]
mod mir_fourstate_test;

// ================================================================
// Instruction structure tests
// ================================================================
#[cfg(test)]
#[path = "mir/inst_test.rs"]
mod mir_inst_test;

// ================================================================
// Helper module (internal use by mir test modules only)
// ================================================================
#[cfg(test)]
#[path = "mir/helper.rs"]
mod mir_helper;
