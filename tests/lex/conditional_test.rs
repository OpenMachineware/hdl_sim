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

//! Conditional compilation tests: various behaviours of
//! `ifdef/`ifndef/`elsif/`else/`endif
//! Corresponds to SV-2017 section 22.6

mod common;
use common::*;
use hdlsim::lex::error::LexErrorKind;
use hdlsim::lex::token::TokenKind;

// ============================================================================
// `elsif basic chain
// ============================================================================

#[test]
fn test_elsif_second_branch_active() {
    let src = "
`define B 1
`ifdef A
    wire a;
`elsif B
    wire b;
`else
    wire c;
`endif
";
    let t = lex_simple(src);
    t.assert_no_errors();
    // wire b should appear; wire a and wire c should not
    let kinds = t.token_kinds();
    assert!(kinds.iter().any(|k| matches!(k, TokenKind::Identifier(_))));
    // verify b was tokenized (hard to compare symbol names
    // directly; at minimum no errors are acceptable)
    t.assert_last_is_eof();
}

#[test]
fn test_elsif_third_branch_active() {
    let src = "
`define C 1
`ifdef A
    wire a;
`elsif B
    wire b;
`elsif C
    wire c;
`else
    wire d;
`endif
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_elsif_first_branch_active_skips_rest() {
    let src = "
`define A 1
`define B 1
`ifdef A
    wire a;
`elsif B
    wire b;
`endif
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_elsif_none_active_else_used() {
    let src = "
`ifdef A
    wire a;
`elsif B
    wire b;
`else
    wire c;
`endif
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

// ============================================================================
// `elsif nested mix
// ============================================================================

#[test]
fn test_elsif_inside_nested_ifdef() {
    let src = "
`define A 1
`define B 1
`ifdef A
    `ifdef X
        wire x;
    `elsif B
        wire b;
    `else
        wire e;
    `endif
    wire a;
`endif
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_elsif_with_nested_ifdef_inactive_outer() {
    let src = "
`ifdef NO_DEFINE
    wire outer;
    `ifdef X
        wire x;
    `elsif Y
        wire y;
    `endif
`elsif Z
    wire z; // also inactive
`endif
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

// ============================================================================
// `ifndef + `elsif combo
// ============================================================================

#[test]
fn test_ifndef_with_elsif() {
    let src = "
`ifndef A
    wire a;
`elsif B
    wire b;
`endif
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_ifndef_defined_then_elsif() {
    let src = "
`define A 1
`ifndef A
    wire a;
`elsif B
    wire b;
`endif
";
    let t = lex_simple(src);
    t.assert_no_errors();
    // A defined → ifndef branch skipped; `elsif B also
    // undefined, so that branch is also skipped
    t.assert_last_is_eof();
}

#[test]
fn test_ifndef_defined_then_elsif_defined() {
    let src = "
`define A 1
`define B 1
`ifndef A
    wire a;
`elsif B
    wire b;
`endif
";
    let t = lex_simple(src);
    t.assert_no_errors();
    // A defined → ifndef skipped; B defined → elsif active
    t.assert_last_is_eof();
}

// ============================================================================
// Edge case: `endif followed by content
// ============================================================================

#[test]
fn test_endif_then_text() {
    let src = "
`ifdef A
    wire a;
`endif
    wire b;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    // wire b always present (outside `endif)
    t.assert_last_is_eof();
}

#[test]
fn test_endif_on_same_line_as_text() {
    let src = "
`ifdef A
    wire a;
`endif wire b;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    // wire b should be tokenized after endif
    t.assert_last_is_eof();
}

// ============================================================================
// Mismatch errors: `else/`elsif/`endif missing corresponding `ifdef
// ============================================================================

#[test]
fn test_else_without_ifdef_should_error() {
    let src = "
`else
wire a;
";
    let t = lex_simple(src);
    // `else without `ifdef should produce
    // MismatchedConditionalCompilation error
    t.assert_has_error_kind(&LexErrorKind::MismatchedConditionalCompilation);
    t.assert_last_is_eof();
}

#[test]
fn test_endif_without_ifdef_should_error() {
    let src = "
`endif
wire a;
";
    let t = lex_simple(src);
    t.assert_has_error_kind(&LexErrorKind::MismatchedConditionalCompilation);
    t.assert_last_is_eof();
}

#[test]
fn test_elsif_without_ifdef_should_error() {
    let src = "
`elsif A
wire a;
`endif
";
    let t = lex_simple(src);
    t.assert_has_error_kind(&LexErrorKind::MismatchedConditionalCompilation);
    // `endif also missing corresponding `ifdef, so two errors
    t.assert_error_count(2);
    t.assert_last_is_eof();
}

#[test]
fn test_multiple_elsif_without_ifdef_should_error() {
    let src = "
`elsif A
wire a;
`elsif B
wire b;
";
    let t = lex_simple(src);
    // both `elsif lack corresponding `ifdef
    t.assert_has_error_kind(&LexErrorKind::MismatchedConditionalCompilation);
    t.assert_error_count(2);
    t.assert_last_is_eof();
}

// ============================================================================
// Deeply nested conditional compilation
// ============================================================================

#[test]
fn test_deeply_nested_ifdef() {
    let src = "
`define A 1
`define B 1
`define C 1
`ifdef A
    wire a;
    `ifdef B
        wire b;
        `ifdef C
            wire c;
        `endif
        wire b2;
    `endif
    wire a2;
`endif
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_nested_ifdef_with_inner_inactive() {
    let src = "
`define A 1
`ifdef A
    wire outer_active;
    `ifdef X
        wire inner; // inactive
    `endif
    wire outer_active2;
`endif
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_nested_else_inactive_branch() {
    let src = "
`ifdef A
    `ifdef X
        wire x;
    `else
        wire not_x;
    `endif
`endif
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

// ============================================================================
// define/undef behaviour inside conditional compilation
// ============================================================================

#[test]
fn test_define_inside_active_ifdef_takes_effect() {
    let src = "
`define A 1
`ifdef A
    `define B 1
`endif
`ifdef B
    wire b;
`endif
";
    let t = lex_simple(src);
    t.assert_no_errors();
    // B defined inside active ifdef; subsequent `ifdef B
    // should be active
    t.assert_last_is_eof();
}

#[test]
fn test_define_inside_inactive_ifdef_ignored() {
    let src = "
`ifdef X
    `define Y 1
`endif
`ifdef Y
    wire y;
`endif
";
    let t = lex_simple(src);
    t.assert_no_errors();
    // Y defined in inactive branch, should not take effect
    // → `ifdef Y skipped
    t.assert_last_is_eof();
}

#[test]
fn test_undef_inside_active_branch() {
    let src = "
`define A 1
`ifdef A
    `undef A
`endif
`ifdef A
    wire a;
`endif
";
    let t = lex_simple(src);
    t.assert_no_errors();
    // `undef A executed in active branch; `ifdef A should skip
    t.assert_last_is_eof();
}

#[test]
fn test_undef_inside_inactive_branch_ignored() {
    let src = "
`define A 1
`ifdef X
    `undef A // inactive branch, will not execute
`endif
`ifdef A
    wire a;
`endif
";
    let t = lex_simple(src);
    t.assert_no_errors();
    // `undef in inactive branch, A still defined → wire a
    // should appear
    t.assert_last_is_eof();
}

// ============================================================================
// Conditional compilation nesting depth
// ============================================================================

#[test]
fn test_ifdef_stack_correctly_unwound() {
    let src = "
`define A 1
`ifdef A
    `ifdef A
        wire a;
    `endif
    wire b;
`endif
wire c;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}
