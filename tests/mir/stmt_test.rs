//! MIR 语句测试
//!
//! 测试 SystemVerilog 各种语句降级为 MIR 指令 + CFG 的正确性。

use hdlsim::driver::mir_check;
use hdlsim::mir::inst::*;

// ================================================================
// assign 赋值
// ================================================================

#[test]
fn stmt_blocking_assign() {
    let out = mir_check(
        "module m; logic [31:0] a, x;
         always_comb x = a;
         endmodule",
    );
    assert!(out.ok());
    let stores = out.count_insts(|i| matches!(i, MIRInst::Store { .. }));
    assert!(stores >= 1, "应有 Store");
}

#[test]
fn stmt_nonblocking_assign() {
    let out = mir_check(
        "module m; logic [31:0] a, x;
         always_ff @(posedge a) x <= a;
         endmodule",
    );
    // always_ff 可能需要实际的时钟端口
    assert!(out.ok());
}

#[test]
fn stmt_continuous_assign() {
    let out = mir_check(
        "module m; logic [31:0] a, x;
         assign x = a;
         endmodule",
    );
    assert!(out.ok());
}

#[test]
fn stmt_multi_assign() {
    let out = mir_check(
        "module m; logic [31:0] a, b, x, y;
         always_comb begin
             x = a;
             y = b;
         end
         endmodule",
    );
    assert!(out.ok());
    let stores = out.count_insts(|i| matches!(i, MIRInst::Store { .. }));
    assert!(stores >= 2, "两个 assign 应产生至少 2 个 Store, 实为 {}", stores);
}

// ================================================================
// if / else
// ================================================================

#[test]
fn stmt_if_then() {
    let out = mir_check(
        "module m; logic cond; logic [31:0] a, x;
         always_comb if (cond) x = a;
         endmodule",
    );
    assert!(out.ok());
    // 应有条件分支——至少有一个 GotoCond
    assert!(out.has_inst(|i| matches!(i, MIRInst::Branch { .. })));
}

#[test]
fn stmt_if_else() {
    let out = mir_check(
        "module m; logic cond; logic [31:0] a, b, x;
         always_comb if (cond) x = a; else x = b;
         endmodule",
    );
    assert!(out.ok());
    assert!(out.has_inst(|i| matches!(i, MIRInst::Branch { .. })));
}

#[test]
fn stmt_if_elseif() {
    let out = mir_check(
        "module m; logic [31:0] a, b, c, d, x;
         always_comb begin
             if (a)      x = b;
             else if (c) x = d;
         end
         endmodule",
    );
    assert!(out.ok());
    let gotos = out.count_insts(|i| matches!(i, MIRInst::Branch { .. }));
    assert!(gotos >= 1, "else if 应有条件跳转");
}

#[test]
fn stmt_if_nested() {
    let out = mir_check(
        "module m; logic [31:0] a, b, c, d, x, y;
         always_comb begin
             if (a) begin
                 x = b;
                 if (c) y = d;
             end
         end
         endmodule",
    );
    assert!(out.ok());
    // 嵌套 if 应该有多个 GotoCond
    let gotos = out.count_insts(|i| matches!(i, MIRInst::Branch { .. }));
    assert!(gotos >= 2, "嵌套 if 应有至少 2 个 GotoCond, 实为 {}", gotos);
}

// ================================================================
// case
// ================================================================

#[test]
fn stmt_case() {
    let out = mir_check(
        "module m; logic [1:0] sel; logic [31:0] a, b, c, x;
         always_comb case (sel)
             2'd0: x = a;
             2'd1: x = b;
             default: x = c;
         endcase
         endmodule",
    );
    assert!(out.ok());
    // case 可能降级为 Switch 或多 Branch
    assert!(
        out.has_inst(|i| matches!(
            i,
            MIRInst::Branch { .. } | MIRInst::Switch { .. }
        )),
        "case 应有分支指令"
    );
}

#[test]
fn stmt_case_no_default() {
    let out = mir_check(
        "module m; logic [1:0] sel; logic [31:0] a, b, x;
         always_comb case (sel)
             2'd0: x = a;
             2'd1: x = b;
         endcase
         endmodule",
    );
    assert!(out.ok());
    // case 可能降级为 Switch 或多 Branch
    assert!(
        out.has_inst(|i| matches!(
            i,
            MIRInst::Branch { .. } | MIRInst::Switch { .. }
        )),
        "case 应有分支指令"
    );
}

#[test]
fn stmt_casez() {
    let out = mir_check(
        "module m; logic [3:0] sel; logic [31:0] a, b, x;
         always_comb casez (sel)
             4'b???1: x = a;
             default: x = b;
         endcase
         endmodule",
    );
    assert!(out.ok());
}

// ================================================================
// loop
// ================================================================

#[test]
fn stmt_loop_for() {
    let out = mir_check(
        "module m;
         int i;
         always_comb begin
             for (i = 0; i < 10; i = i + 1) begin end
         end
         endmodule",
    );
    assert!(out.ok());
    // for 循环应有 GotoCond 用于循环条件判断
    assert!(out.has_inst(|i| matches!(i, MIRInst::Branch { .. })));
}

#[test]
fn stmt_loop_while() {
    let out = mir_check(
        "module m;
         logic cond;
         always_comb while (cond) begin end
         endmodule",
    );
    assert!(out.ok());
    assert!(out.has_inst(|i| matches!(i, MIRInst::Branch { .. })));
}

