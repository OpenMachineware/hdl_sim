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

//! Assignment and control flow: blocking / nonblocking /
//! continuous assign / if / case / loop

use hdlsim::driver::sema_check;

// ==================== Assignment ====================

#[test]
fn test_blocking_assign() {
    let src = "module m; logic a, b; initial a = b; endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_nonblocking_assign() {
    let src = "module m; logic a, b; initial a <= b; endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_continuous_assign() {
    let src = "module m; logic a, b; assign a = b; endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_blocking_assign_with_literal() {
    let src = "module m; logic a; initial a = 1'b0; endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_blocking_assign_with_expr() {
    let src = r#"
    module m;
        logic [7:0] a, b, c;
        initial a = b + c;
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== Conditional branches ====================

#[test]
fn test_if_statement() {
    let src = r#"
    module m;
        logic a, b, sel;
        always_comb begin
            if (sel) a = b;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_if_else_statement() {
    let src = r#"
    module m;
        logic a, b, sel;
        always_comb begin
            if (sel) a = b;
            else a = 1'b0;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_if_else_if_chain() {
    let src = r#"
    module m;
        logic [1:0] sel;
        logic a, b, c;
        always_comb begin
            if (sel == 2'b00) a = b;
            else if (sel == 2'b01) a = c;
            else a = 1'b0;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_case_statement() {
    let src = r#"
    module m;
        logic [1:0] sel;
        logic a;
        always_comb begin
            case (sel)
                2'b00: a = 1'b0;
                2'b01: a = 1'b1;
                default: a = 1'b0;
            endcase
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_casez_statement() {
    let src = r#"
    module m;
        logic [2:0] sel;
        logic a, b, c;
        initial casez (sel)
            3'b001: a = b;
            3'b??1: c = b;
            default: a = c;
        endcase
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== Loops ====================

#[test]
fn test_for_loop() {
    let src = r#"
    module m;
        integer i;
        initial for (i = 0; i < 5; i = i + 1) begin
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_while_loop() {
    let src = r#"
    module m;
        integer i;
        initial while (i < 10) i = i + 1;
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_repeat_loop() {
    let src = r#"
    module m;
        integer i;
        initial repeat (5) i = i + 1;
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_forever_loop() {
    let src = r#"
    module m;
        integer i;
        initial forever i = i + 1;
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_do_while_loop() {
    let src = r#"
    module m;
        integer i;
        initial do i = i + 1; while (i < 10);
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== fork-join ====================

#[test]
fn test_fork_join() {
    let src = r#"
    module m;
        logic a;
        initial fork
            #10 a = 1'b1;
        join
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== Negative tests ====================

#[test]
fn test_undeclared_in_if_cond() {
    let src = r#"
    module m;
        initial begin
            if (x) begin
            end
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.has_undeclared());
}

#[test]
fn test_undeclared_in_for_loop() {
    let src = r#"
    module m;
        initial for (i = 0; i < 5; i = i + 1) begin
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.has_undeclared());
}
