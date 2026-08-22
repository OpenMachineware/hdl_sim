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

#[path = "hir/assert_cover_test.rs"]
mod assert_cover_test;
#[path = "hir/expr_test.rs"]
mod expr_test;
#[path = "hir/func_test.rs"]
mod func_test;
#[path = "hir/module_test.rs"]
mod module_test;
#[path = "hir/process_test.rs"]
mod process_test;
#[path = "hir/stmt_test.rs"]
mod stmt_test;
