// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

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