#[test]
fn stmt_loop_forever() {
    let out = mir_check(
        "module m;
         logic clk;
         always forever begin end
         endmodule",
    );
    assert!(out.ok());
    // forever 是无条件循环，应有 Goto
    assert!(out.has_inst(|i| matches!(i, MIRInst::Jump { .. })));
}

#[test]
fn stmt_loop_repeat() {
    let out = mir_check(
        "module m;
         logic [31:0] a, x;
         always_comb begin
             repeat (5) a = a + 1;
         end
         endmodule",
    );
    // repeat 可能被展开或不支持
    assert!(out.ok());
}

// ================================================================
// block begin...end
// ================================================================

#[test]
fn stmt_block() {
    let out = mir_check(
        "module m; logic [31:0] a, b, c, x, y;
         always_comb begin
             x = a;
             y = b + c;
         end
         endmodule",
    );
    assert!(out.ok());
    let stores = out.count_insts(|i| matches!(i, MIRInst::Store { .. }));
    let adds = out.count_insts(|i| {
        matches!(i, MIRInst::BinaryOp { op: MIRBinaryOp::Add, .. })
    });
    assert!(stores >= 2, "block 内两条语句应有 2 个 Store, 实为 {}", stores);
    assert!(adds >= 1, "b + c 应有 Add");
}

// ================================================================
// fork / join
// ================================================================

#[test]
fn stmt_fork_join() {
    let out = mir_check(
        "module m; logic [31:0] a, b, c, d, x, y;
         initial begin
             fork
                 x = a + b;
                 y = c + d;
             join
         end
         endmodule",
    );
    // fork/join 当前可能不完全支持，验证流水线不 crash 即可
    assert!(out.ok());
}

#[test]
fn stmt_fork_join_any() {
    let out = mir_check(
        "module m; logic [31:0] a, x;
         always_comb begin
             fork
                 x = a;
             join_any
         end
         endmodule",
    );
    assert!(out.ok());
}

#[test]
fn stmt_fork_join_none() {
    let out = mir_check(
        "module m; logic [31:0] a, x;
         always_comb begin
             fork
                 x = a;
             join_none
         end
         endmodule",
    );
    assert!(out.ok());
}

// ================================================================
// jump (break / continue / return)
// ================================================================

#[test]
fn stmt_break() {
    let out = mir_check(
        "module m;
         int i;
         always_comb begin
             for (i = 0; i < 10; i = i + 1) begin
                 if (i == 5) break;
             end
         end
         endmodule",
    );
    assert!(out.ok());
    assert!(out.has_inst(|i| matches!(i, MIRInst::Jump { .. })));
}

#[test]
fn stmt_continue() {
    let out = mir_check(
        "module m;
         int i;
         always_comb begin
             for (i = 0; i < 10; i = i + 1) begin
                 if (i == 5) continue;
             end
         end
         endmodule",
    );
    assert!(out.ok());
}

#[test]
fn stmt_return_in_func() {
    let out = mir_check(
        "module m;
         function logic [31:0] add(input logic [31:0] a, input logic [31:0] b);
             return a + b;
         endfunction
         endmodule",
    );
    // 函数体当前可能不独立降级为 MIR 函数
    assert!(out.ok());
}

// ================================================================
// 复杂控制流组合
// ================================================================

#[test]
fn stmt_if_in_loop() {
    let out = mir_check(
        "module m;
         logic [31:0] a, b, x, y;
         int i;
         always_comb begin
             for (i = 0; i < 10; i = i + 1) begin
                 if (a == b) x = a;
                 else y = b;
             end
         end
         endmodule",
    );
    assert!(out.ok());
    let gotoconds = out.count_insts(|i| matches!(i, MIRInst::Branch { .. }));
    assert!(
        gotoconds >= 2,
        "for + if 应有至少 2 个 GotoCond, 实为 {}",
        gotoconds
    );
}

#[test]
fn stmt_case_in_loop() {
    let out = mir_check(
        "module m;
         logic [1:0] sel;
         logic [31:0] a, b, x;
         int i;
         always_comb begin
             for (i = 0; i < 4; i = i + 1) begin
                 case (sel)
                     2'd0: x = a;
                     default: x = b;
                 endcase
             end
         end
         endmodule",
    );
    assert!(out.ok());
    assert!(out.has_inst(|i| matches!(i, MIRInst::Branch { .. })));
}

// ================================================================
// 边界情况
// ================================================================

#[test]
fn stmt_empty_block() {
    let out = mir_check(
        "module m; logic [31:0] x;
         always_comb begin end
         endmodule",
    );
    assert!(out.ok());
    // 空块应正常处理
}

#[test]
fn stmt_empty_if() {
    let out = mir_check(
        "module m; logic cond; logic [31:0] x;
         always_comb if (cond) begin end
         endmodule",
    );
    assert!(out.ok());
}

#[test]
fn stmt_single_if_no_beginend() {
    let out = mir_check(
        "module m; logic cond; logic [31:0] a, x;
         always_comb if (cond) x = a;
         endmodule",
    );
    assert!(out.ok());
    let stores = out.count_insts(|i| matches!(i, MIRInst::Store { .. }));
    // if 体无 begin/end 可能产生或多或少的 Store（取决于 PHI 是否引入）
    assert!(stores >= 1, "if 体内应有至少 1 个 Store");
}
