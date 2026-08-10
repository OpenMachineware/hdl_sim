//! VHIR 语句测试：Assign / If / Case / Loop / Block / Delay / EventControl

use hdlsim::driver::vhir_check;
use hdlsim::vhir::{AssignKind, IRKind, LoopKind};

// ================================================================
// Assign
// ================================================================

#[test]
fn blocking_assign() {
    let out = vhir_check(
        r#"
module top;
    logic a;
    always_comb begin
        a = 1'b1;
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let a = out.find(|k| {
        matches!(k, IRKind::Assign { kind: AssignKind::Blocking, .. })
    });
    assert!(a.is_some(), "找不到 Blocking Assign");
}

#[test]
#[ignore = "parser gap: parse_expression 贪心消费 <= 为比较运算符，stmt 层永远不会解析 NonblockingAssign"]
fn nonblocking_assign() {
    let out = vhir_check(
        r#"
module top;
    logic a, b;
    always @(posedge a) begin
        b <= a;
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let a = out.find(|k| {
        matches!(k, IRKind::Assign { kind: AssignKind::NonBlocking, .. })
    });
    assert!(a.is_some(), "找不到 NonBlocking Assign");
}

#[test]
fn continuous_assign() {
    let out = vhir_check("module top; logic a, b; assign a = b; endmodule");
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    // 顶层 assign → ContinuousAssign 或 Assign::Continuous
    let a = out.find(|k| {
        matches!(
            k,
            IRKind::ContinuousAssign { .. }
                | IRKind::Assign { kind: AssignKind::Continuous, .. }
        )
    });
    assert!(a.is_some(), "找不到 continuous assign 节点");
}

// ================================================================
// If / Case
// ================================================================

#[test]
fn if_stmt() {
    let out = vhir_check(
        r#"
module top;
    logic a, b, c;
    always_comb begin
        if (a)
            b = 1;
        else
            c = 0;
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let ifn = out.find(|k| matches!(k, IRKind::If { .. }));
    assert!(ifn.is_some(), "找不到 If 节点");

    if let Some(iid) = ifn {
        assert_eq!(
            out.vhir_pool.data_in_len(iid),
            3,
            "If with else 应有 3 个 data_in（cond, then, else）"
        );
    }
}

#[test]
fn case_stmt() {
    let out = vhir_check(
        r#"
module top;
    logic [1:0] sel;
    logic a;
    always_comb begin
        case (sel)
            2'b00: a = 0;
            2'b01: a = 1;
            default: a = 0;
        endcase
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let c = out.find(|k| matches!(k, IRKind::Case { .. }));
    assert!(c.is_some(), "找不到 Case 节点");
    if let Some(cid) = c {
        // data_in: [expr, item0, item1, ..., default?]
        // 至少 4 个：expr + 2 items + default
        assert!(
            out.vhir_pool.data_in_len(cid) >= 4,
            "Case 应有 expr + case items"
        );
    }
}

// ================================================================
// Loop
// ================================================================

#[test]
fn for_loop() {
    let out = vhir_check(
        r#"
module top;
    integer i;
    logic [7:0] a;
    always_comb begin
        for (i = 0; i < 8; i = i + 1)
            a[i] = 0;
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let lp =
        out.find(|k| matches!(k, IRKind::Loop { kind: LoopKind::For, .. }));
    assert!(lp.is_some(), "找不到 For Loop 节点");
    if let Some(lid) = lp {
        assert_eq!(
            out.vhir_pool.data_in_len(lid),
            4,
            "For Loop 应有 init/cond/step/body"
        );
    }
}

#[test]
fn while_loop() {
    let out = vhir_check(
        r#"
module top;
    logic flag;
    always_ff @(posedge flag) begin
        while (flag) begin
            flag <= 0;
        end
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let lp =
        out.find(|k| matches!(k, IRKind::Loop { kind: LoopKind::While, .. }));
    assert!(lp.is_some(), "找不到 While Loop");
}

#[test]
fn repeat_loop() {
    let out = vhir_check(
        r#"
module top;
    integer i;
    logic [7:0] a;
    always_comb begin
        repeat (8) begin
            i = i + 1;
        end
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let lp =
        out.find(|k| matches!(k, IRKind::Loop { kind: LoopKind::Repeat, .. }));
    assert!(lp.is_some(), "找不到 Repeat Loop");
}

#[test]
#[ignore = "parser gap: forever 关键字暂未实现"]
fn forever_loop() {
    let out = vhir_check(
        r#"
module top;
    logic clk;
    always begin
        forever #5 clk = ~clk;
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let lp =
        out.find(|k| matches!(k, IRKind::Loop { kind: LoopKind::Forever, .. }));
    assert!(lp.is_some(), "找不到 Forever Loop");
}

// ================================================================
// Block
// ================================================================

#[test]
fn begin_end_block() {
    let out = vhir_check(
        r#"
module top;
    logic a, b;
    always_comb begin
        a = 1;
        b = 0;
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let blk = out.find(|k| matches!(k, IRKind::Block));
    assert!(blk.is_some(), "找不到 Block 节点");

    if let Some(bid) = blk {
        // Block 中应有 2 条语句
        assert_eq!(
            out.vhir_pool.control_in_len(bid),
            2,
            "Block 应有 2 条 control_in 子语句"
        );
    }
}

// ================================================================
// Delay
// ================================================================

#[test]
fn delay_statement() {
    let out = vhir_check(
        r#"
module top;
    logic a;
    initial begin
        #5 a = 1;
        #10 a = 0;
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let delays: Vec<_> = out.find_all(|k| matches!(k, IRKind::Delay { .. }));
    assert_eq!(delays.len(), 2, "应有 2 个 Delay 节点");

    // 检查 delay 值
    for &did in &delays {
        if let IRKind::Delay { amount } = out.vhir_pool.kind(did) {
            assert!(
                matches!(amount, hdlsim::vhir::ConstValue::Int(v) if *v == 5 || *v == 10),
                "delay amount 应为 5 或 10, got {:?}",
                amount
            );
        }
    }
}

// ================================================================
// EventControl
// ================================================================

#[test]
fn event_control_posedge() {
    let out = vhir_check(
        r#"
module top;
    logic clk;
    always @(posedge clk) begin
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let ev = out.find(|k| matches!(k, IRKind::EventControl { .. }));
    assert!(ev.is_some(), "找不到 EventControl");
}

#[test]
fn event_control_negedge() {
    let out = vhir_check(
        r#"
module top;
    logic rst_n;
    always @(negedge rst_n) begin
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let ev = out.find(|k| matches!(k, IRKind::EventControl { .. }));
    assert!(ev.is_some(), "找不到 EventControl");
}
