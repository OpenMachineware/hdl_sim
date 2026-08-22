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

//! Procedural control: fork..join / disable / disable fork
//! Procedural assignment variants: force / release / deassign

use hdlsim::driver::sema_check;

// ==================== fork..join ====================

#[test]
fn test_fork_join() {
    let src = r#"
    module m;
        logic a, b;
        initial begin
            fork
                begin a = 1'b0; end
                begin b = 1'b1; end
            join
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_fork_join_any() {
    let src = r#"
    module m;
        logic a, b;
        initial begin
            fork
                begin a = 1'b0; end
                begin b = 1'b1; end
            join_any
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_fork_join_none() {
    let src = r#"
    module m;
        logic a, b;
        initial begin
            fork
                begin a = 1'b0; end
                begin b = 1'b1; end
            join_none
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_fork_with_label() {
    let src = r#"
    module m;
        logic a;
        initial begin
            fork : my_block
                begin a = 1'b0; end
            join
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== disable / disable fork ====================

#[test]
fn test_disable_fork() {
    let src = r#"
    module m;
        initial begin
            fork
                begin end
            join_any
            disable fork;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_disable_label() {
    let src = r#"
    module m;
        initial begin : outer
            fork : inner
                begin end
            join
            disable inner;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== force / release / deassign ====================

#[test]
fn test_force_release() {
    let src = r#"
    module m;
        logic a, b;
        initial begin
            force a = 1'b1;
            release a;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_deassign() {
    let src = r#"
    module m;
        logic a;
        initial begin
            a = 1'b1;
            deassign a;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

#[test]
fn test_force_with_expression_rhs() {
    let src = r#"
    module m;
        logic a, b, c;
        initial begin
            force a = b & c;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}

// ==================== Negative tests ====================

#[test]
fn test_force_undeclared_lhs() {
    let src = r#"
    module m;
        initial begin
            force a = 1'b1;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.has_undeclared(), "expected undeclared `a`");
}

#[test]
fn test_release_undeclared_lhs() {
    let src = r#"
    module m;
        initial begin
            release a;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.has_undeclared(), "expected undeclared `a`");
}

#[test]
fn test_deassign_undeclared_lhs() {
    let src = r#"
    module m;
        initial begin
            deassign a;
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.has_undeclared(), "expected undeclared `a`");
}

#[test]
fn test_fork_undeclared_body_var() {
    let src = r#"
    module m;
        initial begin
            fork
                begin a = 1'b0; end
            join
        end
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.has_undeclared(), "expected undeclared `a`");
}
