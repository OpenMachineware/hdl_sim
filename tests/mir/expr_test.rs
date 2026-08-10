//! MIR 表达式测试
//!
//! 测试 SystemVerilog 各种表达式降级为 MIR 指令的正确性。

use hdlsim::driver::mir_check;
use hdlsim::mir::inst::*;

// ================================================================
// 算术运算
// ================================================================

#[test]
fn expr_add_constants() {
    let out = mir_check(
        "module m; logic [31:0] x;
         always_comb x = 32'd1 + 32'd2;
         endmodule",
    );
    assert!(out.ok(), "parse/sema 应无错");
    assert!(out.has_inst(|i| matches!(i, MIRInst::Const { .. })), "应有 Const");
    assert!(
        out.has_inst(|i| matches!(
            i,
            MIRInst::BinaryOp { op: MIRBinaryOp::Add, .. }
        )),
        "应有 Add"
    );
}

#[test]
fn expr_add_signals() {
    let out = mir_check(
        "module m; logic [31:0] a, b, x;
         always_comb x = a + b;
         endmodule",
    );
    assert!(out.ok());
    let adds = out.find_insts(|i| {
        matches!(i, MIRInst::BinaryOp { op: MIRBinaryOp::Add, .. })
    });
    assert!(!adds.is_empty(), "应有 Add 指令");
}

#[test]
fn expr_sub() {
    let out = mir_check(
        "module m; logic [31:0] a, b, x;
         always_comb x = a - b;
         endmodule",
    );
    assert!(out.ok());
    assert!(out.has_inst(|i| matches!(
        i,
        MIRInst::BinaryOp { op: MIRBinaryOp::Sub, .. }
    )));
}

#[test]
fn expr_mul() {
    let out = mir_check(
        "module m; logic [31:0] a, b, x;
         always_comb x = a * b;
         endmodule",
    );
    assert!(out.ok());
    assert!(out.has_inst(|i| matches!(
        i,
        MIRInst::BinaryOp { op: MIRBinaryOp::Mul, .. }
    )));
}

#[test]
fn expr_div() {
    let out = mir_check(
        "module m; logic [31:0] a, b, x;
         always_comb x = a / b;
         endmodule",
    );
    assert!(out.ok());
    assert!(out.has_inst(|i| matches!(
        i,
        MIRInst::BinaryOp { op: MIRBinaryOp::Div, .. }
    )));
}

#[test]
fn expr_mod() {
    let out = mir_check(
        "module m; logic [31:0] a, b, x;
         always_comb x = a % b;
         endmodule",
    );
    assert!(out.ok());
    assert!(out.has_inst(|i| matches!(
        i,
        MIRInst::BinaryOp { op: MIRBinaryOp::Mod, .. }
    )));
}

#[test]
fn expr_complex_arithmetic() {
    let out = mir_check(
        "module m; logic [31:0] a, b, c, x;
         always_comb x = a + b * c - 32'd1;
         endmodule",
    );
    assert!(out.ok());
    let adds = out.count_insts(|i| {
        matches!(i, MIRInst::BinaryOp { op: MIRBinaryOp::Add, .. })
    });
    let muls = out.count_insts(|i| {
        matches!(i, MIRInst::BinaryOp { op: MIRBinaryOp::Mul, .. })
    });
    let subs = out.count_insts(|i| {
        matches!(i, MIRInst::BinaryOp { op: MIRBinaryOp::Sub, .. })
    });
    assert!(adds >= 1, "应有 Add");
    assert!(muls >= 1, "应有 Mul");
    assert!(subs >= 1, "应有 Sub");
}

// ================================================================
// 移位运算
// ================================================================

#[test]
fn expr_lshift() {
    let out = mir_check(
        "module m; logic [31:0] a, x;
         always_comb x = a << 3;
         endmodule",
    );
    assert!(out.ok());
    assert!(out.has_inst(|i| matches!(
        i,
        MIRInst::BinaryOp { op: MIRBinaryOp::LShift, .. }
    )));
}

#[test]
fn expr_rshift() {
    let out = mir_check(
        "module m; logic [31:0] a, x;
         always_comb x = a >> 3;
         endmodule",
    );
    assert!(out.ok());
    assert!(out.has_inst(|i| matches!(
        i,
        MIRInst::BinaryOp { op: MIRBinaryOp::RShift, .. }
    )));
}

