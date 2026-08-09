//! VHIR 表达式测试：Const / Ref / BinaryOp / UnaryOp / Call / Conditional / Concatenate 等

use hdlsim::driver::vhir_check;
use hdlsim::vhir::{BinaryOpKind, ConstValue, IRKind, UnaryOpKind};

// ================================================================
// Const / Ref
// ================================================================

#[test]
fn const_int() {
    let out = vhir_check("module top; logic a; assign a = 1; endmodule");
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let c = out.find(|k| matches!(k, IRKind::Const { .. }));
    assert!(c.is_some(), "找不到 Const 节点");

    if let Some(cid) = c {
        if let IRKind::Const { value, .. } = out.vhir_pool.kind(cid) {
            assert!(matches!(value, ConstValue::Int(_)));
        }
    }
}

#[test]
fn const_string() {
    let out =
        vhir_check(r#"module top; string s; initial s = "hello"; endmodule"#);
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());
    let c = out.find(|k| matches!(k, IRKind::Const { .. }));
    assert!(c.is_some(), "找不到 Const 节点");
}

#[test]
fn ref_signal() {
    let out = vhir_check("module top; logic a, b; assign a = b; endmodule");
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    // assign a = b: lhs 和 rhs 都是 Ref
    let refs: Vec<_> = out.find_all(|k| matches!(k, IRKind::Ref { .. }));
    assert_eq!(refs.len(), 2, "expected 2 Ref nodes (a and b)");
}

// ================================================================
// BinaryOp
// ================================================================

