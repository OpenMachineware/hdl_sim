// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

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
