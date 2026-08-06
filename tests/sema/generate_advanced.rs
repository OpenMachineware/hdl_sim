//! 高级 generate 测试
//!
//! 覆盖：genvar 声明、名字块、内存内建（generate 展开属于 HIR 阶段）
//!
//! generate for / if / case 的展开在 HIR 阶段，sema 仅检查声明语法

use hdlsim::driver::sema_check;

// ── genvar 声明 ───────────────────────────────────────

#[test]
fn genvar_single() {
    let out = sema_check(
        r#"
module m;
    genvar i;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

#[test]
fn genvar_multiple() {
    let out = sema_check(
        r#"
module m;
    genvar i, j, k;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

// ── generate for（展开在 HIR，sema 仅保证不崩溃） ──────

#[test]
#[ignore = "sema gap: generate for 展开需要 HIR"]
fn generate_for_with_const_bound() {
    let out = sema_check(
        r#"
module m;
    genvar i;
    generate
        for (i = 0; i < 4; i = i + 1) begin : loop
            wire w;
            assign w = 1'b0;
        end
    endgenerate
endmodule
"#,
    );
    assert!(
        out.parse_errors().is_empty(),
        "parse errors: {:?}",
        out.parse_errors()
    );
}

#[test]
#[ignore = "sema gap: generate if 常量求值需要 HIR"]
fn generate_if_const() {
    let out = sema_check(
        r#"
module m;
    generate
        if (1) begin : a
            wire w;
            assign w = 1'b0;
        end
    endgenerate
endmodule
"#,
    );
    assert!(
        out.parse_errors().is_empty(),
        "parse errors: {:?}",
        out.parse_errors()
    );
}

#[test]
#[ignore = "sema gap: generate case 常量求值需要 HIR"]
fn generate_case_const() {
    let out = sema_check(
        r#"
module m;
    generate
        case (1)
            1: begin : b1
                wire w;
                assign w = 1'b0;
            end
            default: begin : bd
                wire w;
                assign w = 1'b1;
            end
        endcase
    endgenerate
endmodule
"#,
    );
    assert!(
        out.parse_errors().is_empty(),
        "parse errors: {:?}",
        out.parse_errors()
    );
}

// ── generate 有名字块 ─────────────────────────────────

#[test]
#[ignore = "sema gap: 名字块内层次路径属于 HIR"]
fn named_generate_block_hier() {
    let out = sema_check(
        r#"
module m;
    genvar i;
    generate
        for (i = 0; i < 2; i = i + 1) begin : gen
            wire w;
            assign w = 1'b0;
        end
    endgenerate
endmodule
"#,
    );
    assert!(
        out.parse_errors().is_empty(),
        "parse errors: {:?}",
        out.parse_errors()
    );
}
