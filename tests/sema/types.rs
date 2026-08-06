//! 类型：bit/logic/int/real/struct/union/enum/typedef/packed array

use hdlsim::driver::sema_check;

// ==================== 内置标量类型 ====================

#[test]
fn test_logic_scalar() {
    let src = "module m; logic a; endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_bit_scalar() {
    let src = "module m; bit a; endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_reg_scalar() {
    let src = "module m; reg a; endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== 向量类型 ====================

#[test]
fn test_logic_width() {
    let src = "module m; logic [7:0] a; endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_bit_width() {
    let src = "module m; bit [3:0] a; endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_logic_signed() {
    let src = "module m; logic signed [7:0] a; endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== 整数类型 ====================

#[test]
fn test_int_types() {
    let src = "module m; byte b; shortint s; int i; longint l; endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_integer_type() {
    let src = "module m; integer n; endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_time_type() {
    let src = "module m; time t; endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== 实数类型 ====================

#[test]
fn test_real_types() {
    let src = "module m; real r; shortreal sr; endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== 字符串类型 ====================

#[test]
fn test_string_type() {
    let src = "module m; string s; endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== 结构体 / 联合体 / 枚举 ====================

#[test]
fn test_struct_decl() {
    let src = r#"
    module m;
        struct { logic valid; logic [7:0] data; } my_struct;
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_packed_struct() {
    let src = r#"
    module m;
        struct packed { logic valid; logic [7:0] data; } my_struct;
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_union_decl() {
    let src = r#"
    module m;
        union { logic [7:0] a; logic [15:0] b; } my_union;
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_enum_decl() {
    let src = r#"
    module m;
        enum logic [1:0] { RED, GREEN, BLUE } color_t;
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_enum_with_values() {
    let src = r#"
    module m;
        enum logic [2:0] { A = 0, B = 1, C = 2 } e;
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== typedef ====================

#[test]
fn test_typedef_logic() {
    let src = r#"
    module m;
        typedef logic [7:0] byte_t;
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_typedef_struct() {
    let src = r#"
    module m;
        typedef struct { logic a; logic b; } pair_t;
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== 负例 ====================

#[test]
fn test_undeclared_type_var() {
    // 变量声明后使用未声明变量
    let src = "module m; logic a; assign a = undeclared_var; endmodule";
    let out = sema_check(src);
    assert!(out.has_undeclared());
}
