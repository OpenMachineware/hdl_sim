//! 参数：parameter / localparam

use hdlsim::driver::sema_check;

// ==================== localparam ====================

#[test]
fn test_localparam_int() {
    let src = "module m; localparam int N = 10; endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_localparam_logic() {
    let src = "module m; localparam logic [7:0] W = 8; endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_localparam_untyped() {
    let src = "module m; localparam N = 10; endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_localparam_with_expr() {
    let src = "module m; localparam int N = 2 + 3; endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== parameter ====================

#[test]
fn test_parameter_int() {
    let src = "module m; parameter int N = 10; endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_parameter_untyped() {
    let src = "module m; parameter N = 10; endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== localparam 用作宽度 ====================

#[test]
#[ignore = "resolver eval_constant_expression 不支持 Identifier 引用 \
            localparam 求值；需要 sema 支持 localparam 符号 → 值的常量折叠"]
fn test_localparam_used_in_width() {
    // localparam 常量折叠到数组宽度
    // 限制：resolver 的 eval_constant_expression 只支持 LiteralInt 和
    // BinaryOp，不支持 Identifier 引用 localparam。此处 WIDTH-1 中
    // WIDTH 是 Identifier，eval 会失败 → 报 ConstEvalError
    let src = r#"
    module m;
        localparam WIDTH = 8;
        logic [WIDTH-1:0] a;
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== 负例 ====================

#[test]
fn test_undeclared_in_param_default() {
    let src = "module m; parameter int N = undeclared_var; endmodule";
    let out = sema_check(src);
    assert!(out.has_undeclared());
}
