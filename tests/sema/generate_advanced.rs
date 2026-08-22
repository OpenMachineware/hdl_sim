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
