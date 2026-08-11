// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! Immediate assertions: assert / assume / cover
//!
//! SystemVerilog immediate assertions are used inside procedural blocks;
//! sema should parse them and perform conditional expression type
//! checking.

use hdlsim::driver::sema_check;

// ==================== immediate assert ====================

#[test]
fn test_immediate_assert_basic() {
    let src = r#"
    module m;
        logic a;
        initial begin
            assert (a) ;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_immediate_assert_with_then() {
    let src = r#"
    module m;
        logic a, b;
        initial begin
            assert (a) b = 1'b1;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_immediate_assert_with_else() {
    let src = r#"
    module m;
        logic a, b;
        initial begin
            assert (a) else b = 1'b0;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_immediate_assert_with_then_else() {
    let src = r#"
    module m;
        logic a, b, c;
        initial begin
            assert (a) b = 1'b1; else c = 1'b0;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_immediate_assert_with_begin_end() {
    let src = r#"
    module m;
        logic a, b, c;
        initial begin
            assert (a) begin
                b = 1'b1;
            end else begin
                c = 1'b0;
            end
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_immediate_assert_complex_cond() {
    let src = r#"
    module m;
        logic a, b;
        initial begin
            assert (a && b || !a) ;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== Negative tests ====================

#[test]
fn test_immediate_assert_undeclared_cond() {
    let src = r#"
    module m;
        initial begin
            assert (a) ;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.has_undeclared(), "expected undeclared `a`");
}

#[test]
fn test_immediate_assert_undeclared_in_then() {
    let src = r#"
    module m;
        logic a;
        initial begin
            assert (a) b = 1'b1;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.has_undeclared(), "expected undeclared `b`");
}

#[test]
fn test_immediate_assert_undeclared_in_else() {
    let src = r#"
    module m;
        logic a;
        initial begin
            assert (a) else c = 1'b0;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.has_undeclared(), "expected undeclared `c`");
}
