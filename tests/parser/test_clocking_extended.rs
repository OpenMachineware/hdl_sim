// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

use super::common::*;

#[test]
fn test_clocking_with_input_skew_only() {
    let src = r#"
    module m;
        clocking cb @(posedge clk);
            input #1step req;
            output gnt;
        endclocking
    endmodule
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}

#[test]
fn test_clocking_default_skew() {
    let src = r#"
    module m;
        clocking cb @(posedge clk);
            default input #1step output #0;
            input req;
            output gnt;
        endclocking
    endmodule
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}

#[test]
fn test_clocking_inout() {
    let src = r#"
    module m;
        clocking cb @(posedge clk);
            inout data;
        endclocking
    endmodule
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}

#[test]
fn test_clocking_with_default_value() {
    let src = r#"
    module m;
        clocking cb @(posedge clk);
            input req = 1'b0;
            output gnt = 1'b1;
        endclocking
    endmodule
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}