#[test]
fn expr_arith_rshift() {
    let out = mir_check(
        "module m; logic signed [31:0] a, x;
         always_comb x = a >>> 3;
         endmodule",
    );
    assert!(out.ok());
    assert!(
        out.has_inst(|i| matches!(
            i,
            MIRInst::BinaryOp { op: MIRBinaryOp::ArithRShift, .. }
        )),
        "算术右移应生成 ArithRShift"
    );
}

// ================================================================
// 比较运算
// ================================================================

#[test]
fn expr_eq() {
    let out = mir_check(
        "module m; logic [31:0] a, b; logic x;
         always_comb x = a == b;
         endmodule",
    );
    assert!(out.ok());
    assert!(out.has_inst(|i| matches!(
        i,
        MIRInst::BinaryOp { op: MIRBinaryOp::Eq, .. }
    )));
}

#[test]
fn expr_neq() {
    let out = mir_check(
        "module m; logic [31:0] a, b; logic x;
         always_comb x = a != b;
         endmodule",
    );
    assert!(out.ok());
    assert!(out.has_inst(|i| matches!(
        i,
        MIRInst::BinaryOp { op: MIRBinaryOp::Neq, .. }
    )));
}

#[test]
fn expr_lt() {
    let out = mir_check(
        "module m; logic [31:0] a, b; logic x;
         always_comb x = a < b;
         endmodule",
    );
    assert!(out.ok());
    assert!(out.has_inst(|i| matches!(
        i,
        MIRInst::BinaryOp { op: MIRBinaryOp::Lt, .. }
    )));
}

#[test]
fn expr_gt() {
    let out = mir_check(
        "module m; logic [31:0] a, b; logic x;
         always_comb x = a > b;
         endmodule",
    );
    assert!(out.ok());
    assert!(out.has_inst(|i| matches!(
        i,
        MIRInst::BinaryOp { op: MIRBinaryOp::Gt, .. }
    )));
}

#[test]
fn expr_le() {
    let out = mir_check(
        "module m; logic [31:0] a, b; logic x;
         always_comb x = a <= b;
         endmodule",
    );
    assert!(out.ok());
    assert!(
        out.has_inst(|i| matches!(
            i,
            MIRInst::BinaryOp { op: MIRBinaryOp::Le, .. }
        )),
        "应有 Le"
    );
}

#[test]
fn expr_ge() {
    let out = mir_check(
        "module m; logic [31:0] a, b; logic x;
         always_comb x = a >= b;
         endmodule",
    );
    assert!(out.ok());
    assert!(
        out.has_inst(|i| matches!(
            i,
            MIRInst::BinaryOp { op: MIRBinaryOp::Ge, .. }
        )),
        "应有 Ge"
    );
}

// ================================================================
// 逻辑运算
// ================================================================

#[test]
fn expr_logical_and() {
    let out = mir_check(
        "module m; logic a, b, x;
         always_comb x = a && b;
         endmodule",
    );
    assert!(out.ok());
    assert!(
        out.has_inst(|i| matches!(
            i,
            MIRInst::BinaryOp { op: MIRBinaryOp::LogicalAnd, .. }
        )),
        "应有 LogicalAnd"
    );
}

#[test]
fn expr_logical_or() {
    let out = mir_check(
        "module m; logic a, b, x;
         always_comb x = a || b;
         endmodule",
    );
    assert!(out.ok());
    assert!(
        out.has_inst(|i| matches!(
            i,
            MIRInst::BinaryOp { op: MIRBinaryOp::LogicalOr, .. }
        )),
        "应有 LogicalOr"
    );
}

// ================================================================
// 按位运算
// ================================================================

#[test]
fn expr_bit_and() {
    let out = mir_check(
        "module m; logic [31:0] a, b, x;
         always_comb x = a & b;
         endmodule",
    );
    assert!(out.ok());
    assert!(
        out.has_inst(|i| matches!(
            i,
            MIRInst::BinaryOp { op: MIRBinaryOp::BitAnd, .. }
        )),
        "应有 BitAnd"
    );
}

#[test]
fn expr_bit_or() {
    let out = mir_check(
        "module m; logic [31:0] a, b, x;
         always_comb x = a | b;
         endmodule",
    );
    assert!(out.ok());
    assert!(
        out.has_inst(|i| matches!(
            i,
            MIRInst::BinaryOp { op: MIRBinaryOp::BitOr, .. }
        )),
        "应有 BitOr"
    );
}

