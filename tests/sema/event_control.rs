// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! Event / delay control: #N / @(...) / wait / wait fork /
//! wait_order
//!
//! These are the core of SystemVerilog temporal semantics;
//! coverage of sema's handling of timing nodes.

use hdlsim::driver::sema_check;

// ==================== Delay control ====================

#[test]
fn test_delay_control_in_initial() {
    let src = r#"
    module m;
        logic a;
        initial begin
            #10 a = 1'b1;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_delay_control_zero() {
    let src = r#"
    module m;
        logic a;
        initial begin
            #0 a = 1'b1;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_delay_control_multiple() {
    let src = r#"
    module m;
        logic a, b;
        initial begin
            #5  a = 1'b1;
            #10 b = 1'b0;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_delay_control_with_statement() {
    let src = r#"
    module m;
        logic clk;
        initial begin
            clk = 1'b0;
            #5 clk = 1'b1;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== Event control ====================

#[test]
fn test_event_control_standalone_in_initial() {
    let src = r#"
    module m;
        logic clk, q;
        initial begin
            @(posedge clk) q = 1'b1;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_event_control_with_negedge() {
    let src = r#"
    module m;
        logic clk, q;
        initial begin
            @(negedge clk) q = 1'b0;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_event_control_no_edge_signal_only() {
    // @(sig) — level-sensitive event control, no edge keyword
    let src = r#"
    module m;
        logic sig, q;
        initial begin
            @(sig) q = 1'b1;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== wait ====================

#[test]
fn test_wait_with_cond() {
    let src = r#"
    module m;
        logic en, q;
        initial begin
            wait (en) q = 1'b1;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_wait_with_complex_cond() {
    let src = r#"
    module m;
        logic a, b, q;
        initial begin
            wait (a && b) q = 1'b1;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_wait_undeclared_cond() {
    let src = r#"
    module m;
        logic q;
        initial begin
            wait (en) q = 1'b1;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.has_undeclared(), "expected undeclared `en`");
}

// ==================== wait fork / wait_order ====================

#[test]
fn test_wait_fork() {
    let src = r#"
    module m;
        initial begin
            fork
                begin end
            join_any
            wait fork;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_wait_order() {
    let src = r#"
    module m;
        logic a, b;
        initial begin
            wait_order(a, b);
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== Negative tests ====================

#[test]
fn test_delay_control_undeclared_lhs() {
    let src = r#"
    module m;
        initial begin
            #10 a = 1'b1;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.has_undeclared(), "expected undeclared `a`");
}

#[test]
fn test_event_control_undeclared_signal() {
    let src = r#"
    module m;
        logic q;
        initial begin
            @(posedge clk) q = 1'b1;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.has_undeclared(), "expected undeclared `clk`");
}
