// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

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
