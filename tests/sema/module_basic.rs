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

//! Module basics: ports / signals / simple assign / procedural blocks

use hdlsim::driver::sema_check;

// ==================== Basic module structure ====================

#[test]
fn test_empty_module() {
    let out = sema_check("module m; endmodule");
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_two_modules() {
    let src = "module a; endmodule module b; endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_module_with_logic_var() {
    let src = "module m; logic x; endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_module_with_multi_vars() {
    let src = "module m; logic a, b, c; endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== Ports ====================

#[test]
fn test_module_with_anonymous_ports() {
    let src = "module m(input a, output b); endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_module_with_typed_ports() {
    let src = "module m(input logic a, output logic b); endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_module_with_width_ports() {
    let src = "module m(input logic [7:0] a, output logic [3:0] b); endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== Continuous assignment ====================

#[test]
fn test_continuous_assign() {
    let src = "module m; logic a, b; assign a = b; endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_continuous_assign_with_binary_op() {
    let src = "module m; logic a, b, c; assign a = b & c; endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_continuous_assign_with_literal() {
    let src = "module m; logic a; assign a = 1'b1; endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== Procedural blocks ====================

#[test]
fn test_initial_block() {
    let src = r#"
    module m;
        logic a;
        initial begin
            a = 1'b0;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_always_comb() {
    let src = r#"
    module m;
        logic a, b;
        always_comb begin
            a = b;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_always_ff() {
    let src = r#"
    module m;
        logic clk, d, q;
        always_ff @(posedge clk) begin
            q <= d;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_always_latch() {
    let src = r#"
    module m;
        logic en, q;
        always_latch begin
            if (en) q <= 1'b1;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_final_block() {
    let src = r#"
    module m;
        logic a;
        final a = 1'b0;
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== Negative: undeclared identifiers ====================

#[test]
fn test_undeclared_in_assign() {
    let src = "module m; assign a = b; endmodule";
    let out = sema_check(src);
    assert!(out.has_undeclared(), "expected undeclared ident");
    assert!(!out.ok());
}

#[test]
fn test_undeclared_in_initial() {
    let src = "module m; initial a = 1'b0; endmodule";
    let out = sema_check(src);
    assert!(out.has_undeclared(), "expected undeclared ident");
}

#[test]
fn test_undeclared_in_binary_op() {
    let src = "module m; logic a; assign a = b + c; endmodule";
    let out = sema_check(src);
    assert!(out.has_undeclared(), "expected undeclared ident");
}

#[test]
fn test_undeclared_in_always_comb() {
    let src = r#"
    module m;
        always_comb begin
            a = b;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.has_undeclared(), "expected undeclared ident");
}
