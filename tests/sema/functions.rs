// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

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
