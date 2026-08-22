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
