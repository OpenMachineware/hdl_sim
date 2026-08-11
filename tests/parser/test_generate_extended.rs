// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

use super::common::*;

#[test]
fn test_generate_if() {
    let src = r#"
    module m #(parameter WIDTH = 8);
        generate
            if (WIDTH == 8) begin
                logic [7:0] data;
            end else begin
                logic [15:0] data;
            end
        endgenerate
    endmodule
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}

#[test]
fn test_generate_for() {
    let src = r#"
    module m;
        genvar i;
        generate
            for (i = 0; i < 4; i++) begin
                logic d;
            end
        endgenerate
    endmodule
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}

#[test]
fn test_generate_case() {
    let src = r#"
    module m #(parameter TYPE = 0);
        generate
            case (TYPE)
                0: logic a;
                1: logic b;
                default: logic c;
            endcase
        endgenerate
    endmodule
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}

#[test]
fn test_generate_nested_begin_end() {
    let src = r#"
    module m;
        generate
            begin
                logic a;
                logic b;
            end
        endgenerate
    endmodule
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}
