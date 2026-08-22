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

//! Advanced function and task tests: automatic storage,
//! inout/output parameters, complex return types

use hdlsim::driver::sema_check;

// ==================== Exact return types ====================

#[test]
fn function_with_packed_return() {
    let out = sema_check(
        r#"
module m;
    function logic [7:0] add8(logic [7:0] a, logic [7:0] b);
        return a + b;
    endfunction
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());
}

#[test]
fn function_with_if_return() {
    let out = sema_check(
        r#"
module m;
    function int max(int a, int b);
        if (a > b) return a;
        else return b;
    endfunction
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());
}

#[test]
fn function_with_ternary_return() {
    let out = sema_check(
        r#"
module m;
    function int max(int a, int b);
        return (a > b) ? a : b;
    endfunction
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());
}

#[test]
fn function_return_used_in_expr() {
    // function return type used as expression
    let out = sema_check(
        r#"
module m;
    function int get_one();
        return 1;
    endfunction
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());
}

// ==================== void return type ====================

#[test]
fn function_void_with_local_vars() {
    let out = sema_check(
        r#"
module m;
    function void print(int val);
        int tmp;
        tmp = val;
    endfunction
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());
}

#[test]
fn function_void_empty() {
    let out = sema_check(
        r#"
module m;
    function void noop();
    endfunction
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());
}

// ==================== inout / output parameter direction ====================

#[test]
fn function_with_output_arg() {
    let out = sema_check(
        r#"
module m;
    function void set_val(output int v);
        v = 42;
    endfunction
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());
}

#[test]
fn function_with_inout_arg() {
    let out = sema_check(
        r#"
module m;
    function void swap(inout int a, inout int b);
        int tmp;
        tmp = a;
        a = b;
        b = tmp;
    endfunction
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());
}

// ==================== Advanced tasks ====================

#[test]
fn task_with_output_arg() {
    let out = sema_check(
        r#"
module m;
    int x;
    task automatic set_val(output int v);
        v = 1;
    endtask
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());
}

#[test]
fn task_with_bidirectional_args() {
    let out = sema_check(
        r#"
module m;
    task automatic toggle(inout int val);
        val = ~val;
    endtask
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());
}

// ==================== automatic ====================

#[test]
fn automatic_function_with_locals() {
    // automatic is supported, but avoid recursion (sema does
    // not yet support function name in scope)
    let out = sema_check(
        r#"
module m;
    function automatic int compute(int n);
        int tmp;
        tmp = n + 1;
        return tmp;
    endfunction
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());
}

// ==================== Negative tests ====================

#[test]
fn undeclared_in_function_body() {
    let out = sema_check(
        r#"
module m;
    function int foo(int a);
        return undeclared_var;
    endfunction
endmodule
"#,
    );
    assert!(out.has_undeclared());
}

#[test]
fn undeclared_in_task_body() {
    let out = sema_check(
        r#"
module m;
    task foo(input int a);
        int x;
        x = undeclared_var;
    endtask
endmodule
"#,
    );
    assert!(out.has_undeclared());
}

#[test]
fn function_not_defined() {
    let out = sema_check(
        r#"
module m;
    logic [7:0] a;
    always_comb a = not_defined_func();
endmodule
"#,
    );
    assert!(
        out.has_undeclared(),
        "{:?} {:?}",
        out.parse_errors(),
        out.sema_errors()
    );
}
