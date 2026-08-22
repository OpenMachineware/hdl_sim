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

//! HIR statement tests: Assign / If / Case / Loop / Block /
//! Delay / EventControl

use hdlsim::driver::hir_check;
use hdlsim::hir::{AssignKind, IRKind, LoopKind};

// ================================================================
// Assign
// ================================================================

#[test]
fn blocking_assign() {
    let out = hir_check(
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
    assert!(a.is_some(), "Blocking Assign not found");
}

#[test]
fn nonblocking_assign() {
    let out = hir_check(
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
    assert!(a.is_some(), "NonBlocking Assign not found");
}

#[test]
fn continuous_assign() {
    let out = hir_check("module top; logic a, b; assign a = b; endmodule");
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    // top-level assign → ContinuousAssign or Assign::Continuous
    let a = out.find(|k| {
        matches!(
            k,
            IRKind::ContinuousAssign { .. }
                | IRKind::Assign { kind: AssignKind::Continuous, .. }
        )
    });
    assert!(a.is_some(), "continuous assign node not found");
}

// ================================================================
// If / Case
// ================================================================

#[test]
fn if_stmt() {
    let out = hir_check(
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
    assert!(ifn.is_some(), "If node not found");

    if let Some(iid) = ifn {
        assert_eq!(
            out.hir_pool.data_in_len(iid),
            3,
            "If with else should have 3 data_in (cond, then, else)"
        );
    }
}

#[test]
fn case_stmt() {
    let out = hir_check(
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
    assert!(c.is_some(), "Case node not found");
    if let Some(cid) = c {
        // data_in: [expr, item0, item1, ..., default?]
        // at least 4: expr + 2 items + default
        assert!(
            out.hir_pool.data_in_len(cid) >= 4,
            "Case should have expr + case items"
        );
    }
}

// ================================================================
// Loop
// ================================================================

#[test]
fn for_loop() {
    let out = hir_check(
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
    assert!(lp.is_some(), "For Loop node not found");
    if let Some(lid) = lp {
        assert_eq!(
            out.hir_pool.data_in_len(lid),
            4,
            "For Loop should have init/cond/step/body"
        );
    }
}

#[test]
fn while_loop() {
    let out = hir_check(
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
    assert!(lp.is_some(), "While Loop not found");
}

#[test]
fn repeat_loop() {
    let out = hir_check(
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
    assert!(lp.is_some(), "Repeat Loop not found");
}

#[test]
fn forever_loop() {
    let out = hir_check(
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
    assert!(lp.is_some(), "Forever Loop not found");
}

// ================================================================
// Block
// ================================================================

#[test]
fn begin_end_block() {
    let out = hir_check(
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
    assert!(blk.is_some(), "Block node not found");

    if let Some(bid) = blk {
        // Block should contain 2 statements
        assert_eq!(
            out.hir_pool.control_in_len(bid),
            2,
            "Block should have 2 control_in child statements"
        );
    }
}

// ================================================================
// Delay
// ================================================================

#[test]
fn delay_statement() {
    let out = hir_check(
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
    assert_eq!(delays.len(), 2, "expected 2 Delay nodes");

    // check delay values
    for &did in &delays {
        if let IRKind::Delay { amount } = out.hir_pool.kind(did) {
            assert!(
                matches!(amount, hdlsim::hir::ConstValue::Int(v) if *v == 5 || *v == 10),
                "delay amount should be 5 or 10, got {:?}",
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
    let out = hir_check(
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
    assert!(ev.is_some(), "EventControl not found");
}

#[test]
fn event_control_negedge() {
    let out = hir_check(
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
    assert!(ev.is_some(), "EventControl not found");
}
