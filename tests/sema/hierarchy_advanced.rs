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

//! Hierarchical instantiation advanced tests
//!
//! Coverage: named port connections, deep nesting, instantiated module
//! verification, port matching, multiple instantiation

use hdlsim::SemaErrorKind;
use hdlsim::driver::sema_check;
use hdlsim::driver::sema_check::ParserError;

// ── Named port connections (supported syntax) ─────────────

#[test]
fn named_port_single_output() {
    let out = sema_check(
        r#"
module sub(input logic a, output logic b);
    assign b = a;
endmodule
module top;
    logic s, t;
    sub u0(.a(s), .b(t));
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

#[test]
fn named_port_inout() {
    let out = sema_check(
        r#"
module sub(inout logic io);
endmodule
module top;
    logic bus;
    sub u0(.io(bus));
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

#[test]
fn named_port_multiple_inputs() {
    let out = sema_check(
        r#"
module sub(input logic a, input logic b, output logic c);
    assign c = a & b;
endmodule
module top;
    logic x, y, z;
    sub u0(.a(x), .b(y), .c(z));
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

// ── Deep nesting ────────────────────────────────────────

#[test]
fn three_level_nested() {
    let out = sema_check(
        r#"
module leaf(input logic in, output logic out);
    assign out = in;
endmodule
module mid(input logic in, output logic out);
    leaf l(.in(in), .out(out));
endmodule
module top(input logic in, output logic out);
    mid m(.in(in), .out(out));
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

#[test]
fn deep_nested_four_levels() {
    let out = sema_check(
        r#"
module l1(input logic a, output logic b);
    assign b = a;
endmodule
module l2(input logic a, output logic b);
    l1 u(.a(a), .b(b));
endmodule
module l3(input logic a, output logic b);
    l2 u(.a(a), .b(b));
endmodule
module top;
    logic a, b;
    l3 u(.a(a), .b(b));
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

// ── Multiple instantiation and different modules ──────────

#[test]
fn multiple_instances_same_module() {
    let out = sema_check(
        r#"
module sub(input logic a, output logic b);
    assign b = a;
endmodule
module top;
    logic s1, s2, t1, t2;
    sub u1(.a(s1), .b(t1));
    sub u2(.a(s2), .b(t2));
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

#[test]
fn multiple_instances_different_modules() {
    let out = sema_check(
        r#"
module and2(input logic a, b, output logic c);
    assign c = a & b;
endmodule
module or2(input logic a, b, output logic c);
    assign c = a | b;
endmodule
module top;
    logic x, y, z, w;
    and2 a1(.a(x), .b(y), .c(z));
    or2  o1(.a(x), .b(y), .c(w));
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

#[test]
fn module_with_no_ports() {
    let out = sema_check(
        r#"
module leaf;
endmodule
module top;
    leaf l();
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

// ── Module redefinition ──────────────────────────────────

#[test]
fn module_already_defined() {
    let out = sema_check(
        r#"
module dup;
endmodule
module dup;
endmodule
"#,
    );
    assert!(!out.ok());
}

// ── Module not found ─────────────────────────────────────

#[test]
fn module_not_found() {
    let out = sema_check(
        r#"
module top;
    nonexistent u0();
endmodule
"#,
    );
    // TODO: should error, but sema does not yet verify that
    // the instantiated module exists
    assert!(!out.ok());
}
