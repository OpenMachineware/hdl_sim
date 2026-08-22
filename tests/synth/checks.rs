// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 xxx & HDLSim Contributors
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

//! Synthesis check tests — verify that non-synthesizable constructs
//! error in synth mode but not in simulation mode.

use hdlsim::driver::sema_check::{sema_check, sema_check_synth};

// ================================================================
// initial / final blocks
// ================================================================

#[test]
fn test_initial_block_synth() {
    let src = r#"
    module top(input logic clk, output logic [7:0] out);
        initial begin
            out = 0;
        end
    endmodule
    "#;
    let result = sema_check_synth(src);
    assert!(result.has_not_synthesizable(), "initial block should be flagged");
}

#[test]
fn test_initial_block_sim_ok() {
    let src = r#"
    module top(input logic clk, output logic [7:0] out);
        initial begin
            out = 0;
        end
    endmodule
    "#;
    let result = sema_check(src);
    assert!(result.ok(), "initial block should be fine in simulation mode");
}

#[test]
fn test_final_block_synth() {
    let src = r#"
    module top(input logic clk, output logic [7:0] out);
        final begin
            $display("done");
        end
    endmodule
    "#;
    let result = sema_check_synth(src);
    assert!(result.has_not_synthesizable(), "final block should be flagged");
}

#[test]
fn test_final_block_sim_ok() {
    let src = r#"
    module top(input logic clk, output logic [7:0] out);
        final begin
            $display("done");
        end
    endmodule
    "#;
    let result = sema_check(src);
    assert!(result.ok(), "final block should be fine in simulation mode");
}

// ================================================================
// legacy `always` (plain, not always_comb/ff/latch)
// ================================================================

#[test]
fn test_legacy_always_synth() {
    let src = r#"
    module top(input logic clk, output logic out);
        always @(posedge clk) out <= 1'b1;
    endmodule
    "#;
    let result = sema_check_synth(src);
    assert!(
        result.has_not_synthesizable(),
        "plain `always` should be flagged in synthesis"
    );
}

#[test]
fn test_always_comb_synth_ok() {
    let src = r#"
    module top(input logic a, output logic out);
        always_comb out = a;
    endmodule
    "#;
    let result = sema_check_synth(src);
    assert!(
        !result.has_not_synthesizable(),
        "always_comb should be fine in synthesis"
    );
    assert!(result.ok(), "always_comb should compile cleanly");
}

#[test]
fn test_always_ff_synth_ok() {
    let src = r#"
    module top(input logic clk, output logic out);
        always_ff @(posedge clk) out <= 1'b1;
    endmodule
    "#;
    let result = sema_check_synth(src);
    assert!(
        !result.has_not_synthesizable(),
        "always_ff should be fine in synthesis"
    );
    assert!(result.ok(), "always_ff should compile cleanly");
}

#[test]
fn test_always_latch_synth_ok() {
    let src = r#"
    module top(input logic en, input logic d, output logic q);
        always_latch if (en) q <= d;
    endmodule
    "#;
    let result = sema_check_synth(src);
    assert!(
        !result.has_not_synthesizable(),
        "always_latch should be fine in synthesis"
    );
}

// ================================================================
// #delay control
// ================================================================

#[test]
fn test_delay_control_synth() {
    let src = r#"
    module top;
        integer i;
        initial begin
            #5 i = 1;
            i = 2;
        end
    endmodule
    "#;
    let result = sema_check_synth(src);
    assert!(result.has_not_synthesizable(), "#delay should be flagged");
}

#[test]
fn test_delay_control_sim_ok() {
    let src = r#"
    module top;
        integer i;
        initial begin
            #5 i = 1;
        end
    endmodule
    "#;
    let result = sema_check(src);
    assert!(result.ok(), "#delay should be fine in simulation mode");
}

// ================================================================
// @(event) waiting statement (standalone)
// ================================================================

#[test]
fn test_event_control_synth() {
    let src = r#"
    module top(input logic clk, output logic out);
        always begin
            @(posedge clk);
            out <= 1'b1;
        end
    endmodule
    "#;
    let result = sema_check_synth(src);
    assert!(result.has_not_synthesizable(), "@(event) wait should be flagged");
}

// ================================================================
// wait statement
// ================================================================

#[test]
fn test_wait_statement_synth() {
    let src = r#"
    module top(input logic en, output logic out);
        always begin
            wait(en);
            out <= 1'b1;
        end
    endmodule
    "#;
    let result = sema_check_synth(src);
    assert!(result.has_not_synthesizable(), "wait should be flagged");
}

// ================================================================
// fork...join
// ================================================================

#[test]
fn test_fork_join_synth() {
    let src = r#"
    module top;
        integer a, b;
        initial begin
            fork
                a = 1;
                b = 2;
            join
        end
    endmodule
    "#;
    let result = sema_check_synth(src);
    assert!(result.has_not_synthesizable(), "fork should be flagged");
}

#[test]
fn test_fork_join_sim_ok() {
    let src = r#"
    module top;
        integer a, b;
        initial begin
            fork
                a = 1;
                b = 2;
            join
        end
    endmodule
    "#;
    let result = sema_check(src);
    assert!(result.ok(), "fork should be fine in simulation mode");
}

// ================================================================
// force / release / deassign
// ================================================================

