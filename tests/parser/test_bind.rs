// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jia Liu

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
