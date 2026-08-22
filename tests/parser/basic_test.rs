// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu & HDLSim Contributors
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

extern crate hdlsim;
use super::common::{
    assert_module_name, assert_no_errors, assert_node_count, with_parser_simple,
};
use hdlsim::{ParserError, ParserErrorKind};

// ==================== Basic module structure ====================

#[test]
fn test_empty_module() {
    let src = "module m; endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
        assert_module_name(&units, "m");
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
    let src = "module m;";
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        let errs: Vec<&ParserError> = errors.iter().collect();
        assert!(!errs.is_empty(), "Expected parser error but got none");
        assert!(matches!(errs[0].kind, ParserErrorKind::InvalidModuleDecl));
    });
}

// ==================== Module ports ====================

#[test]
fn test_module_with_anonymous_ports() {
    let src = "module m(input a, output b); endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
        assert_module_name(&units, "m");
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

// ==================== Variables and parameters ====================

#[test]
fn test_module_with_logic_var() {
    let src = "module m; logic x; endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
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
fn test_localparam_used_in_width() {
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
fn test_multi_var_decl_with_init() {
    let src = r#"
    module m;
        logic a = 1'b0, b;
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_multi_var_decl_all_init() {
    let src = r#"
    module m;
        logic a = 1'b0, b = 1'b1;
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

// ==================== Continuous assignment ====================

#[test]
fn test_continuous_assign_single() {
    let src = "module m; assign a = b; endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_continuous_assign_with_binary_op() {
    let src = "module m; assign a = b & c; endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_continuous_assign_with_concat_lhs() {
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

// ==================== Procedural blocks ====================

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
fn test_always_comb() {
    let src = r#"
    module m;
        logic a, b;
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
fn test_always_ff() {
    let src = r#"
    module m;
        logic clk, d, q;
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
fn test_always_latch() {
    let src = r#"
    module m;
        logic en, q;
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

// ==================== Event control and timing ====================

#[test]
fn test_always_at_posedge() {
    let src = "module m; always @(posedge clk) a = b; endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_always_bare() {
    let src = "module m; always @(posedge clk) a = b; endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_wait_statement() {
    let src = r#"
    module m;
        logic clk, a;
        initial wait (clk) a = 1'b1;
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

// ==================== Assignment ====================

#[test]
fn test_nonblocking_assign_in_initial() {
    let src = "module m; initial a <= b; endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_force_and_release() {
    let src = r#"
    module m;
        logic a, b;
        initial begin
            force a = b;
            #10 release a;
        end
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

// ==================== Conditionals and branches ====================

#[test]
fn test_if_statement() {
    let src = "module m; if (a) b = c; endmodule";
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
            if (sel) a = b;
            else a = 1'b0;
        end
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_case_statement() {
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
fn test_casez_statement() {
    let src = r#"
    module m;
        logic [2:0] sel;
        logic a, b, c;
        initial casez (sel)
            3'b001: a = b;
            3'b??1: c = b;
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
        logic [3:0] sel;
        logic a, b, c;
        initial casex (sel)
            4'b001z: a = b;
            4'b001?: c = b;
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

// ==================== Loops ====================

#[test]
fn test_for_loop() {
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
fn test_for_loop_postinc() {
    let src = "module m; for (i = 0; i < 10; i++) begin end endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_while_loop() {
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
fn test_repeat_loop() {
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
fn test_forever_loop() {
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
fn test_do_while_loop() {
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
fn test_foreach_loop() {
    let src = "module m; initial foreach (arr[i]) a = arr[i]; endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_break_and_continue() {
    let src = r#"
    module m;
        integer i;
        initial for (i = 0; i < 10; i++) begin
            if (i == 5) break;
            else continue;
        end
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

// ==================== Fork-Join ====================

#[test]
fn test_fork_join() {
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
fn test_disable_named_fork() {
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
fn test_disable_fork() {
    let src = "module m; initial disable fork; endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

// ==================== Assertions ====================

#[test]
fn test_concurrent_assert() {
    let src = "module m; assert (a == b); endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_immediate_assert_with_action() {
    let src = r#"
    module m;
        logic a, b;
        initial assert (a == b) $error("mismatch");
    endmodule
    "#;
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

// ==================== Functions and tasks ====================

#[test]
fn test_function_decl() {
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
fn test_function_with_args() {
    let src = "module m; function int add(int a, b); return a + b; endfunction endmodule";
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
fn test_task_with_args() {
    let src = "module m; task automatic mytask(int a, output int b); b = a; endtask endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

// ==================== Module instantiation ====================

#[test]
fn test_module_instantiation() {
    let src = "module m; sub_module inst (.a(w), .b(c)); endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

#[test]
fn test_module_instantiation_with_params() {
    let src =
        "module m; sub_module #(.W(8), .D(4)) inst (.a(w), .b(x)); endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

// ==================== Generate ====================

#[test]
fn test_generate_if() {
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
fn test_generate_for() {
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
fn test_generate_case() {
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

// ==================== Type definitions ====================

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

// ==================== Expressions ====================

#[test]
fn test_concatenation() {
    let src = r#"
    module m;
        logic [1:0] a;
        logic b, c;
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

// ==================== Classes ====================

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
fn test_rand_variables() {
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
fn test_constraint_block() {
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

// ==================== Interfaces ====================

#[test]
fn test_interface_decl() {
    let src = r#"
    interface my_if;
        logic valid;
        logic [7:0] data;
    endinterface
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
        assert_node_count(&units, 2);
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
fn test_clocking_block() {
    let src = r#"
    module m;
        logic clk, data;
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

// ==================== Packages and imports ====================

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
fn test_import_statement() {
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
fn test_import_wildcard() {
    let src = "module m; import my_pkg::*; endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}

// ==================== Program ====================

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
fn test_program_automatic() {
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

// ==================== Covergroups ====================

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

// ==================== Time units ====================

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

// ==================== Miscellaneous ====================

#[test]
fn test_let_declaration() {
    let src = "module m; let MAX = 10; endmodule";
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
        assert_node_count(&units, 1);
    });
}
