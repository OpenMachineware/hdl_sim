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

//! MIR statement tests
//!
//! Tests correctness of lowering various SystemVerilog statements
//! to MIR instructions + CFG.

use hdlsim::driver::mir_check;
use hdlsim::mir::inst::*;

// ================================================================
// assign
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
    assert!(stores >= 1, "Should have Store");
}

#[test]
fn stmt_nonblocking_assign() {
    let out = mir_check(
        "module m; logic [31:0] a, x;
         always_ff @(posedge a) x <= a;
         endmodule",
    );
    // always_ff may require an actual clock port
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
    assert!(
        stores >= 2,
        "Two assigns should produce at least 2 Stores, got {}",
        stores
    );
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
    // Should have a conditional branch — at least one GotoCond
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
    assert!(gotos >= 1, "else if should have conditional branch");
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
    // Nested if should have multiple GotoCond
    let gotos = out.count_insts(|i| matches!(i, MIRInst::Branch { .. }));
    assert!(
        gotos >= 2,
        "Nested if should have at least 2 GotoCond, got {}",
        gotos
    );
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
    // case may be lowered to Switch or multiple Branch
    assert!(
        out.has_inst(|i| matches!(
            i,
            MIRInst::Branch { .. } | MIRInst::Switch { .. }
        )),
        "case should have branch instruction"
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
    // case may be lowered to Switch or multiple Branch
    assert!(
        out.has_inst(|i| matches!(
            i,
            MIRInst::Branch { .. } | MIRInst::Switch { .. }
        )),
        "case should have branch instruction"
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
    // for loop should have GotoCond for loop condition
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
    // forever is an unconditional loop, should have Goto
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
    // repeat may be unrolled or unsupported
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
    assert!(
        stores >= 2,
        "Two statements in block should have 2 Stores, got {}",
        stores
    );
    assert!(adds >= 1, "b + c should have Add");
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
    // fork/join may not be fully supported currently,
    // just verify the pipeline doesn't crash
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
    // Function body may not be independently lowered to a MIR function
    assert!(out.ok());
}

// ================================================================
// Complex control flow combinations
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
        "for + if should have at least 2 GotoCond, got {}",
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
// Edge cases
// ================================================================

#[test]
fn stmt_empty_block() {
    let out = mir_check(
        "module m; logic [31:0] x;
         always_comb begin end
         endmodule",
    );
    assert!(out.ok());
    // Empty block should be handled normally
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
    // if body without begin/end may produce more or fewer Stores
    // (depending on whether PHI is introduced)
    assert!(stores >= 1, "if body should have at least 1 Store");
}
