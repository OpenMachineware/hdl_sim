// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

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
