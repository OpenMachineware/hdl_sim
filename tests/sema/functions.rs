// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 xxx & HDLSim Contributors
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

//! Functions and tasks: function / task declaration and invocation

use hdlsim::driver::sema_check;

// ==================== function declarations ====================

#[test]
fn test_function_decl() {
    let src = r#"
    module m;
        function logic foo;
            return 1'b1;
        endfunction
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_function_with_args() {
    let src = "module m; function int add(int a, b); return a + b; endfunction endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_function_void() {
    let src = r#"
    module m;
        function void foo();
            int x;
        endfunction
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_function_int_return() {
    let src = r#"
    module m;
        function int get_one();
            return 1;
        endfunction
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== task declarations ====================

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
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_task_with_args() {
    let src = "module m; task automatic mytask(int a, output int b); b = a; endtask endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_task_void_no_args() {
    let src = r#"
    module m;
        task foo;
            int x;
        endtask
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== function / task parameter usage ====================

#[test]
fn test_function_param_use() {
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
fn test_task_param_use() {
    let src = r#"
    module m;
        task automatic mytask(int a, output int b);
            b = a + 1;
        endtask
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== Negative tests ====================

#[test]
fn test_undeclared_in_function_body() {
    let src = r#"
    module m;
        function int foo();
            return undeclared_var;
        endfunction
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.has_undeclared());
}

#[test]
fn test_undeclared_in_task_body() {
    let src = r#"
    module m;
        task foo;
            undeclared_var = 1'b0;
        endtask
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.has_undeclared());
}