#[test]
fn binary_add() {
    let out = vhir_check(
        "module top; logic [7:0] a, b, c; assign c = a + b; endmodule",
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let bop = out
        .find(|k| matches!(k, IRKind::BinaryOp { op: BinaryOpKind::Add, .. }));
    assert!(bop.is_some(), "找不到 Add 节点");

    if let Some(bid) = bop {
        assert_eq!(
            out.vhir_pool.data_in_len(bid),
            2,
            "BinaryOp 应有 2 个 data_in"
        );
    }
}

#[test]
fn binary_sub_mul_div() {
    let out = vhir_check(
        "module top; logic [7:0] a, b, c; assign c = a - b + a * b; endmodule",
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let sub = out
        .find(|k| matches!(k, IRKind::BinaryOp { op: BinaryOpKind::Sub, .. }));
    assert!(sub.is_some(), "找不到 Sub 节点");

    let mul = out
        .find(|k| matches!(k, IRKind::BinaryOp { op: BinaryOpKind::Mul, .. }));
    assert!(mul.is_some(), "找不到 Mul 节点");
}

#[test]
fn binary_logical() {
    let out =
        vhir_check("module top; logic a, b, c; assign c = a && b; endmodule");
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let land = out.find(|k| {
        matches!(k, IRKind::BinaryOp { op: BinaryOpKind::LogicalAnd, .. })
    });
    assert!(land.is_some(), "找不到 LogicalAnd 节点");
}

#[test]
fn binary_bitwise() {
    let out = vhir_check(
        "module top; logic [7:0] a, b, c; assign c = a & b | a ^ b; endmodule",
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let and = out.find(|k| {
        matches!(k, IRKind::BinaryOp { op: BinaryOpKind::BitAnd, .. })
    });
    assert!(and.is_some(), "找不到 BitAnd");

    let or = out.find(|k| {
        matches!(k, IRKind::BinaryOp { op: BinaryOpKind::BitOr, .. })
    });
    assert!(or.is_some(), "找不到 BitOr");

    let xor = out.find(|k| {
        matches!(k, IRKind::BinaryOp { op: BinaryOpKind::BitXor, .. })
    });
    assert!(xor.is_some(), "找不到 BitXor");
}

#[test]
fn binary_compare() {
    let out =
        vhir_check("module top; logic a, b, c; assign c = a == b; endmodule");
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let eq = out
        .find(|k| matches!(k, IRKind::BinaryOp { op: BinaryOpKind::Eq, .. }));
    assert!(eq.is_some(), "找不到 Eq 节点");
}

// ================================================================
// UnaryOp
// ================================================================

#[test]
fn unary_not() {
    let out = vhir_check("module top; logic a, b; assign b = !a; endmodule");
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let un = out.find(|k| {
        matches!(k, IRKind::UnaryOp { op: UnaryOpKind::LogicalNot, .. })
    });
    assert!(un.is_some(), "找不到 LogicalNot");

    if let Some(uid) = un {
        assert_eq!(
            out.vhir_pool.data_in_len(uid),
            1,
            "UnaryOp 应有 1 个 data_in"
        );
    }
}

#[test]
fn unary_bitwise_not() {
    let out =
        vhir_check("module top; logic [7:0] a, b; assign b = ~a; endmodule");
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let un = out
        .find(|k| matches!(k, IRKind::UnaryOp { op: UnaryOpKind::BitNot, .. }));
    assert!(un.is_some(), "找不到 BitwiseNot");
}

// ================================================================
// Conditional
// ================================================================

#[test]
fn conditional_ternary() {
    let out = vhir_check(
        "module top; logic a, b, c, d; assign d = a ? b : c; endmodule",
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let cond = out.find(|k| matches!(k, IRKind::Conditional { .. }));
    assert!(cond.is_some(), "找不到 Conditional 节点");

    if let Some(cid) = cond {
        assert_eq!(
            out.vhir_pool.data_in_len(cid),
            3,
            "Conditional 应有 3 个 data_in（cond, true_val, false_val）"
        );
    }
}

// ================================================================
// Concatenate / Replicate / Slice / Index
// ================================================================

#[test]
fn concatenate() {
    let out = vhir_check(
        "module top; logic [3:0] a, b; logic [7:0] c; assign c = {a, b}; endmodule",
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let cat = out.find(|k| matches!(k, IRKind::Concatenate { .. }));
    assert!(cat.is_some(), "找不到 Concatenate");
    if let Some(cid) = cat {
        assert_eq!(
            out.vhir_pool.data_in_len(cid),
            2,
            "Concatenate 应有 2 个元素"
        );
    }
}

#[test]
fn replicate() {
    let out = vhir_check(
        "module top; logic [3:0] a; logic [7:0] b; assign b = {2{a}}; endmodule",
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let rep = out.find(|k| matches!(k, IRKind::Replicate { .. }));
    assert!(rep.is_some(), "找不到 Replicate");
    if let Some(rid) = rep {
        assert_eq!(
            out.vhir_pool.data_in_len(rid),
            2,
            "Replicate 应有 count+expr"
        );
    }
}

#[test]
fn slice_and_index() {
    let out = vhir_check(
        "module top; logic [7:0] a; logic [3:0] b; assign b = a[7:4]; endmodule",
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let slice = out.find(|k| matches!(k, IRKind::Slice { .. }));
    assert!(slice.is_some(), "找不到 Slice");
}

// ================================================================
// Call
// ================================================================

#[test]
fn function_call_expr() {
    let out = vhir_check(
        r#"
module top;
    function logic [7:0] inc(logic [7:0] v);
        return v + 1;
    endfunction
    logic [7:0] a, b;
    assign b = inc(a);
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let call = out.find(|k| matches!(k, IRKind::Call { .. }));
    assert!(call.is_some(), "找不到 Call 节点");
}

// ================================================================
// SystemCall
// ================================================================

#[test]
#[ignore = "semantics: $clog2 在 sema 阶段被报告为未声明标识符"]
fn system_call() {
    let out = vhir_check(
        "module top; logic [7:0] a; assign a = $clog2(8); endmodule",
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let sc = out.find(|k| matches!(k, IRKind::SystemCall { .. }));
    assert!(sc.is_some(), "找不到 SystemCall 节点");
}
