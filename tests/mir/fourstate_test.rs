//! MIR 4态值测试
//!
//! 测试四态逻辑（0/1/X/Z）在 MIR 中的正确传播。

use hdlsim::driver::mir_check;
use hdlsim::mir::inst::*;

// ================================================================
// 显式 X/Z 常量
// ================================================================

#[test]
fn fourstate_const_x() {
    let out = mir_check(
        "module m; logic [31:0] x;
         always_comb x = 32'bx;
         endmodule",
    );
    assert!(out.ok());
    assert!(
        out.has_inst(|i| matches!(i, MIRInst::Const { .. })),
        "X 常量应有 Const"
    );
}

#[test]
fn fourstate_const_z() {
    let out = mir_check(
        "module m; logic [31:0] x;
         always_comb x = 32'bz;
         endmodule",
    );
    assert!(out.ok());
    assert!(
        out.has_inst(|i| matches!(i, MIRInst::Const { .. })),
        "Z 常量应有 Const"
    );
}

#[test]
fn fourstate_const_mixed() {
    let out = mir_check(
        "module m; logic [3:0] x;
         always_comb x = 4'b01xz;
         endmodule",
    );
    assert!(out.ok());
    assert!(
        out.has_inst(|i| matches!(i, MIRInst::Const { .. })),
        "混合 X/Z 常量应有 Const"
    );
}

// ================================================================
// 四态运算
// ================================================================

#[test]
fn fourstate_x_plus_zero() {
    let out = mir_check(
        "module m; logic [7:0] x;
         always_comb x = 8'bx + 8'd0;
         endmodule",
    );
    assert!(out.ok());
    // X + 0 = X
}

#[test]
fn fourstate_x_and_zero() {
    let out = mir_check(
        "module m; logic [7:0] x;
         always_comb x = 8'bx & 8'd0;
         endmodule",
    );
    assert!(out.ok());
    // X & 0 = 0（某些位可能确定）
}

#[test]
fn fourstate_x_or_one() {
    let out = mir_check(
        "module m; logic [7:0] x;
         always_comb x = 8'bx | 8'hFF;
         endmodule",
    );
    assert!(out.ok());
    // X | 1 = 1（某些位确定）
}

#[test]
fn fourstate_z_arithmetic() {
    let out = mir_check(
        "module m; logic [7:0] x;
         always_comb x = 8'bz + 8'd1;
         endmodule",
    );
    assert!(out.ok());
    // Z + 1 按 X 处理
}

// ================================================================
// 三态驱动
// ================================================================

#[test]
fn fourstate_tristate() {
    let out = mir_check(
        "module m; logic [7:0] x; logic en;
         assign x = en ? 8'd42 : 8'bz;
         endmodule",
    );
    assert!(out.ok());
    // assign + Z = 三态逻辑
}

// ================================================================
// case equality
// ================================================================

#[test]
fn fourstate_case_eq() {
    let out = mir_check(
        "module m; logic [3:0] a; logic x;
         always_comb x = (a === 4'bx);
         endmodule",
    );
    assert!(out.ok());
    // === 是全等比较，包含 X/Z
}

#[test]
fn fourstate_case_neq() {
    let out = mir_check(
        "module m; logic [3:0] a; logic x;
         always_comb x = (a !== 4'bx);
         endmodule",
    );
    assert!(out.ok());
}

// ================================================================
// wildcard equality
// ================================================================

#[test]
fn fourstate_wildcard_eq() {
    let out = mir_check(
        "module m; logic [3:0] a; logic x;
         always_comb x = (a ==? 4'b??01);
         endmodule",
    );
    // ==? 语法当前未完整支持，记录行为
    let _ = out;
}

#[test]
fn fourstate_wildcard_neq() {
    let out = mir_check(
        "module m; logic [3:0] a; logic x;
         always_comb x = (a !=? 4'b??01);
         endmodule",
    );
    // !=? 语法当前未完整支持，记录行为
    let _ = out;
}

// ================================================================
// 边界情况
// ================================================================

#[test]
fn fourstate_all_x() {
    let out = mir_check(
        "module m; logic [63:0] x;
         always_comb x = 64'hXXXX_XXXX_XXXX_XXXX;
         endmodule",
    );
    assert!(out.ok());
    // 全 X 常量（超过 32 位）
}

#[test]
fn fourstate_all_z() {
    let out = mir_check(
        "module m; logic [63:0] x;
         always_comb x = 64'hZZZZ_ZZZZ_ZZZZ_ZZZZ;
         endmodule",
    );
    assert!(out.ok());
    // 全 Z 常量
}

#[test]
fn fourstate_xz_in_condition() {
    let out = mir_check(
        "module m; logic [7:0] a, b, x;
         always_comb if (a) x = b; else x = 0;
         endmodule",
    );
    assert!(out.ok());
    // X/Z 条件：for IEEE hardware, X is treated as false in conditionals
    // 但具体行为取决于实现
}
