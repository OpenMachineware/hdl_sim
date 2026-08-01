use super::common::*;

#[test]
fn test_interface_with_modport() {
    let src = r#"
    interface my_if;
        logic req, gnt;
        modport master (output req, input gnt);
        modport slave (input req, output gnt);
    endinterface
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}

#[test]
fn test_interface_with_clocking_and_modport() {
    let src = r#"
    interface my_if;
        logic clk, req, gnt;
        clocking cb @(posedge clk);
            input gnt;
            output req;
        endclocking
        modport master (clocking cb, output req);
        modport slave (clocking cb);
    endinterface
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}

#[test]
fn test_interface_with_method() {
    let src = r#"
    interface my_if;
        logic data;
        task send(input logic [7:0] d);
            data = d;
        endtask
        function logic [7:0] recv();
            return data;
        endfunction
    endinterface
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}

#[test]
fn test_interface_parameterized() {
    let src = r#"
    interface my_if #(parameter WIDTH = 8);
        logic [WIDTH-1:0] data;
    endinterface
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}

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
