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

//! Parameters: parameter / localparam

use hdlsim::driver::sema_check;

// ==================== localparam ====================

#[test]
fn test_localparam_int() {
    let src = "module m; localparam int N = 10; endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_localparam_logic() {
    let src = "module m; localparam logic [7:0] W = 8; endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_localparam_untyped() {
    let src = "module m; localparam N = 10; endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_localparam_with_expr() {
    let src = "module m; localparam int N = 2 + 3; endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== parameter ====================

#[test]
fn test_parameter_int() {
    let src = "module m; parameter int N = 10; endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_parameter_untyped() {
    let src = "module m; parameter N = 10; endmodule";
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== localparam used as width ====================

#[test]
fn test_localparam_used_in_width() {
    // localparam constant folding into array width
    // limitation: resolver's eval_constant_expression only supports
    // LiteralInt and BinaryOp; does not support Identifier referencing
    // localparam. Here WIDTH is an Identifier, eval will fail → reports
    // ConstEvalError
    let src = r#"
    module m;
        localparam WIDTH = 8;
        logic [WIDTH-1:0] a;
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== Negative tests ====================

#[test]
fn test_undeclared_in_param_default() {
    let src = "module m; parameter int N = undeclared_var; endmodule";
    let out = sema_check(src);
    assert!(out.has_undeclared());
}