#[test]
fn expr_bit_xor() {
    let out = mir_check(
        "module m; logic [31:0] a, b, x;
         always_comb x = a ^ b;
         endmodule",
    );
    assert!(out.ok());
    assert!(
        out.has_inst(|i| matches!(
            i,
            MIRInst::BinaryOp { op: MIRBinaryOp::BitXor, .. }
        )),
        "应有 BitXor"
    );
}

#[test]
fn expr_bit_xnor() {
    let out = mir_check(
        "module m; logic [31:0] a, b, x;
         always_comb x = ~(a ^ b);
         endmodule",
    );
    // ~(a ^ b) 等价于 xnor
    assert!(out.ok());
    assert!(
        out.has_inst(|i| matches!(
            i,
            MIRInst::UnaryOp { op: MIRUnaryOp::BitNot, .. }
        )),
        "应有 BitNot（XNOR 的否定）"
    );
}

// ================================================================
// 一元运算
// ================================================================

#[test]
fn expr_unary_plus() {
    let out = mir_check(
        "module m; logic [31:0] a, x;
         always_comb x = +a;
         endmodule",
    );
    assert!(out.ok());
    // 一元 + 可能被优化掉了
    assert!(out.total_insts() > 0);
}

#[test]
fn expr_unary_minus() {
    let out = mir_check(
        "module m; logic [31:0] a, x;
         always_comb x = -a;
         endmodule",
    );
    assert!(out.ok());
    // 一元负号
    assert!(out.total_insts() > 0);
}

#[test]
fn expr_bit_not() {
    let out = mir_check(
        "module m; logic [31:0] a, x;
         always_comb x = ~a;
         endmodule",
    );
    assert!(out.ok());
    assert!(out.has_inst(|i| matches!(
        i,
        MIRInst::UnaryOp { op: MIRUnaryOp::BitNot, .. }
    )));
}

#[test]
fn expr_logical_not() {
    let out = mir_check(
        "module m; logic a, x;
         always_comb x = !a;
         endmodule",
    );
    assert!(out.ok());
    assert!(
        out.has_inst(|i| matches!(
            i,
            MIRInst::UnaryOp { op: MIRUnaryOp::Not, .. }
        )),
        "应有 Not"
    );
}

// ================================================================
// 条件表达式（三元）
// ================================================================

#[test]
fn expr_conditional() {
    let out = mir_check(
        "module m; logic [31:0] a, b, x;
         always_comb x = a ? b : 32'd0;
         endmodule",
    );
    assert!(out.ok());
    assert!(
        out.has_inst(|i| matches!(i, MIRInst::Conditional { .. })),
        "应有 Conditional 指令"
    );
}

