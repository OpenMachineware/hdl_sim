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

//! Generate blocks: generate for / if / case
//! SystemVerilog generate blocks are used for parameterized hardware
//! construction

use hdlsim::driver::sema_check;

// ==================== generate for ====================

#[test]
fn test_generate_for() {
    let src = r#"
    module m;
        genvar i;
        generate
            for (i = 0; i < 4; i = i + 1) begin : gen_loop
                logic x;
                assign x = 1'b0;
            end
        endgenerate
    endmodule
    "#;
    let out = sema_check(src);
    // generate expansion is HIR's job; sema should at least parse
    // without crashing
    assert!(
        out.parse_errors().is_empty(),
        "parse errors: {:?}",
        out.parse_errors()
    );
}

// ==================== generate if ====================

#[test]
fn test_generate_if() {
    let src = r#"
    module m #(parameter int W = 8);
        generate
            if (W == 8) begin : w8
                logic [7:0] r;
            end else begin : w16
                logic [15:0] r;
            end
        endgenerate
    endmodule
    "#;
    let out = sema_check(src);
    assert!(
        out.parse_errors().is_empty(),
        "parse errors: {:?}",
        out.parse_errors()
    );
}

// ==================== generate case ====================

#[test]
fn test_generate_case() {
    let src = r#"
    module m #(parameter int W = 8);
        generate
            case (W)
                8: begin : w8
                    logic [7:0] r;
                end
                16: begin : w16
                    logic [15:0] r;
                end
                default: begin : w_other
                    logic [31:0] r;
                end
            endcase
        endgenerate
    endmodule
    "#;
    let out = sema_check(src);
    assert!(
        out.parse_errors().is_empty(),
        "parse errors: {:?}",
        out.parse_errors()
    );
}

// ==================== genvar declaration ====================

#[test]
fn test_genvar_declaration() {
    let src = r#"
    module m;
        genvar i, j;
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}
