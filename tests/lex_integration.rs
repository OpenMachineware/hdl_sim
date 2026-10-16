// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jia Liu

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
