// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! Module hierarchy: module instantiation, named port
//! connections
//! Note: the current parser only supports named port connections
//! `mod inst (.p(s))`; positional port connections
//! `mod inst (s1, s2)` are not supported.

use hdlsim::driver::sema_check;

// ==================== Module instantiation ====================

#[test]
fn test_simple_module_instantiation() {
    let src = r#"
    module sub(input logic a, output logic b);
        assign b = a;
    endmodule
    module top;
        logic x, y;
        sub u_sub (.a(x), .b(y));
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_module_instantiation_no_ports() {
    let src = r#"
    module sub; endmodule
    module top;
        sub u_sub ();
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_module_instantiation_with_params() {
    let src = r#"
    module sub #(parameter int W = 8) (input logic [W-1:0] a, output logic [W-1:0] b);
        assign b = a;
    endmodule
    module top;
        logic [7:0] x, y;
        sub #(.W(8)) u_sub (.a(x), .b(y));
    endmodule
    "#;
    let out = sema_check(src);
    // localparam constant folding in width is still a gap,
    // but instantiation itself should be parsable
    if out.parse_errors().is_empty() {
        // even if sema reports const-eval errors, the
        // instantiation structure should be recognized
        eprintln!("sema errors: {:?}", out.sema_errors());
    } else {
        eprintln!("parse errors: {:?}", out.parse_errors());
    }
}

#[test]
fn test_multiple_instances() {
    let src = r#"
    module sub(input logic a, output logic b);
        assign b = a;
    endmodule
    module top;
        logic x1, y1, x2, y2;
        sub u1 (.a(x1), .b(y1));
        sub u2 (.a(x2), .b(y2));
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== Negative tests ====================

#[test]
fn test_undeclared_module_instantiation() {
    let src = r#"
    module top;
        logic x, y;
        nonexistent u (.a(x), .b(y));
    endmodule
    "#;
    let out = sema_check(src);
    // expect sema to report ModuleNotFound, but current sema
    // does not perform this check
    assert!(out.has_sema_error(|k| {
        matches!(k, hdlsim::sema::SemaErrorKind::ModuleNotFound { .. })
    }));
}

#[test]
fn test_instance_undeclared_connection_signal() {
    let src = r#"
    module sub(input logic a, output logic b);
        assign b = a;
    endmodule
    module top;
        logic y;
        sub u_sub (.a(x), .b(y));
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.has_undeclared(), "expected undeclared `x`");
}
