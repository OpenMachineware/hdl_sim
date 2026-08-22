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

#[path = "lex/common.rs"]
mod common;

#[path = "lex/basic_test.rs"]
mod basic_test;
#[path = "lex/include_edge_test.rs"]
mod include_edge_test;
#[path = "lex/include_test.rs"]
mod include_test;
#[path = "lex/macro_edge_test.rs"]
mod macro_edge_test;
#[path = "lex/macro_test.rs"]
mod macro_test;
#[path = "lex/utf8_test.rs"]
mod utf8_test;

#[path = "lex/conditional_test.rs"]
mod conditional_test;

#[path = "lex/directive_test.rs"]
mod directive_test;

#[path = "lex/macro_advanced_test.rs"]
mod macro_advanced_test;

#[path = "lex/error_test.rs"]
mod error_test;
