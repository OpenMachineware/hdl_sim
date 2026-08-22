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
