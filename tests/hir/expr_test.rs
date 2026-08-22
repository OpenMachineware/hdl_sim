// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu & HDLSim Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later
//
// This file is part of hdl_sim.
//
// hdl_sim is free software: you can redistribute it and/or modify
// it under the terms of the GNU Affero General Public License as
// published by the Free Software Foundation, either version 3 of
// the License, or (at your option) any later version.
//
// hdl_sim is also available under a commercial license.
// See COMMERCIAL-LICENSE.md for details.
// For commercial licensing inquiries, please contact the author.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
// GNU Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! HIR expression tests: Const / Ref / BinaryOp / UnaryOp / Call /
//! Conditional / Concatenate etc.

use hdlsim::driver::hir_check;
use hdlsim::hir::{BinaryOpKind, ConstValue, IRKind, UnaryOpKind};

// ================================================================
// Const / Ref
// ================================================================

#[test]
fn const_int() {
    let out = hir_check("module top; logic a; assign a = 1; endmodule");
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let c = out.find(|k| matches!(k, IRKind::Const { .. }));
    assert!(c.is_some(), "Const node not found");

    if let Some(cid) = c {
        if let IRKind::Const { value, .. } = out.hir_pool.kind(cid) {
            assert!(matches!(value, ConstValue::Int(_)));
        }
    }
}

#[test]
fn const_string() {
    let out =
        hir_check(r#"module top; string s; initial s = "hello"; endmodule"#);
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());
    let c = out.find(|k| matches!(k, IRKind::Const { .. }));
    assert!(c.is_some(), "Const node not found");
}

#[test]
fn ref_signal() {
    let out = hir_check("module top; logic a, b; assign a = b; endmodule");
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    // assign a = b: both lhs and rhs are Ref
    let refs: Vec<_> = out.find_all(|k| matches!(k, IRKind::Ref { .. }));
    assert_eq!(refs.len(), 2, "expected 2 Ref nodes (a and b)");
}

// ================================================================
// BinaryOp
// ================================================================

