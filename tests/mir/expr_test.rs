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

//! MIR expression tests
//!
//! Tests correctness of lowering various SystemVerilog expressions
//! to MIR instructions.

use hdlsim::driver::mir_check;
use hdlsim::mir::inst::*;

// ================================================================
// Arithmetic operations
// ================================================================

#[test]
fn expr_add_constants() {
    let out = mir_check(
        "module m; logic [31:0] x;
         always_comb x = 32'd1 + 32'd2;
         endmodule",
    );
    assert!(out.ok(), "parse/sema should have no errors");
    assert!(
        out.has_inst(|i| matches!(i, MIRInst::Const { .. })),
        "Should have Const"
    );
    assert!(
        out.has_inst(|i| matches!(
            i,
            MIRInst::BinaryOp { op: MIRBinaryOp::Add, .. }
        )),
        "Should have Add"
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
    assert!(!adds.is_empty(), "Should have Add instruction");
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
    assert!(adds >= 1, "Should have Add");
    assert!(muls >= 1, "Should have Mul");
    assert!(subs >= 1, "Should have Sub");
}

// ================================================================
// Shift operations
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
        "Arithmetic right shift should produce ArithRShift"
    );
}

// ================================================================
// Comparison operations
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
        "Should have Le"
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
        "Should have Ge"
    );
}

// ================================================================
// Logical operations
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
        "Should have LogicalAnd"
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
        "Should have LogicalOr"
    );
}

// ================================================================
// Bitwise operations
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
        "Should have BitAnd"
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
        "Should have BitOr"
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
        "Should have BitXor"
    );
}

#[test]
fn expr_bit_xnor() {
    let out = mir_check(
        "module m; logic [31:0] a, b, x;
         always_comb x = ~(a ^ b);
         endmodule",
    );
    // ~(a ^ b) is equivalent to xnor
    assert!(out.ok());
    assert!(
        out.has_inst(|i| matches!(
            i,
            MIRInst::UnaryOp { op: MIRUnaryOp::BitNot, .. }
        )),
        "Should have BitNot (negation of XNOR)"
    );
}

// ================================================================
// Unary operations
// ================================================================

#[test]
fn expr_unary_plus() {
    let out = mir_check(
        "module m; logic [31:0] a, x;
         always_comb x = +a;
         endmodule",
    );
    assert!(out.ok());
    // Unary + may be optimized away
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
    // Unary negation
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
        "Should have Not"
    );
}

// ================================================================
// Conditional expression (ternary)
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
        "Should have Conditional instruction"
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
    assert!(
        conds >= 2,
        "Nested ternary should have at least 2 Conditionals, got {}",
        conds
    );
}

// ================================================================
// Concatenation {a, b}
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
        "Should have Concatenate instruction"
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
    assert!(
        concats >= 1,
        "Multi-element concat should have Concatenate, got {}",
        concats
    );
}

// ================================================================
// Replication {{n{a}}}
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
        "Should have Replicate instruction"
    );
}

// ================================================================
// Bit select a[3] and part select a[3:0]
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
    // Bit select may be generated as Slice or Extract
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
// Constant types
// ================================================================

#[test]
fn expr_const_decimal() {
    let out = mir_check(
        "module m; logic [31:0] x;
         always_comb x = 42;
         endmodule",
    );
    assert!(out.ok());
    assert!(
        out.has_inst(|i| matches!(i, MIRInst::Const { .. })),
        "Should have Const"
    );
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
    // Negative constant
    assert!(out.total_insts() > 0);
}

// ================================================================
// Signal reference Load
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
    assert!(loads >= 1, "Should have Load to read a, got {}", loads);
    assert!(stores >= 1, "Should have Store to write x, got {}", stores);
}

// ================================================================
// Built-in system calls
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
        "Should have SystemCall instruction"
    );
}

// ================================================================
// Edge cases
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
    // Single-element concat is equivalent to direct reference,
    // should be handled normally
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
    assert!(
        adds >= 1 && subs >= 1 && muls >= 1,
        "Chained combined operations should be complete"
    );
}
