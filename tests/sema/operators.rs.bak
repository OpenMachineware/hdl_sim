//! 运算符与表达式：位选/切片/concat/replicate/inside/dist
//! 以及各种二元/一元运算符覆盖

use hdlsim::driver::sema_check;

// ==================== 位选 / 切片 ====================

#[test]
fn test_bit_select_in_assign() {
    let src = r#"
    module m;
        logic [7:0] a;
        logic b;
        assign b = a[3];
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_slice_select_in_assign() {
    let src = r#"
    module m;
        logic [7:0] a;
        logic [3:0] b;
        assign b = a[7:4];
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_bit_select_assignment() {
    let src = r#"
    module m;
        logic [7:0] a;
        logic b;
        initial begin
            a[3] = b;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_slice_assignment() {
    let src = r#"
    module m;
        logic [7:0] a;
        logic [3:0] b;
        initial begin
            a[7:4] = b;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== 连接 / 复制 ====================

#[test]
fn test_concatenation() {
    let src = r#"
    module m;
        logic a, b;
        logic [1:0] y;
        assign y = {a, b};
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_concatenation_multi_width() {
    let src = r#"
    module m;
        logic [3:0] a, b;
        logic [7:0] y;
        assign y = {a, b};
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_replication() {
    let src = r#"
    module m;
        logic a;
        logic [3:0] y;
        assign y = {4{a}};
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_replication_with_literal() {
    let src = r#"
    module m;
        logic [7:0] y;
        assign y = {8{1'b1}};
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== inside / dist ====================

#[test]
fn test_inside_operator() {
    let src = r#"
    module m;
        logic [2:0] a;
        logic y;
        assign y = a inside {3'b000, 3'b001, 3'b010};
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
#[ignore = "dist 操作符仅在 constraint 上下文中合法，当前 parser 支持表达式内解析，但语句层级 `a dist {..}` 未作为语句入口；待 constraint solver 开启后启用"]
fn test_dist_operator() {
    let src = r#"
    module m;
        logic [2:0] a;
        initial begin
            a dist {3'b000 := 1, 3'b111 := 1};
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== 二元运算符全覆盖 ====================

#[test]
fn test_arithmetic_ops() {
    let src = r#"
    module m;
        logic [7:0] a, b, c;
        assign a = b + c;
        assign a = b - c;
        assign a = b * c;
        assign a = b / c;
        assign a = b % c;
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_shift_ops() {
    let src = r#"
    module m;
        logic [7:0] a, b;
        logic [2:0] c;
        assign a = b << c;
        assign a = b >> c;
        assign a = b <<< c;
        assign a = b >>> c;
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_relational_ops() {
    let src = r#"
    module m;
        logic [7:0] a, b;
        logic y;
        assign y = a < b;
        assign y = a > b;
        assign y = a <= b;
        assign y = a >= b;
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_equality_ops() {
    let src = r#"
    module m;
        logic [7:0] a, b;
        logic y;
        assign y = a == b;
        assign y = a != b;
        assign y = a === b;
        assign y = a !== b;
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_bitwise_ops() {
    let src = r#"
    module m;
        logic [7:0] a, b, c;
        assign a = b & c;
        assign a = b | c;
        assign a = b ^ c;
        assign a = ~b;
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_logical_ops() {
    let src = r#"
    module m;
        logic a, b, c;
        assign a = b && c;
        assign a = b || c;
        assign a = !b;
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_unary_ops() {
    let src = r#"
    module m;
        logic [7:0] a, b;
        logic c;
        assign a = -b;
        assign a = +b;
        assign a = ~b;
        assign c = !b;
        assign c = &b;
        assign c = |b;
        assign c = ^b;
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_conditional_op() {
    let src = r#"
    module m;
        logic cond;
        logic [7:0] a, b, c;
        assign a = cond ? b : c;
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== 负例 ====================

#[test]
fn test_bit_select_undeclared() {
    let src = r#"
    module m;
        logic b;
        assign b = a[3];
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.has_undeclared(), "expected undeclared `a`");
}

#[test]
fn test_concat_undeclared() {
    let src = r#"
    module m;
        logic [1:0] y;
        assign y = {a, b};
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.has_undeclared(), "expected undeclared in concat");
}
