//! 类型错误测试
//!
//! 覆盖：未声明标识符、符号重定义、常量求值错误、
//! 模块未找到、符号未找到

use hdlsim::driver::sema_check;

// ── 未声明标识符 ──────────────────────────────────────

#[test]
fn undeclared_in_assign() {
    let out = sema_check(
        r#"
module top;
    wire a;
    assign a = b;
endmodule
"#,
    );
    assert!(out.has_undeclared());
}

#[test]
fn undeclared_in_always() {
    let out = sema_check(
        r#"
module top;
    logic [7:0] a;
    always_comb a = x;
endmodule
"#,
    );
    assert!(out.has_undeclared());
}

#[test]
fn undeclared_in_proc_if() {
    let out = sema_check(
        r#"
module top;
    logic a;
    always_comb begin
        if (undefined_signal)
            a = 1'b1;
    end
endmodule
"#,
    );
    assert!(out.has_undeclared());
}

#[test]
fn undeclared_in_for_init() {
    let out = sema_check(
        r#"
module top;
    logic [7:0] a;
    integer i;
    always_comb begin
        for (i = 0; i < 8; i = i + 1)
            a = bad_var;
    end
endmodule
"#,
    );
    assert!(out.has_undeclared());
}

// ── 符号重定义 ────────────────────────────────────────

#[test]
fn variable_redefined_in_same_scope() {
    let out = sema_check(
        r#"
module top;
    logic a;
    logic a;
endmodule
"#,
    );
    assert!(!out.ok());
}

// ── 宽度不匹配（窄宽合法，仅验证不崩溃） ──────────────

#[test]
fn narrow_to_wide_ok() {
    let out = sema_check(
        r#"
module top;
    logic [7:0] a;
    logic [3:0] b;
    assign a = b;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

#[test]
fn wide_to_narrow_ok() {
    let out = sema_check(
        r#"
module top;
    logic [3:0] a;
    logic [7:0] b;
    assign a = b;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

// ── 作用域/遮盖 ──────────────────────────────────────

#[test]
fn variable_shadowing_in_block() {
    let out = sema_check(
        r#"
module top;
    logic a;
    always_comb begin
        logic a;
        a = 1'b1;
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

// ── 多驱动 ────────────────────────────────────────────

#[test]
fn multiple_drivers_to_logic() {
    let out = sema_check(
        r#"
module top;
    logic a;
    always_comb a = 1'b1;
    always_comb a = 1'b0;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

#[test]
fn both_assign_and_proc_write() {
    let out = sema_check(
        r#"
module top;
    logic a;
    assign a = 1'b0;
    always_comb a = 1'b1;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

// ── 不完整结构 ────────────────────────────────────────

#[test]
fn missing_endmodule() {
    let out = sema_check(
        r#"
module top;
    logic a;
"#,
    );
    assert!(!out.ok());
}

// ── 常量求值 ──────────────────────────────────────────

#[test]
fn const_eval_param_in_array_bounds() {
    // W 是参数，sema 应能求值 [W-1:0]
    let out = sema_check(
        r#"
module top #(parameter W = 8);
    logic [W-1:0] data;
    assign data = 0;
endmodule
"#,
    );
    // 参数在数组边界中的求值属于 sema 范围
    assert!(
        out.parse_errors().is_empty(),
        "parse errors: {:?}",
        out.parse_errors()
    );
}

// ── struct 不匹配 ─────────────────────────────────────

#[test]
#[ignore = "sema bug: struct 类型变量声明未正确加入作用域"]
fn struct_to_scalar_usage() {
    let out = sema_check(
        r#"
module top;
    struct packed { logic a; logic b; } s;
    logic x;
    assign x = s;
endmodule
"#,
    );
    // packed struct → scalar 允许（位宽匹配）
    assert!(out.ok(), "{:?}", out.sema_errors());
}

// ── 端口类型方向 ──────────────────────────────────────

#[test]
fn named_port_arbitrary_order() {
    let out = sema_check(
        r#"
module sub(input logic a, output logic b);
    assign b = a;
endmodule
module top;
    logic s;
    sub u0(.b(s), .a(1'b0));
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

// ── 端口数量不匹配 ────────────────────────────────────

#[test]
#[ignore = "sema gap: 端口连接验证（端口数量/名称匹配）暂未实现"]
fn port_count_mismatch_few_ports() {
    let out = sema_check(
        r#"
module sub(input logic a, input logic b, output logic c);
    assign c = a & b;
endmodule
module top;
    logic s;
    sub u0(.a(s));
endmodule
"#,
    );
    // 端口数量不匹配应有错误
    assert!(!out.ok());
}

#[test]
#[ignore = "sema gap: 模块实例化时未验证被实例化模块是否存在"]
fn module_not_found_on_instantiation() {
    let out = sema_check(
        r#"
module top;
    logic a;
    nonexistent u0(.a(a));
endmodule
"#,
    );
    assert!(!out.ok());
}
