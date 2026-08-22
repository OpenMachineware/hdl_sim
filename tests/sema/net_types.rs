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

//! Net types tests
//!
//! Coverage: wire declarations (incl. vectors), continuous assignment
//! to wire, input port implicit wire, wire/logic interaction within
//! a module, reg and logic equivalence

use hdlsim::driver::sema_check;

// ── wire declaration and assignment ──────────────────────

#[test]
fn wire_scalar() {
    let out = sema_check(
        r#"
module m;
    wire a;
    assign a = 1'b1;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

#[test]
fn wire_vector_8bit() {
    let out = sema_check(
        r#"
module m;
    wire [7:0] data;
    assign data = 8'hFF;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

#[test]
fn wire_vector_32bit() {
    let out = sema_check(
        r#"
module m;
    wire [31:0] bus;
    assign bus = 32'hDEAD_BEEF;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

// ── wire interconnection ────────────────────────────────

#[test]
fn wire_to_wire_assignment() {
    let out = sema_check(
        r#"
module m;
    wire [7:0] a, b;
    assign a = b;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

// ── input port implicit wire behaviour ──────────────────

#[test]
fn input_port_as_wire_read() {
    let out = sema_check(
        r#"
module m(input logic clk, input logic rst_n);
    wire internal;
    assign internal = clk & rst_n;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

// ── wire vector bit-select ──────────────────────────────

#[test]
fn wire_bit_select_assign() {
    let out = sema_check(
        r#"
module m;
    wire [7:0] data;
    wire bit0;
    assign bit0 = data[0];
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

// ── wire part-select ──────────────────────────────────

#[test]
fn wire_part_select_assign() {
    let out = sema_check(
        r#"
module m;
    wire [7:0] data;
    wire [3:0] nibble;
    assign nibble = data[3:0];
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

// ── redefined wire ──────────────────────────────────────

#[test]
fn wire_redefined() {
    let out = sema_check(
        r#"
module m;
    wire a;
    wire a;
endmodule
"#,
    );
    assert!(!out.ok());
}

// ── logic as register type ──────────────────────────────

#[test]
fn logic_in_proc_block() {
    let out = sema_check(
        r#"
module m;
    logic clk;
    logic [3:0] cnt;
    always_ff @(posedge clk) begin
        cnt <= cnt + 1;
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}