#[test]
fn test_force_synth() {
    let src = r#"
    module top(input logic clk, output logic out);
        reg r;
        integer i;
        initial begin
            force out = 1'b1;
            i = 0;
        end
    endmodule
    "#;
    let result = sema_check_synth(src);
    assert!(result.has_not_synthesizable(), "force should be flagged");
}

#[test]
fn test_release_synth() {
    let src = r#"
    module top(input logic clk, output logic out);
        reg r;
        initial begin
            release out;
        end
    endmodule
    "#;
    let result = sema_check_synth(src);
    assert!(result.has_not_synthesizable(), "release should be flagged");
}

#[test]
fn test_deassign_synth() {
    let src = r#"
    module top(input logic clk, output logic out);
        reg r;
        integer i;
        initial begin
            deassign r;
            i = 0;
        end
    endmodule
    "#;
    let result = sema_check_synth(src);
    assert!(result.has_not_synthesizable(), "deassign should be flagged");
}

// ================================================================
// forever
// ================================================================

#[test]
fn test_forever_synth() {
    let src = r#"
    module top;
        integer i;
        initial begin
            forever begin
                i = i + 1;
            end
        end
    endmodule
    "#;
    let result = sema_check_synth(src);
    assert!(result.has_not_synthesizable(), "forever should be flagged");
}

#[test]
fn test_forever_sim_ok() {
    let src = r#"
    module top;
        integer i;
        initial begin
            forever begin
                i = i + 1;
            end
        end
    endmodule
    "#;
    let result = sema_check(src);
    assert!(result.ok(), "forever should be fine in simulation mode");
}

// ================================================================
// disable fork
// ================================================================

#[test]
fn test_disable_fork_synth() {
    let src = r#"
    module top;
        integer i;
        initial begin
            fork
                i = 1;
            join
            disable fork;
        end
    endmodule
    "#;
    let result = sema_check_synth(src);
    assert!(result.has_not_synthesizable(), "disable fork should be flagged");
}

// ================================================================
// wait_order
// ================================================================

#[test]
fn test_wait_order_synth() {
    let src = r#"
    module top(input logic a, input logic b);
        integer i;
        initial begin
            wait_order(a, b);
            i = 0;
        end
    endmodule
    "#;
    let result = sema_check_synth(src);
    assert!(result.has_not_synthesizable(), "wait_order should be flagged");
}

// ================================================================
// assert (immediate)
// ================================================================

#[test]
fn test_immediate_assert_synth() {
    let src = r#"
    module top(input logic a, input logic b, output logic out);
        always_comb begin
            out = a & b;
            assert(a == b);
        end
    endmodule
    "#;
    let result = sema_check_synth(src);
    assert!(result.has_not_synthesizable(), "assert should be flagged");
}

// ================================================================
// Edge case: multiple non-synthesizable constructs at once
// ================================================================

#[test]
fn test_multiple_non_synth_constructs() {
    let src = r#"
    module top(input logic clk);
        integer i;
        initial begin
            #10 i = 1;
            forever begin
                @(posedge clk);
                i = i + 1;
            end
        end
    endmodule
    "#;
    let result = sema_check_synth(src);
    assert!(result.has_not_synthesizable());
    // at minimum should report: initial, #delay, @(event), forever
    let constructs = result.not_synthesizable_constructs();
    assert!(
        constructs.len() >= 4,
        "expected >=4 constructs, got {}: {:?}",
        constructs.len(),
        constructs
    );
}

// ================================================================
// Edge case: empty module
// ================================================================

#[test]
fn test_empty_module_synth_ok() {
    let src = "
    module top(input logic a, output logic b);
    endmodule
    ";
    let result = sema_check_synth(src);
    assert!(result.ok(), "empty module should be fine in synthesis");
}

// ================================================================
// Edge case: pure combinational logic
// ================================================================

#[test]
fn test_pure_combinational_synth_ok() {
    let src = r#"
    module top(input logic [3:0] a, input logic [3:0] b, output logic [3:0] out);
        assign out = a + b;
    endmodule
    "#;
    let result = sema_check_synth(src);
    assert!(result.ok(), "combinational logic should be fine in synthesis");
}

// ================================================================
// Edge case: pure sequential logic
// ================================================================

#[test]
fn test_pure_sequential_synth_ok() {
    let src = r#"
    module top(input logic clk, input logic [7:0] d, output logic [7:0] q);
        always_ff @(posedge clk) q <= d;
    endmodule
    "#;
    let result = sema_check_synth(src);
    assert!(result.ok(), "sequential logic should be fine in synthesis");
}

// ================================================================
// Edge case: always_comb should not error in synth mode
// ================================================================

#[test]
fn test_always_comb_with_if_synth_ok() {
    let src = r#"
    module mux(input logic sel, input logic [7:0] a, input logic [7:0] b, output logic [7:0] out);
        always_comb begin
            if (sel)
                out = a;
            else
                out = b;
        end
    endmodule
    "#;
    let result = sema_check_synth(src);
    assert!(result.ok(), "always_comb with if should be fine in synthesis");
}

// ================================================================
// Edge case: always_ff should not error in synth mode
// ================================================================

#[test]
fn test_always_ff_with_reset_synth_ok() {
    let src = r#"
    module counter(input logic clk, input logic rst_n, output logic [7:0] count);
        always_ff @(posedge clk or negedge rst_n) begin
            if (!rst_n)
                count <= 0;
            else
                count <= count + 1;
        end
    endmodule
    "#;
    let result = sema_check_synth(src);
    assert!(result.ok(), "always_ff with reset should be fine in synthesis");
}
