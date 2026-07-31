extern crate hdlsim;

use super::common::{
    assert_module_name, assert_no_errors, assert_node_count, with_parser_simple,
};
use hdlsim::{ParserError, ParserErrorKind};

#[test]
fn test_empty_module() {
    // 最简 case：验证全链路 source → lex → parse → AstNode 跑通
    let src = "module m; endmodule";

    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
        assert_module_name(&units, "m");
    });
}

#[test]
fn test_module_with_ports() {
    let src = "module m(input a, output b); endmodule";

    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
        assert_module_name(&units, "m");
    });
}

#[test]
fn test_module_with_logic_var() {
    let src = "module m; logic x; endmodule";

    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_two_modules() {
    let src = r#"
module a; endmodule
module b; endmodule
"#;

    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 2);
    });
}

#[test]
fn test_syntax_error_recovery() {
    // 故意写错：缺少 endmodule，Parser 应该报错但不 panic
    let src = "module m;";

    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        // 不要求无错误——这里要求：至少不崩溃，errors 里有内容
        let errs: Vec<&ParserError> = errors.iter().collect();
        assert!(!errs.is_empty(), "Expected parser error but got none");
        // 顺便验证错误类型
        assert!(matches!(errs[0].kind, ParserErrorKind::InvalidModuleDecl));
    });
}

#[test]
fn test_module_with_typed_ports() {
    let src = "module m(input logic a, output logic b); endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
        assert_module_name(&units, "m");
    });
}

