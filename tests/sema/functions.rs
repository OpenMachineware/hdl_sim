//! 函数与任务：function / task 声明与调用

use hdlsim::driver::sema_check;

// ==================== function 声明 ====================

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
#[ignore = "parser gap: function 体内 parse_statement_opt 不尝试 \
            parse_declaration_opt，int x; 不被解析为声明 → x 被当表达式"]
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

// ==================== task 声明 ====================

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
#[ignore = "parser gap: task 体内 parse_statement_opt 不尝试 \
            parse_declaration_opt，int x; 不被解析为声明 → x 被当表达式"]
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

// ==================== function / task 参数使用 ====================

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

// ==================== 负例 ====================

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
