// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! Icarus Verilog compatibility tests.
//!
//! Each case in `tests/icarus_compat/cases/` is a small SystemVerilog
//! module (written in the subset understood by both Icarus Verilog and
//! HDLSim). The `.out` file holds the expected stdout from HDLSim.
//!
//! Test functions are split into individual files under
//! `tests/icarus_compat/` and included here as sub-modules.

#[path = "icarus_compat/helpers.rs"]
mod helpers;

#[path = "icarus_compat/t_gates.rs"]
mod t_gates;

#[path = "icarus_compat/t_arithmetic.rs"]
mod t_arithmetic;

#[path = "icarus_compat/t_compare.rs"]
mod t_compare;

#[path = "icarus_compat/t_shifts.rs"]
mod t_shifts;

#[path = "icarus_compat/t_formats.rs"]
mod t_formats;

#[path = "icarus_compat/t_if_else.rs"]
mod t_if_else;

#[path = "icarus_compat/t_case.rs"]
mod t_case;

#[path = "icarus_compat/t_bitwise.rs"]
mod t_bitwise;

#[path = "icarus_compat/t_multi_signal.rs"]
mod t_multi_signal;
