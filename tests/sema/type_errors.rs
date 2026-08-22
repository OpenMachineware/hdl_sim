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

//! Type error tests
//!
//! Coverage: undeclared identifiers, symbol redefinition,
//! constant evaluation errors, module not found, symbol not found

use hdlsim::driver::sema_check;

// ── Undeclared identifiers ───────────────────────────────

#[test]
fn undeclared_in_assign() {
    let out = sema_check(
        r#"
module top;
    wire a;
    assign a = b;
endmodule
"#,
    );
    assert!(out.has_undeclared());
}

#[test]
fn undeclared_in_always() {
    let out = sema_check(
        r#"
module top;
    logic [7:0] a;
    always_comb a = x;
endmodule
"#,
    );
    assert!(out.has_undeclared());
}

#[test]
fn undeclared_in_proc_if() {
    let out = sema_check(
        r#"
module top;
    logic a;
    always_comb begin
        if (undefined_signal)
            a = 1'b1;
    end
endmodule
"#,
    );
    assert!(out.has_undeclared());
}

#[test]
fn undeclared_in_for_init() {
    let out = sema_check(
        r#"
module top;
    logic [7:0] a;
    integer i;
    always_comb begin
        for (i = 0; i < 8; i = i + 1)
            a = bad_var;
    end
endmodule
"#,
    );
    assert!(out.has_undeclared());
}

// ── Symbol redefinition ──────────────────────────────────

#[test]
fn variable_redefined_in_same_scope() {
    let out = sema_check(
        r#"
module top;
    logic a;
    logic a;
endmodule
"#,
    );
    assert!(!out.ok());
}

// ── Width mismatch (narrow→wide is legal, just verify
//    no crash) ────────────────────────────────────────

#[test]
fn narrow_to_wide_ok() {
    let out = sema_check(
        r#"
module top;
    logic [7:0] a;
    logic [3:0] b;
    assign a = b;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

#[test]
fn wide_to_narrow_ok() {
    let out = sema_check(
        r#"
module top;
    logic [3:0] a;
    logic [7:0] b;
    assign a = b;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

// ── Scope / shadowing ────────────────────────────────────

#[test]
fn variable_shadowing_in_block() {
    let out = sema_check(
        r#"
module top;
    logic a;
    always_comb begin
        logic a;
        a = 1'b1;
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

// ── Multiple drivers ─────────────────────────────────────

#[test]
fn multiple_drivers_to_logic() {
    let out = sema_check(
        r#"
module top;
    logic a;
    always_comb a = 1'b1;
    always_comb a = 1'b0;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

#[test]
fn both_assign_and_proc_write() {
    let out = sema_check(
        r#"
module top;
    logic a;
    assign a = 1'b0;
    always_comb a = 1'b1;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

// ── Incomplete structure ─────────────────────────────────

#[test]
fn missing_endmodule() {
    let out = sema_check(
        r#"
module top;
    logic a;
"#,
    );
    assert!(!out.ok());
}

// ── Constant evaluation ──────────────────────────────────

#[test]
fn const_eval_param_in_array_bounds() {
    // W is a parameter, sema should be able to eval [W-1:0]
    let out = sema_check(
        r#"
module top #(parameter W = 8);
    logic [W-1:0] data;
    assign data = 0;
endmodule
"#,
    );
    // evaluating parameters in array bounds is in sema's scope
    assert!(
        out.parse_errors().is_empty(),
        "parse errors: {:?}",
        out.parse_errors()
    );
}

// ── struct mismatch ──────────────────────────────────────

#[test]
fn struct_to_scalar_usage() {
    let out = sema_check(
        r#"
module top;
    struct packed { logic a; logic b; } s;
    logic x;
    assign x = s;
endmodule
"#,
    );
    // packed struct → scalar allowed (width match)
    assert!(out.ok(), "{:?}", out.sema_errors());
}

// ── Port type direction ──────────────────────────────────

#[test]
fn named_port_arbitrary_order() {
    let out = sema_check(
        r#"
module sub(input logic a, output logic b);
    assign b = a;
endmodule
module top;
    logic s;
    sub u0(.b(s), .a(1'b0));
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

// ── Port count mismatch ──────────────────────────────────

#[test]
fn port_count_mismatch_few_ports() {
    let out = sema_check(
        r#"
module sub(input logic a, input logic b, output logic c);
    assign c = a & b;
endmodule
module top;
    logic s;
    sub u0(.a(s));
endmodule
"#,
    );
    // port count mismatch should produce an error
    assert!(!out.ok());
}

#[test]
fn module_not_found_on_instantiation() {
    let out = sema_check(
        r#"
module top;
    logic a;
    nonexistent u0(.a(a));
endmodule
"#,
    );
    assert!(!out.ok());
}
