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

#[path = "lir/const_fold_test.rs"]
mod const_fold_test;
#[path = "lir/cse_test.rs"]
mod cse_test;
#[path = "lir/dead_cell_test.rs"]
mod dead_cell_test;
#[path = "lir/identity_elim_test.rs"]
mod identity_elim_test;
#[path = "lir/logic_merge_test.rs"]
mod logic_merge_test;
#[path = "lir/pipeline_test.rs"]
mod pipeline_test;
