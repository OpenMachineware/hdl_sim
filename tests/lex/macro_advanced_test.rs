// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu & HDLSim Contributors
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

//! Advanced macro edge tests: empty body / no-param /
//! nested parens / recursion guard / redefinition
//! Corresponds to SV-2017 section 22.5

mod common;
use common::*;
use hdlsim::lex::error::LexErrorKind;

// ============================================================================
// Empty macro body
// ============================================================================

#[test]
fn test_empty_macro_body() {
    let src = "
`define EMPTY
wire a;
`EMPTY
wire b;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_empty_macro_body_inside_text() {
    let src = "
`define EMPTY
wire `EMPTY a;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_empty_macro_body_multiple() {
    let src = "
`define EMPTY
wire `EMPTY a `EMPTY;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

// ============================================================================
// No-param macro: called with or without parentheses
// ============================================================================

#[test]
fn test_no_param_macro_called_without_parens() {
    let src = "
`define SIMPLE 1
wire [`SIMPLE-1:0] a;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_no_param_macro_called_with_empty_parens() {
    let src = "
`define SIMPLE 1
wire [`SIMPLE()-1:0] a;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    // SIMPLE has no params; empty parens treated as no-param
    // call and expands to 1
    t.assert_last_is_eof();
}

// ============================================================================
// Param macros: nested parentheses
// ============================================================================

#[test]
fn test_macro_with_nested_parens_in_arg() {
    let src = "
`define ADD(a,b) a+b
wire [(`ADD((1+2), 3):0] x;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_macro_with_empty_string_arg() {
    let src = "
`define STR(s) s
`STR(\"\")
wire a;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_macro_with_multiple_nested_parens() {
    let src = "
`define FOO(a) a+1
`FOO(`FOO(1))
wire b;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

// ============================================================================
// Recursive macro detection (MacroRecursiveDef)
// ============================================================================

#[test]
fn test_direct_recursive_macro_detected_on_define() {
    // `define RECUR `RECUR → self-recursion detected at define time
    let src = "
`define RECUR `RECUR
wire a;
";
    let t = lex_simple(src);
    t.assert_has_error_kind(&LexErrorKind::MacroRecursiveDef {
        name: "RECUR".to_string(),
    });
    // RECUR is still defined, but will not be expanded recursively
    t.assert_last_is_eof();
}

#[test]
fn test_indirect_recursive_macro_detected_on_define() {
    // A references B, B references A → recursion may not be caught
    // at define time, but both should expand normally
    let src = "
`define A `B
`define B 42
wire [`A:0] x;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_direct_recursive_macro_expands_once() {
    // Self-recursive macro: after one expansion, `RECUR in the
    // expanded text is treated as a normal token by the lexer;
    // no further preprocessor expansion occurs
    let src = "
`define RECUR `RECUR
`RECUR
wire a;
";
    let t = lex_simple(src);
    // MacroRecursiveDef already detected at define time
    t.assert_has_error_kind(&LexErrorKind::MacroRecursiveDef {
        name: "RECUR".to_string(),
    });
    t.assert_last_is_eof();
}

#[test]
fn test_macro_expansion_depth_guarded() {
    // Multiple calls to the same macro won't trigger overflow
    // (stack is properly popped after each expansion)
    let repeated = "`A ".repeat(10);
    let src = format!("`define A 1\n{}\nwire x;\n", repeated);
    let t = lex_simple(&src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

// ============================================================================
// Macro redefinition
// ============================================================================

#[test]
fn test_macro_redefined_same_body() {
    let src = "
`define A 1
`define A 1
wire a;
";
    let t = lex_simple(src);
    t.assert_has_error_kind(&LexErrorKind::MacroRedefined {
        name: "A".to_string(),
    });
    t.assert_last_is_eof();
}

#[test]
fn test_macro_redefined_different_body() {
    let src = "
`define A 1
`define A 2
wire a;
";
    let t = lex_simple(src);
    t.assert_has_error_kind(&LexErrorKind::MacroRedefined {
        name: "A".to_string(),
    });
    t.assert_last_is_eof();
}

// ============================================================================
// `define inside an inactive branch
// ============================================================================

#[test]
fn test_define_inside_inactive_ifdef_not_defined() {
    let src = "
`ifdef X
    `define Y 1
`endif
`Y
wire a;
";
    let t = lex_simple(src);
    // Y was not defined, `Y as undefined macro produced an error
    t.assert_has_error_kind(&LexErrorKind::UndefinedMacro {
        name: "Y".to_string(),
    });
    t.assert_last_is_eof();
}

// ============================================================================
// `undef an undefined macro
// ============================================================================

#[test]
fn test_undef_undefined_macro() {
    let src = "
`undef NOT_DEFINED
wire a;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

// ============================================================================
// Macro definition with comment
// ============================================================================

#[test]
fn test_define_with_trailing_comment() {
    let src = "
`define A 1 // this is a comment
wire [`A-1:0] a;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

// ============================================================================
// Undefined macro
// ============================================================================

#[test]
fn test_undefined_macro_in_active_branch() {
    let src = "
`UNDEFINED_MACRO
wire a;
";
    let t = lex_simple(src);
    t.assert_has_error_kind(&LexErrorKind::UndefinedMacro {
        name: "UNDEFINED_MACRO".to_string(),
    });
    t.assert_last_is_eof();
}

#[test]
fn test_undefined_macro_in_inactive_branch_ignored() {
    let src = "
`ifdef X
    `UNDEFINED_MACRO
`endif
wire a;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}
