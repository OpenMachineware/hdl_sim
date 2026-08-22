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

//! Compiler directive tests: `celldefine/`endcelldefine/`resetall/`pragma/`line etc.
//! Corresponds to SV-2017 sections 22.8~22.16

mod common;
use common::*;

// ============================================================================
// `celldefine / `endcelldefine
// ============================================================================

#[test]
fn test_celldefine_does_not_crash() {
    let src = "`celldefine\nwire a;\n`endcelldefine\n";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_celldefine_inside_inactive_branch_ignored() {
    let src = "
`ifdef X
    `celldefine
    wire a;
    `endcelldefine
`endif
wire b;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    // b is outside `endif, should appear
    t.assert_last_is_eof();
}

// ============================================================================
// `resetall
// ============================================================================

#[test]
fn test_resetall_does_not_crash() {
    let src = "`resetall\nwire a;\n";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_resetall_inside_inactive_branch_ignored() {
    let src = "
`ifdef X
    `resetall
`endif
wire a;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

// ============================================================================
// `pragma
// ============================================================================

#[test]
fn test_pragma_does_not_crash() {
    let src = "`pragma protect\nwire a;\n";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_pragma_inside_inactive_branch_ignored() {
    let src = "
`ifdef X
    `pragma protect
`endif
wire a;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

// ============================================================================
// `line
// ============================================================================

#[test]
fn test_line_directive_does_not_crash() {
    let src = "`line 42 \"other.sv\" 0\nwire a;\n";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_line_directive_inactive_branch_ignored() {
    let src = "
`ifdef X
    `line 42 \"other.sv\" 0
`endif
wire a;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

// ============================================================================
// `begin_keywords / `end_keywords
// ============================================================================

#[test]
fn test_keywords_directive_does_not_crash() {
    let src = "`begin_keywords \"1800-2017\"\nwire a;\n`end_keywords\n";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_keywords_inactive_branch_ignored() {
    let src = "
`ifdef X
    `begin_keywords \"1800-2017\"
    wire a;
    `end_keywords
`endif
wire b;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

// ============================================================================
// `unconnected_drive / `nounconnected_drive
// ============================================================================

#[test]
fn test_unconnected_drive_does_not_crash() {
    let src = "`unconnected_drive pull1\nwire a;\n`nounconnected_drive\n";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_unconnected_drive_inactive_branch_ignored() {
    let src = "
`ifdef X
    `unconnected_drive pull1
    wire a;
    `nounconnected_drive
`endif
wire b;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

// ============================================================================
// `default_nettype
// ============================================================================

#[test]
fn test_default_nettype_does_not_crash() {
    let src = "`default_nettype tri\nwire a;\n";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_default_nettype_inactive_branch_ignored() {
    let src = "
`ifdef X
    `default_nettype tri
`endif
wire a;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

// ============================================================================
// `timescale
// ============================================================================

#[test]
fn test_timescale_does_not_crash() {
    let src = "`timescale 1ns/1ps\nwire a;\n";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_timescale_same_on_both_sides() {
    let src = "`timescale 1ps/1ps\nwire a;\n";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_timescale_with_spaces() {
    let src = "`timescale   1ns  /  10ps\nwire a;\n";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_timescale_in_inactive_branch_ignored() {
    let src = "
`ifdef X
    `timescale 1ns/1ps
`endif
wire a;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

// ============================================================================
// include in inactive branch
// ============================================================================

#[test]
fn test_include_inside_inactive_branch_ignored() {
    let src = "
`ifdef X
    `include \"other.sv\"
`endif
wire a;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

// ============================================================================
// Combined test: multiple directives in sequence
// ============================================================================

#[test]
fn test_multiple_directives_in_sequence() {
    let src = "
`resetall
`timescale 1ns/1ps
`default_nettype tri
wire a;
`celldefine
wire b;
`endcelldefine
module m(input a, output b);
    assign b = a;
endmodule
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}
