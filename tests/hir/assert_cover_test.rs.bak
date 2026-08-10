//! VHIR 断言与覆盖率测试：ImmediateAssert / Covergroup / Coverpoint / CoverCross

use hdlsim::driver::vhir_check;
use hdlsim::vhir::IRKind;

// ================================================================
// ImmediateAssert
// ================================================================

#[test]
fn immediate_assert_simple() {
    let out = vhir_check(
        r#"
module top;
    logic a;
    always_comb begin
        assert (a);
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let ia = out.find(|k| matches!(k, IRKind::ImmediateAssert { .. }));
    assert!(ia.is_some(), "找不到 ImmediateAssert");

    if let Some(aid) = ia {
        assert_eq!(
            out.vhir_pool.data_in_len(aid),
            1,
            "ImmediateAssert 应有 1 个 cond data_in"
        );
    }
}

#[test]
fn immediate_assert_with_else() {
    let out = vhir_check(
        r#"
module top;
    logic a;
    always_comb begin
        assert (a) else $error("fail");
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let ia = out.find(|k| matches!(k, IRKind::ImmediateAssert { .. }));
    assert!(ia.is_some(), "找不到 ImmediateAssert");

    if let Some(aid) = ia {
        // control_in: [then_branch?, else_branch?]
        assert!(
            out.vhir_pool.control_in_len(aid) >= 1,
            "ImmediateAssert with else 应有 control_in 分支"
        );
    }
}

// ================================================================
// Covergroup / Coverpoint
// ================================================================

#[test]
fn covergroup_basic() {
    let out = vhir_check(
        r#"
module top;
    logic [3:0] a;

    covergroup cg;
        cp_a: coverpoint a;
    endgroup
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let cg = out.find(|k| matches!(k, IRKind::Covergroup { .. }));
    assert!(cg.is_some(), "找不到 Covergroup 节点");
}

#[test]
fn covergroup_with_cross() {
    let out = vhir_check(
        r#"
module top;
    logic [3:0] a, b;

    covergroup cg;
        cp_a: coverpoint a;
        cp_b: coverpoint b;
        cr_ab: cross a, b;
    endgroup
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let cross = out.find(|k| matches!(k, IRKind::CoverCross { .. }));
    assert!(cross.is_some(), "找不到 CoverCross 节点");

    // CoverCross 应是 Covergroup 的子节点
    let cg = out.find(|k| matches!(k, IRKind::Covergroup { .. }));
    assert!(cg.is_some());
    if let Some(cgid) = cg {
        let has_cross = out.vhir_pool.data_in(cgid).iter().any(|&child| {
            matches!(out.vhir_pool.kind(child), IRKind::CoverCross { .. })
        });
        assert!(has_cross, "Covergroup 的 data_in 中应有 CoverCross");
    }
}

#[test]
#[ignore = "parser gap: assert property 语法不完全支持"]
fn concurrent_assert() {
    let out = vhir_check(
        r#"
module top;
    logic a, b;
    a_ok: assert property (@(posedge a) b);
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let ca = out.find(|k| matches!(k, IRKind::ConcurrentAssert { .. }));
    assert!(ca.is_some(), "找不到 ConcurrentAssert");
}

// ================================================================
// 综合场景
// ================================================================

#[test]
fn full_module_with_everything() {
    let out = vhir_check(
        r#"
module counter(
    input logic clk,
    input logic rst_n,
    output logic [7:0] count
);
    logic [7:0] next_count;
    logic overflow;

    assign overflow = (count == 8'hFF);

    always_ff @(posedge clk or negedge rst_n) begin
        if (!rst_n) begin
            count <= 0;
        end else begin
            count <= next_count;
        end
    end

    always_comb begin
        next_count = count + 1;
        assert (next_count != count) else $error("count stuck");
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    // 检查关键节点都存在
    assert!(out.find(|k| matches!(k, IRKind::Module { .. })).is_some());
    assert!(out.find(|k| matches!(k, IRKind::Port { .. })).is_some());
    assert!(out.find(|k| matches!(k, IRKind::Signal { .. })).is_some());
    assert!(out.find(|k| matches!(k, IRKind::Process { .. })).is_some());
    assert!(out.find(|k| matches!(k, IRKind::If { .. })).is_some());
    assert!(
        out.find(|k| matches!(k, IRKind::ImmediateAssert { .. })).is_some()
    );
    assert!(out.find(|k| matches!(k, IRKind::BinaryOp { .. })).is_some());

    // 验证节点总数合理性
    assert!(
        out.vhir_pool.num_nodes() > 15,
        "复杂模块应有 >15 个节点，实际 {}",
        out.vhir_pool.num_nodes()
    );
}