#[test]
fn binary_add() {
    let out = hir_check(
        "module top; logic [7:0] a, b, c; assign c = a + b; endmodule",
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let bop = out
        .find(|k| matches!(k, IRKind::BinaryOp { op: BinaryOpKind::Add, .. }));
    assert!(bop.is_some(), "Add node not found");

    if let Some(bid) = bop {
        assert_eq!(
            out.hir_pool.data_in_len(bid),
            2,
            "BinaryOp should have 2 data_in"
        );
    }
}

#[test]
fn binary_sub_mul_div() {
    let out = hir_check(
        "module top; logic [7:0] a, b, c; assign c = a - b + a * b; endmodule",
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let sub = out
        .find(|k| matches!(k, IRKind::BinaryOp { op: BinaryOpKind::Sub, .. }));
    assert!(sub.is_some(), "Sub node not found");

    let mul = out
        .find(|k| matches!(k, IRKind::BinaryOp { op: BinaryOpKind::Mul, .. }));
    assert!(mul.is_some(), "Mul node not found");
}

#[test]
fn binary_logical() {
    let out =
        hir_check("module top; logic a, b, c; assign c = a && b; endmodule");
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let land = out.find(|k| {
        matches!(k, IRKind::BinaryOp { op: BinaryOpKind::LogicalAnd, .. })
    });
    assert!(land.is_some(), "LogicalAnd node not found");
}

#[test]
fn binary_bitwise() {
    let out = hir_check(
        "module top; logic [7:0] a, b, c; assign c = a & b | a ^ b; endmodule",
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let and = out.find(|k| {
        matches!(k, IRKind::BinaryOp { op: BinaryOpKind::BitAnd, .. })
    });
    assert!(and.is_some(), "BitAnd not found");

    let or = out.find(|k| {
        matches!(k, IRKind::BinaryOp { op: BinaryOpKind::BitOr, .. })
    });
    assert!(or.is_some(), "BitOr not found");

    let xor = out.find(|k| {
        matches!(k, IRKind::BinaryOp { op: BinaryOpKind::BitXor, .. })
    });
    assert!(xor.is_some(), "BitXor not found");
}

#[test]
fn binary_compare() {
    let out =
        hir_check("module top; logic a, b, c; assign c = a == b; endmodule");
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let eq = out
        .find(|k| matches!(k, IRKind::BinaryOp { op: BinaryOpKind::Eq, .. }));
    assert!(eq.is_some(), "Eq node not found");
}

// ================================================================
// UnaryOp
// ================================================================

#[test]
fn unary_not() {
    let out = hir_check("module top; logic a, b; assign b = !a; endmodule");
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let un = out.find(|k| {
        matches!(k, IRKind::UnaryOp { op: UnaryOpKind::LogicalNot, .. })
    });
    assert!(un.is_some(), "LogicalNot not found");

    if let Some(uid) = un {
        assert_eq!(
            out.hir_pool.data_in_len(uid),
            1,
            "UnaryOp should have 1 data_in"
        );
    }
}

#[test]
fn unary_bitwise_not() {
    let out =
        hir_check("module top; logic [7:0] a, b; assign b = ~a; endmodule");
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let un = out
        .find(|k| matches!(k, IRKind::UnaryOp { op: UnaryOpKind::BitNot, .. }));
    assert!(un.is_some(), "BitwiseNot not found");
}

// ================================================================
// Conditional
// ================================================================

#[test]
fn conditional_ternary() {
    let out = hir_check(
        "module top; logic a, b, c, d; assign d = a ? b : c; endmodule",
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let cond = out.find(|k| matches!(k, IRKind::Conditional { .. }));
    assert!(cond.is_some(), "Conditional node not found");

    if let Some(cid) = cond {
        assert_eq!(
            out.hir_pool.data_in_len(cid),
            3,
            "Conditional should have 3 data_in (cond, true_val, false_val)"
        );
    }
}

// ================================================================
// Concatenate / Replicate / Slice / Index
// ================================================================

#[test]
fn concatenate() {
    let out = hir_check(
        "module top; logic [3:0] a, b; logic [7:0] c; assign c = {a, b}; endmodule",
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let cat = out.find(|k| matches!(k, IRKind::Concatenate { .. }));
    assert!(cat.is_some(), "Concatenate not found");
    if let Some(cid) = cat {
        assert_eq!(
            out.hir_pool.data_in_len(cid),
            2,
            "Concatenate should have 2 elements"
        );
    }
}

#[test]
fn replicate() {
    let out = hir_check(
        "module top; logic [3:0] a; logic [7:0] b; assign b = {2{a}}; endmodule",
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let rep = out.find(|k| matches!(k, IRKind::Replicate { .. }));
    assert!(rep.is_some(), "Replicate not found");
    if let Some(rid) = rep {
        assert_eq!(
            out.hir_pool.data_in_len(rid),
            2,
            "Replicate should have count+expr"
        );
    }
}

#[test]
fn slice_and_index() {
    let out = hir_check(
        "module top; logic [7:0] a; logic [3:0] b; assign b = a[7:4]; endmodule",
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let slice = out.find(|k| matches!(k, IRKind::Slice { .. }));
    assert!(slice.is_some(), "Slice not found");
}

// ================================================================
// Call
// ================================================================

#[test]
fn function_call_expr() {
    let out = hir_check(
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
    assert!(call.is_some(), "Call node not found");
}

// ================================================================
// SystemCall
// ================================================================

#[test]
fn system_call() {
    let out =
        hir_check("module top; logic [7:0] a; assign a = $clog2(8); endmodule");
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let sc = out.find(|k| matches!(k, IRKind::SystemCall { .. }));
    assert!(sc.is_some(), "SystemCall node not found");
}
