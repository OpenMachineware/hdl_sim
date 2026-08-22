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

//! HIR assertion and coverage tests:
//! ImmediateAssert / Covergroup / Coverpoint / CoverCross

use hdlsim::driver::hir_check;
use hdlsim::hir::IRKind;

// ================================================================
// ImmediateAssert
// ================================================================

#[test]
fn immediate_assert_simple() {
    let out = hir_check(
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
    assert!(ia.is_some(), "ImmediateAssert not found");

    if let Some(aid) = ia {
        assert_eq!(
            out.hir_pool.data_in_len(aid),
            1,
            "ImmediateAssert should have 1 cond data_in"
        );
    }
}

#[test]
fn immediate_assert_with_else() {
    let out = hir_check(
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
    assert!(ia.is_some(), "ImmediateAssert not found");

    if let Some(aid) = ia {
        // control_in: [then_branch?, else_branch?]
        assert!(
            out.hir_pool.control_in_len(aid) >= 1,
            "ImmediateAssert with else should have control_in branch"
        );
    }
}

// ================================================================
// Covergroup / Coverpoint
// ================================================================

#[test]
fn covergroup_basic() {
    let out = hir_check(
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
    assert!(cg.is_some(), "Covergroup node not found");
}

#[test]
fn covergroup_with_cross() {
    let out = hir_check(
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
    assert!(cross.is_some(), "CoverCross node not found");

    // CoverCross should be a child of Covergroup
    let cg = out.find(|k| matches!(k, IRKind::Covergroup { .. }));
    assert!(cg.is_some());
    if let Some(cgid) = cg {
        let has_cross = out.hir_pool.data_in(cgid).iter().any(|&child| {
            matches!(out.hir_pool.kind(child), IRKind::CoverCross { .. })
        });
        assert!(has_cross, "Covergroup's data_in should contain CoverCross");
    }
}

#[test]
fn concurrent_assert() {
    let out = hir_check(
        r#"
module top;
    logic a, b;
    a_ok: assert property (@(posedge a) b);
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let ca = out.find(|k| matches!(k, IRKind::ConcurrentAssert { .. }));
    assert!(ca.is_some(), "ConcurrentAssert not found");
}

// ================================================================
// Integration scenario
// ================================================================

#[test]
fn full_module_with_everything() {
    let out = hir_check(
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

    // Verify all key nodes are present
    assert!(out.find(|k| matches!(k, IRKind::Module { .. })).is_some());
    assert!(out.find(|k| matches!(k, IRKind::Port { .. })).is_some());
    assert!(out.find(|k| matches!(k, IRKind::Signal { .. })).is_some());
    assert!(out.find(|k| matches!(k, IRKind::Process { .. })).is_some());
    assert!(out.find(|k| matches!(k, IRKind::If { .. })).is_some());
    assert!(
        out.find(|k| matches!(k, IRKind::ImmediateAssert { .. })).is_some()
    );
    assert!(out.find(|k| matches!(k, IRKind::BinaryOp { .. })).is_some());

    // Verify total node count is reasonable
    assert!(
        out.hir_pool.num_nodes() > 15,
        "Complex module should have >15 nodes, got {}",
        out.hir_pool.num_nodes()
    );
}
