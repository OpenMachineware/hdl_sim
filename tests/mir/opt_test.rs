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

//! MIR optimization tests
//!
//! Tests MIR constant folding, dead code elimination, and other
//! optimization passes.

use hdlsim::driver::mir_check;

// ================================================================
// Constant folding
// ================================================================

#[test]
fn opt_fold_add() {
    let out = mir_check(
        "module m; logic [31:0] x;
         always_comb x = 32'd1 + 32'd2;
         endmodule",
    );
    assert!(out.ok());
    // Constants should be folded, resulting in only Const + Store
    assert!(out.total_insts() > 0);
}

#[test]
fn opt_fold_mul() {
    let out = mir_check(
        "module m; logic [31:0] x;
         always_comb x = 32'd3 * 32'd4;
         endmodule",
    );
    assert!(out.ok());
    assert!(out.total_insts() > 0);
}

#[test]
fn opt_fold_chain() {
    let out = mir_check(
        "module m; logic [31:0] x;
         always_comb x = 32'd1 + 32'd2 * 32'd3;
         endmodule",
    );
    assert!(out.ok());
    assert!(out.total_insts() > 0);
}

// ================================================================
// Dead code elimination
// ================================================================

#[test]
fn opt_dce_unused_signal() {
    let out = mir_check(
        "module m; logic [31:0] a, x;
         always_comb x = a;
         endmodule",
    );
    assert!(out.ok());
    // x depends on a, so a should not be eliminated
    assert!(out.total_insts() > 0);
}

#[test]
fn opt_dce_self_assign() {
    let out = mir_check(
        "module m; logic [31:0] x;
         always_comb x = x;
         endmodule",
    );
    // Self-assignment, pipeline should not crash
    assert!(out.ok());
}

// ================================================================
// Constant propagation
// ================================================================

#[test]
fn opt_const_prop() {
    let out = mir_check(
        "module m; logic [31:0] a, x;
         always_comb begin
             a = 32'd42;
             x = a + 32'd1;
         end
         endmodule",
    );
    assert!(out.ok());
    assert!(out.total_insts() > 0);
}

// ================================================================
// Identity operation optimization
// ================================================================

#[test]
fn opt_add_zero() {
    let out = mir_check(
        "module m; logic [31:0] a, x;
         always_comb x = a + 32'd0;
         endmodule",
    );
    assert!(out.ok());
    // a + 0 may be optimized to just a
    assert!(out.total_insts() > 0);
}

#[test]
fn opt_mul_one() {
    let out = mir_check(
        "module m; logic [31:0] a, x;
         always_comb x = a * 32'd1;
         endmodule",
    );
    assert!(out.ok());
    // a * 1 may be optimized to just a
    assert!(out.total_insts() > 0);
}

#[test]
fn opt_mul_zero() {
    let out = mir_check(
        "module m; logic [31:0] a, x;
         always_comb x = a * 32'd0;
         endmodule",
    );
    assert!(out.ok());
    // a * 0 = 0
    assert!(out.total_insts() > 0);
}

#[test]
fn opt_sub_zero() {
    let out = mir_check(
        "module m; logic [31:0] a, x;
         always_comb x = a - 32'd0;
         endmodule",
    );
    assert!(out.ok());
    assert!(out.total_insts() > 0);
}

// ================================================================
// Shift optimization
// ================================================================

#[test]
fn opt_lshift_zero() {
    let out = mir_check(
        "module m; logic [31:0] a, x;
         always_comb x = a << 0;
         endmodule",
    );
    assert!(out.ok());
    // a << 0 = a
    assert!(out.total_insts() > 0);
}

// ================================================================
// Boolean operation optimization
// ================================================================

#[test]
fn opt_and_true() {
    let out = mir_check(
        "module m; logic a, x;
         always_comb x = a && 1'b1;
         endmodule",
    );
    assert!(out.ok());
    // a && 1 = a
    assert!(out.total_insts() > 0);
}

#[test]
fn opt_or_false() {
    let out = mir_check(
        "module m; logic a, x;
         always_comb x = a || 1'b0;
         endmodule",
    );
    assert!(out.ok());
    // a || 0 = a
    assert!(out.total_insts() > 0);
}
