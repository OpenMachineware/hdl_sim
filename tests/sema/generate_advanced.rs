// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! Advanced generate tests
//!
//! Coverage: genvar declarations, named blocks, memory builtins
//! (generate expansion belongs to the HIR phase)
//!
//! Expansion of generate for / if / case happens in the HIR phase;
//! sema only checks declaration syntax

use hdlsim::driver::sema_check;

// ── genvar declaration ──────────────────────────────────

#[test]
fn genvar_single() {
    let out = sema_check(
        r#"
module m;
    genvar i;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

#[test]
fn genvar_multiple() {
    let out = sema_check(
        r#"
module m;
    genvar i, j, k;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

// ── generate for (expansion in HIR, sema only ensures
//    no crash) ─────────────────────────────────────────

#[test]
fn generate_for_with_const_bound() {
    let out = sema_check(
        r#"
module m;
    genvar i;
    generate
        for (i = 0; i < 4; i = i + 1) begin : loop
            wire w;
            assign w = 1'b0;
        end
    endgenerate
endmodule
"#,
    );
    assert!(
        out.parse_errors().is_empty(),
        "parse errors: {:?}",
        out.parse_errors()
    );
}

#[test]
fn generate_if_const() {
    let out = sema_check(
        r#"
module m;
    generate
        if (1) begin : a
            wire w;
            assign w = 1'b0;
        end
    endgenerate
endmodule
"#,
    );
    assert!(
        out.parse_errors().is_empty(),
        "parse errors: {:?}",
        out.parse_errors()
    );
}

#[test]
fn generate_case_const() {
    let out = sema_check(
        r#"
module m;
    generate
        case (1)
            1: begin : b1
                wire w;
                assign w = 1'b0;
            end
            default: begin : bd
                wire w;
                assign w = 1'b1;
            end
        endcase
    endgenerate
endmodule
"#,
    );
    assert!(
        out.parse_errors().is_empty(),
        "parse errors: {:?}",
        out.parse_errors()
    );
}

// ── generate with named block ────────────────────────────

#[test]
fn named_generate_block_hier() {
    let out = sema_check(
        r#"
module m;
    genvar i;
    generate
        for (i = 0; i < 2; i = i + 1) begin : gen
            wire w;
            assign w = 1'b0;
        end
    endgenerate
endmodule
"#,
    );
    assert!(
        out.parse_errors().is_empty(),
        "parse errors: {:?}",
        out.parse_errors()
    );
}
