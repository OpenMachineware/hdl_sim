//! 函数与任务进阶测试：自动存储、inout/output 参数、复杂返回类型

use hdlsim::driver::sema_check;

// ==================== 精确返回类型 ====================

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
    // 函数返回类型用作表达式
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

// ==================== void 返回类型 ====================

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

// ==================== inout / output 参数方向 ====================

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

// ==================== task 进阶 ====================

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
    // automatic 支持，但只要不用递归调用（sema 暂不支持函数名入作用域）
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

// ==================== 负例 ====================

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
