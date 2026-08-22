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

//! Scope: variable declaration+use / undeclared identifiers
//! (negative) / nested scope

use hdlsim::driver::sema_check;

// ==================== Variable declaration and use ====================

#[test]
fn test_var_decl_and_use() {
    let src = "module m; logic a, b; assign a = b; endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_var_use_in_expr() {
    let src = r#"
    module m;
        logic [7:0] a, b, c;
        assign a = b + c;
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_multiple_vars_same_scope() {
    let src = "module m; logic a; logic b; assign a = b; endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_port_declared_and_used() {
    let src = r#"
    module m(input logic a, output logic b);
        assign b = a;
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== Undeclared identifiers (negative) ====================

#[test]
fn test_undeclared_in_module() {
    let src = "module m; assign a = b; endmodule";
    let out = sema_check(src);
    assert!(out.has_undeclared());
    assert!(!out.ok());
}

#[test]
fn test_undeclared_in_function() {
    let src = r#"
    module m;
        function int foo();
            return x;
        endfunction
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.has_undeclared(), "expected undeclared in function");
}

#[test]
fn test_undeclared_in_begin_block() {
    let src = r#"
    module m;
        initial begin
            a = 1'b0;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.has_undeclared(), "expected undeclared in begin block");
}

#[test]
fn test_undeclared_in_expression() {
    let src = "module m; logic a; assign a = b + c; endmodule";
    let out = sema_check(src);
    assert!(out.has_undeclared());
}

#[test]
fn test_undeclared_in_conditional() {
    let src = r#"
    module m;
        initial begin
            if (x) begin
            end
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.has_undeclared(), "expected undeclared in conditional");
}

#[test]
fn test_undeclared_in_case() {
    let src = r#"
    module m;
        initial begin
            case (sel)
                default: ;
            endcase
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.has_undeclared(), "expected undeclared in case");
}

// ==================== Function parameter scope ====================

#[test]
fn test_function_param_in_scope() {
    let src = r#"
    module m;
        function int add(int a, int b);
            return a + b;
        endfunction
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_undeclared_outside_function() {
    // function parameters should not leak outside the function
    let src = r#"
    module m;
        function int foo(int a);
            return a;
        endfunction
        initial begin
            a = 1'b0;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(
        out.has_undeclared(),
        "expected undeclared (function param leaked)"
    );
}

// ==================== Module port scope ====================

#[test]
fn test_port_used_in_body() {
    let src = r#"
    module m(input logic clk, output logic q);
        always_ff @(posedge clk) begin
            q <= 1'b1;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}
