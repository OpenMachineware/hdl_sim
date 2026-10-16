// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jia Liu

use super::common::*;

#[test]
fn test_nested_module() {
    let src = r#"
    module top;
        logic a, b;
        module inner;
            logic x;
        endmodule
    endmodule
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}

#[test]
fn test_parameterized_module_instantiation_full() {
    let src = r#"
    module sub #(parameter W = 8, parameter D = 1);
        logic [W-1:0] data;
    endmodule
    module top;
        sub #(.W(16), .D(2)) u_sub ();
    endmodule
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}
