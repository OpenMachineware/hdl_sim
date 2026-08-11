// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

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
