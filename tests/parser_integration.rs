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

extern crate hdlsim;

#[path = "parser/common.rs"]
mod common;

#[path = "parser/basic_test.rs"]
mod basic_test;

#[path = "parser/test_always_variants.rs"]
mod always_variants_test;

#[path = "parser/test_clocking_extended.rs"]
mod clocking_extended_test;

#[path = "parser/test_generate_extended.rs"]
mod generate_extended_test;

#[path = "parser/test_interface_extended.rs"]
mod interface_extended_test;

#[path = "parser/test_nested_module.rs"]
mod nested_module_test;

#[path = "parser/test_typedef_extended.rs"]
mod typedef_extended_test;

#[path = "parser/test_virtual.rs"]
mod virtual_test;

#[path = "parser/test_assert.rs"]
mod assert_test;

#[path = "parser/test_dpi.rs"]
mod dpi_test;

#[path = "parser/test_bind.rs"]
mod bind_test;

#[path = "parser/test_delay.rs"]
mod delay_test;

#[path = "parser/test_constraint.rs"]
mod constraint_test;
