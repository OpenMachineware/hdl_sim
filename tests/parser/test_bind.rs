// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

use super::common::*;

#[test]
fn test_bind_statement() {
    let src = r#"
    module dut;
        logic clk, rst;
    endmodule
    module assertion_mod(input clk, input rst);
        assert property (@(posedge clk) !rst);
    endmodule
    bind dut assertion_mod u_assertion_mod(.clk(clk), .rst(rst));
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}
