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

#[path = "sema/assertions.rs"]
mod assertions;
#[path = "sema/assign_flow.rs"]
mod assign_flow;
#[path = "sema/event_control.rs"]
mod event_control;
#[path = "sema/functions.rs"]
mod functions;
#[path = "sema/functions_advanced.rs"]
mod functions_advanced;
#[path = "sema/generate.rs"]
mod generate;
#[path = "sema/generate_advanced.rs"]
mod generate_advanced;
#[path = "sema/hierarchy.rs"]
mod hierarchy;
#[path = "sema/hierarchy_advanced.rs"]
mod hierarchy_advanced;
#[path = "sema/import_package.rs"]
mod import_package;
#[path = "sema/interfaces.rs"]
mod interfaces;
#[path = "sema/module_basic.rs"]
mod module_basic;
#[path = "sema/net_types.rs"]
mod net_types;
#[path = "sema/operators.rs"]
mod operators;
#[path = "sema/params.rs"]
mod params;
#[path = "sema/procedural.rs"]
mod procedural;
#[path = "sema/process_control.rs"]
mod process_control;
#[path = "sema/scope.rs"]
mod scope;
#[path = "sema/type_errors.rs"]
mod type_errors;
#[path = "sema/types.rs"]
mod types;