#[test]
fn test_module_with_localparam() {
    let src = "module m; localparam int N = 10; endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_typedef_with_range() {
    // typedef logic [7:0] byte_t;
    let src = "module m; typedef logic [7:0] byte_t; endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_continuous_assign() {
    // assign a = b;
    let src = "module m; assign a = b; endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_always_block() {
    // always @(posedge clk) a = b;
    let src = "module m; always @(posedge clk) a = b; endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_if_statement() {
    // if (a) b = c;
    let src = "module m; if (a) b = c; endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_for_loop() {
    // for (i = 0; i < 10; i++) begin end
    let src = "module m; for (i = 0; i < 10; i++) begin end endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_initial_block_with_nonblocking_assign() {
    // initial a <= b;
    let src = "module m; initial a <= b; endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_case_statement() {
    let src = r#"
    module m;
        case (sel)
            1'b0: a = b;
            1'b1: c = d;
            default: e = f;
        endcase
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_while_loop() {
    // while (a < b) begin c = d; end
    let src = "module m; while (a < b) begin c = d; end endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_fork_join() {
    // fork a = b; c = d; join
    let src = "module m; fork a = b; c = d; join endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_repeat_loop() {
    // repeat (4) a = b;
    let src = "module m; repeat (4) a = b; endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_forever_loop() {
    // forever a = b;
    let src = "module m; forever a = b; endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_function_declaration() {
    let src = "module m; function int add(int a, b); return a + b; endfunction endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_task_declaration() {
    let src = "module m; task automatic mytask(int a, output int b); b = a; endtask endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_do_while_loop() {
    // do a = b; while (a < c);
    let src = "module m; do a = b; while (a < c); endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_module_instantiation() {
    // sub_module inst_name (.a(w), .b(c));
    let src = "module m; sub_module inst (.a(w), .b(c)); endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_module_instantiation_with_params() {
    // sub_module #(.W(8), .D(4)) inst (.a(w), .b(x));
    let src =
        "module m; sub_module #(.W(8), .D(4)) inst (.a(w), .b(x)); endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_generate_if() {
    // generate if (1) begin end endgenerate
    let src = "module m; generate if (1) begin end endgenerate endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_concurrent_assert() {
    // 并发断言：模块顶层，直接 assert (expr);
    let src = "module m; assert (a == b); endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_immediate_assert() {
    // initial assert (a == b) $error("mismatch");
    let src =
        "module m; initial assert (a == b) $error(\"mismatch\"); endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_generate_for() {
    // generate for (genvar i = 0; i < 8; i++) begin end endgenerate
    let src = r#"
    module m;
        generate
            for (genvar i = 0; i < 8; i++) begin
            end
        endgenerate
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_disable_fork() {
    // initial disable fork;
    let src = "module m; initial disable fork; endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_wait_statement() {
    // initial wait (a) b = c;
    let src = "module m; initial wait (a) b = c; endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_break_and_continue() {
    // for (i = 0; i < 10; i++) begin if (i == 5) break; else continue; end
    let src = r#"
    module m;
        for (i = 0; i < 10; i++) begin
            if (i == 5) break;
            else continue;
    end endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_always_comb() {
    // always_comb a = b;
    let src = "module m; always_comb a = b; endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_foreach_loop() {
    // foreach (arr[i]) a = arr[i];
    let src = "module m; initial foreach (arr[i]) a = arr[i]; endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_class_declaration() {
    let src = r#"
    module m;
        class my_class;
            int x;
            function void set(int v); x = v; endfunction
        endclass
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_class_extends() {
    let src = r#"
    module m;
        class Base; int x; endclass
        class Child extends Base; int y; endclass
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_always_ff() {
    // always_ff @(posedge clk) a <= b;
    let src = "module m; always_ff @(posedge clk) a <= b; endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_always_latch() {
    // always_latch a = b;
    let src = "module m; always_latch a = b; endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_interface_declaration() {
    let src = r#"
    module m;
        interface my_if;
            logic valid;
            logic [7:0] data;
        endinterface
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_covergroup_declaration() {
    let src = r#"
    module m;
        covergroup cg;
            coverpoint x;
        endgroup
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_enum_declaration() {
    let src = "module m; typedef enum { RED, GREEN, BLUE } color_t; endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_struct_declaration() {
    let src =
        "module m; typedef struct { int x; logic y; } my_struct_t; endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_import_statement() {
    let src = "module m; import my_pkg::*; endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_package_declaration() {
    let src = r#"
    package my_pkg;
        typedef enum { READ, WRITE } cmd_t;
        function void helper(); endfunction
    endpackage
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_case_statement_2() {
    let src = r#"
    module m;
        initial case (sel)
            1'b0: a = b;
            1'b1: a = c;
            default: a = d;
        endcase
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_repeat_loop_2() {
    let src = "module m; initial repeat (8) a = a + 1; endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_fork_join_2() {
    let src = "module m; initial fork a = b; #10 c = d; join endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_do_while_loop_2() {
    let src = "module m; initial do a = a + 1; while (a < 10); endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_modport_declaration() {
    let src = r#"
    module m;
        interface my_if;
            logic valid;
            logic ready;
            modport master (output valid, input ready);
            modport slave (input valid, output ready);
        endinterface
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_clocking_block() {
    let src = r#"
    module m;
        interface my_if;
            logic clk;
            logic data;
            clocking cb @(posedge clk);
                input data;
                output #2 data_out;
            endclocking
        endinterface
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_constraint_block() {
    let src = r#"
    module m;
        class my_class;
            bit [7:0] data;
            constraint c_data { data > 0; data < 100; }
        endclass
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_rand_variable() {
    let src = r#"
    module m;
        class my_class;
            rand bit [7:0] data;
            randc bit valid;
        endclass
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_continuous_assign_2() {
    let src = "module m; assign a = b & c; endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_program_declaration() {
    let src = r#"
    program automatic testbench;
        initial $display("hello");
    endprogram
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_return_statement() {
    let src = "module m; function int get(); return 42; endfunction endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_virtual_method() {
    let src = r#"
    module m;
        class Base;
            virtual function int get(); return 0; endfunction
        endclass
        class Child extends Base;
            function int get(); return 1; endfunction
        endclass
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_force_and_release() {
    let src =
        "module m; initial begin force a = b; #10 release a; end endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_final_method() {
    let src = r#"
    module m;
        class Base;
            final function void done(); endfunction
        endclass
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_pure_virtual_method() {
    let src = r#"
    module m;
        class Base;
            pure virtual function int get();
        endclass
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_extern_method() {
    let src = r#"
    module m;
        class my_class;
            extern function int compute(int a, int b);
        endclass
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_let_declaration() {
    let src = "module m; let MAX = 10; endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_generate_case() {
    let src = r#"
    module m;
        parameter TYPE = 1;
        generate
            case (TYPE)
                0: begin end
                1: begin end
                default: begin end
            endcase
        endgenerate
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_generate_case_2() {
    let src = r#"
    module m;
        localparam TYPE = 1;
        generate
            case (TYPE)
                0: begin end
                1: begin end
                default: begin end
            endcase
        endgenerate
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_casez_statement() {
    let src = r#"
    module m;
    initial
        casez (sel)
            3'b001: a = b;
            default: a = c;
        endcase
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_casez_statement_2() {
    let src = r#"
    module m;
    initial
        casez (sel)
            3'b??1: a = b;
            default: a = c;
        endcase
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_casex_statement() {
    let src = r#"
    module m;
        initial casex (sel)
            4'b001z: a = b;
            default: a = c;
        endcase
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_casex_statement_2() {
    let src = r#"
    module m;
        initial casex (sel)
            4'b001?: a = b;
            default: a = c;
        endcase
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_timeunit_and_timeprecision() {
    let src = r#"
    module m;
        timeunit 1ns;
        timeprecision 1ps;
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_always_comb_2() {
    let src = r#"
    module m;
        logic a;
        logic b;
        always_comb begin
            a = b;
        end
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_always_ff_2() {
    let src = r#"
    module m;
        logic clk;
        logic d;
        logic q;
        always_ff @(posedge clk) begin
            q <= d;
        end
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_always_latch_2() {
    let src = r#"
    module m;
        logic en;
        logic q;
        always_latch begin
            if (en) q <= 1'b1;
        end
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_continuous_assign_3() {
    let src = r#"
    module m;
        logic a;
        logic b;
        assign a = b;
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_initial_block() {
    let src = r#"
    module m;
        logic a;
        initial begin
            a = 1'b0;
        end
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_fork_join_3() {
    let src = r#"
    module m;
        logic a;
        initial fork
            #10 a = 1'b1;
        join
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_for_loop_2() {
    let src = r#"
    module m;
        integer i;
        initial for (i = 0; i < 5; i = i + 1) i = i + 1;
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_while_loop_2() {
    let src = r#"
    module m;
        integer i;
        initial while (i < 10) i = i + 1;
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_repeat_loop_3() {
    let src = r#"
    module m;
        integer i;
        initial repeat (5) i = i + 1;
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_forever_loop_2() {
    let src = r#"
    module m;
        integer i;
        initial forever i = i + 1;
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_wait_statement_2() {
    let src = r#"
    module m;
        logic clk;
        logic a;
        initial wait (clk) a = 1'b1;
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_task_decl() {
    let src = r#"
    module m;
        logic a;
        task set_a;
            a = 1'b1;
        endtask
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_generate_if_2() {
    let src = r#"
    module m;
        parameter WIDTH = 8;
        generate
            if (WIDTH == 8) begin
                logic a;
            end else begin
                logic b;
            end
        endgenerate
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_generate_for_2() {
    let src = r#"
    module m;
        parameter WIDTH = 4;
        generate
            for (genvar i = 0; i < WIDTH; i = i + 1) begin
                logic a;
            end
        endgenerate
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_package_decl() {
    let src = r#"
    package my_pkg;
        parameter WIDTH = 8;
    endpackage
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_interface_decl() {
    let src = r#"
    interface my_if;
        logic valid;
        logic ready;
    endinterface
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_program_decl() {
    let src = r#"
    program my_prog;
        logic a;
        initial a = 1'b0;
    endprogram
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_assert_statement() {
    let src = r#"
    module m;
        logic a;
        initial assert (a);
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_import_statement_2() {
    let src = r#"
    module m;
        import my_pkg::WIDTH;
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_typedef() {
    let src = r#"
    module m;
        typedef logic [7:0] byte_t;
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_enum_decl() {
    let src = r#"
    module m;
        enum logic [1:0] { RED, GREEN, BLUE } color_t;
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_struct_decl() {
    let src = r#"
    module m;
        struct { logic valid; logic [7:0] data; } my_struct;
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_union_decl() {
    let src = r#"
    module m;
        union { logic [7:0] a; logic [15:0] b; } my_union;
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_return_statement_2() {
    let src = r#"
    module m;
        function logic foo;
            return 1'b1;
        endfunction
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_concatenation() {
    let src = r#"
    module m;
        logic [1:0] a;
        logic b;
        logic c;
        assign a = {b, c};
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_replication() {
    let src = r#"
    module m;
        logic [3:0] a;
        logic b;
        assign a = {4{b}};
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_bit_select() {
    let src = r#"
    module m;
        logic [7:0] a;
        logic b;
        assign b = a[3];
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_part_select() {
    let src = r#"
    module m;
        logic [7:0] a;
        logic [3:0] b;
        assign b = a[3:0];
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_do_while_loop_3() {
    let src = r#"
    module m;
        integer i;
        initial do i = i + 1; while (i < 10);
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_disable_statement() {
    let src = r#"
    module m;
        initial begin
            fork
                : label
                #10 $display("hello");
            join_none
            disable label;
        end
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_disable_statement_2() {
    let src = r#"
    module m;
        logic a;
        initial begin
            fork
                : label
                a = 1'b1;
            join_none
            disable label;
        end
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_force_statement() {
    let src = r#"
    module m;
        logic a;
        logic b;
        initial force a = b;
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_release_statement() {
    let src = r#"
    module m;
        logic a;
        initial begin
            force a = 1'b1;
            release a;
        end
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_if_else_statement() {
    let src = r#"
    module m;
        logic a, b, sel;
        always_comb begin
            if (sel)
                a = b;
            else
                a = 1'b0;
        end
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_class_decl() {
    let src = r#"
    module m;
        class my_class;
            int x;
            function void set_x(int v);
                x = v;
            endfunction
        endclass
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_modport_decl() {
    let src = r#"
    interface my_if;
        logic valid;
        logic [7:0] data;
        modport master (output valid, input data);
        modport slave (input valid, output data);
    endinterface
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_constraint_block_2() {
    let src = r#"
    module m;
        class my_class;
            rand int x;
            constraint c { x > 0; x < 10; }
        endclass
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_covergroup_decl() {
    let src = r#"
    module m;
        logic clk;
        logic [7:0] addr;
        covergroup cg @(posedge clk);
            cp: coverpoint addr { bins b1 = {0, 1}; }
        endgroup
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_final_block() {
    let src = r#"
    module m;
        logic a;
        final a = 1'b0;
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_clocking_block_2() {
    let src = r#"
    module m;
        logic clk;
        logic data;
        clocking cb @(posedge clk);
            output data;
        endclocking
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_interface_instantiation() {
    let src = r#"
    interface my_if;
        logic valid;
        logic data;
    endinterface
    module m;
        my_if inst_if();
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 2); // interface 定义 + module 定义
    });
}

#[test]
fn test_case_statement_3() {
    let src = r#"
    module m;
        logic [1:0] sel;
        logic a;
        always_comb begin
            case (sel)
                2'b00: a = 1'b0;
                2'b01: a = 1'b1;
                default: a = 1'b0;
            endcase
        end
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_localparam_decl() {
    let src = r#"
    module m;
        localparam WIDTH = 8;
        logic [WIDTH-1:0] a;
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_unique_case_statement() {
    let src = r#"
    module m;
        logic [1:0] sel;
        logic a;
        always_comb begin
            unique case (sel)
                2'b00: a = 1'b0;
                2'b01: a = 1'b1;
                default: a = 1'b0;
            endcase
        end
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_priority_case_statement() {
    let src = r#"
    module m;
        logic [1:0] sel;
        logic a;
        always_comb begin
            priority case (sel)
                2'b00: a = 1'b0;
                2'b01: a = 1'b1;
                default: a = 1'b0;
            endcase
        end
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}
