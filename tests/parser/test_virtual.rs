// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jia Liu

use super::common::*;

#[test]
fn test_virtual_class() {
    let src = r#"
    virtual class Base;
        pure virtual function void foo();
    endclass
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}

#[test]
fn test_virtual_interface_var() {
    let src = r#"
    interface my_if;
        logic clk;
    endinterface
    module m;
        virtual my_if vif;
    endmodule
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}

#[test]
fn test_regular_class_still_works() {
    let src = r#"
    class Foo;
        int x;
    endclass
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}