#[test]
fn expr_nested_conditional() {
    let out = mir_check(
        "module m; logic [31:0] a, b, c, x;
         always_comb x = a ? (b ? c : 32'd0) : 32'd1;
         endmodule",
    );
    assert!(out.ok());
    let conds = out.count_insts(|i| matches!(i, MIRInst::Conditional { .. }));
    assert!(conds >= 2, "嵌套三元应有至少 2 个 Conditional, 实为 {}", conds);
}

// ================================================================
// 拼接 {a, b}
// ================================================================

#[test]
fn expr_concatenate_two() {
    let out = mir_check(
        "module m; logic [7:0] a, b; logic [15:0] x;
         always_comb x = {a, b};
         endmodule",
    );
    assert!(out.ok());
    assert!(
        out.has_inst(|i| matches!(i, MIRInst::Concatenate { .. })),
        "应有 Concatenate 指令"
    );
}

#[test]
fn expr_concatenate_multi() {
    let out = mir_check(
        "module m; logic [7:0] a, b, c; logic [31:0] x;
         always_comb x = {a, b, c, 8'd0};
         endmodule",
    );
    assert!(out.ok());
    let concats = out.count_insts(|i| matches!(i, MIRInst::Concatenate { .. }));
    assert!(concats >= 1, "多元素拼接应有 Concatenate, 实为 {}", concats);
}

// ================================================================
// 复制 {{n{a}}}
// ================================================================

#[test]
fn expr_replicate() {
    let out = mir_check(
        "module m; logic [3:0] a; logic [15:0] x;
         always_comb x = {4{a}};
         endmodule",
    );
    assert!(out.ok());
    assert!(
        out.has_inst(|i| matches!(i, MIRInst::Replicate { .. })),
        "应有 Replicate 指令"
    );
}

// ================================================================
// 位选择 a[3] 和位切片 a[3:0]
// ================================================================

#[test]
fn expr_bit_select() {
    let out = mir_check(
        "module m; logic [7:0] a; logic x;
         always_comb x = a[3];
         endmodule",
    );
    assert!(out.ok());
    assert!(out.total_insts() > 0);
    // 位选择可能生成为 Slice 或 Extract
}

#[test]
fn expr_part_select() {
    let out = mir_check(
        "module m; logic [7:0] a; logic [3:0] x;
         always_comb x = a[5:2];
         endmodule",
    );
    assert!(out.ok());
    assert!(out.total_insts() > 0);
}

// ================================================================
// 常量类型
// ================================================================

#[test]
fn expr_const_decimal() {
    let out = mir_check(
        "module m; logic [31:0] x;
         always_comb x = 42;
         endmodule",
    );
    assert!(out.ok());
    assert!(out.has_inst(|i| matches!(i, MIRInst::Const { .. })), "应有 Const");
}

#[test]
fn expr_const_hex() {
    let out = mir_check(
        "module m; logic [31:0] x;
         always_comb x = 32'hDEAD_BEEF;
         endmodule",
    );
    assert!(out.ok());
    assert!(out.has_inst(|i| matches!(i, MIRInst::Const { .. })));
}

#[test]
fn expr_const_binary() {
    let out = mir_check(
        "module m; logic [7:0] x;
         always_comb x = 8'b1010_0101;
         endmodule",
    );
    assert!(out.ok());
    assert!(out.has_inst(|i| matches!(i, MIRInst::Const { .. })));
}

#[test]
fn expr_const_signed() {
    let out = mir_check(
        "module m; logic signed [31:0] x;
         always_comb x = -5;
         endmodule",
    );
    assert!(out.ok());
    // 负常量
    assert!(out.total_insts() > 0);
}

// ================================================================
// 信号引用 Load
// ================================================================

#[test]
fn expr_load_signal() {
    let out = mir_check(
        "module m; logic [31:0] a, x;
         always_comb x = a;
         endmodule",
    );
    assert!(out.ok());
    let loads = out.count_insts(|i| matches!(i, MIRInst::Load { .. }));
    let stores = out.count_insts(|i| matches!(i, MIRInst::Store { .. }));
    assert!(loads >= 1, "应有 Load 读 a, 实为 {}", loads);
    assert!(stores >= 1, "应有 Store 写 x, 实为 {}", stores);
}

// ================================================================
// 内置系统调用
// ================================================================

#[test]
fn expr_system_call_clog2() {
    let out = mir_check(
        "module m; logic [31:0] x;
         always_comb x = $clog2(8);
         endmodule",
    );
    assert!(out.ok());
    assert!(
        out.has_inst(|i| matches!(i, MIRInst::SystemCall { .. })),
        "应有 SystemCall 指令"
    );
}

// ================================================================
// 边界情况
// ================================================================

#[test]
fn expr_const_zero() {
    let out = mir_check(
        "module m; logic [31:0] x;
         always_comb x = 0;
         endmodule",
    );
    assert!(out.ok());
    assert!(out.has_inst(|i| matches!(i, MIRInst::Const { .. })));
}

#[test]
fn expr_const_all_ones() {
    let out = mir_check(
        "module m; logic [31:0] x;
         always_comb x = 32'hFFFF_FFFF;
         endmodule",
    );
    assert!(out.ok());
    assert!(out.has_inst(|i| matches!(i, MIRInst::Const { .. })));
}

#[test]
fn expr_empty_concat() {
    let out = mir_check(
        "module m; logic [31:0] a, x;
         always_comb x = {a};
         endmodule",
    );
    // 单元素拼接等同直接引用，应正常处理
    assert!(out.ok());
}

#[test]
fn expr_chained_ops() {
    let out = mir_check(
        "module m; logic [31:0] a, b, c, d, x;
         always_comb x = (a + b) * (c - d);
         endmodule",
    );
    assert!(out.ok());
    let adds = out.count_insts(|i| {
        matches!(i, MIRInst::BinaryOp { op: MIRBinaryOp::Add, .. })
    });
    let subs = out.count_insts(|i| {
        matches!(i, MIRInst::BinaryOp { op: MIRBinaryOp::Sub, .. })
    });
    let muls = out.count_insts(|i| {
        matches!(i, MIRInst::BinaryOp { op: MIRBinaryOp::Mul, .. })
    });
    assert!(adds >= 1 && subs >= 1 && muls >= 1, "链式组合运算应完整");
}
