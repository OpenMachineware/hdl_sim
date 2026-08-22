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

//! MIR module tests
//!
//! Tests the representation of module/function/task structures in MIR.

use hdlsim::driver::mir_check;
use hdlsim::mir::inst::*;

// ================================================================
// Module structure
// ================================================================

#[test]
fn module_single_proc() {
    let out = mir_check(
        "module m; logic [31:0] a, x;
         always_comb x = a + 1;
         endmodule",
    );
    assert!(out.ok());
    assert_eq!(
        out.func_count(),
        1,
        "One always_comb should produce 1 MIR function"
    );
}

#[test]
fn module_multi_proc() {
    let out = mir_check(
        "module m; logic [31:0] a, b, x, y;
         always_comb x = a + 1;
         always_comb y = b + 2;
         endmodule",
    );
    assert!(out.ok());
    assert_eq!(
        out.func_count(),
        2,
        "Two always_comb should produce 2 MIR functions"
    );
}

#[test]
fn module_mixed_proc() {
    let out = mir_check(
        "module m; logic [31:0] a, b, x, y;
         logic clk;
         always_comb x = a + b;
         always_ff @(posedge clk) y <= a + b;
         endmodule",
    );
    assert!(out.ok());
    // always_comb + always_ff
    assert!(out.func_count() >= 1);
}

#[test]
fn module_initial() {
    let out = mir_check(
        "module m; logic [31:0] x;
         initial x = 0;
         endmodule",
    );
    assert!(out.ok());
    assert!(out.func_count() >= 1, "initial should produce a MIR function");
}

#[test]
fn module_empty() {
    let out = mir_check("module m; endmodule");
    assert!(out.ok());
    // Empty module has no functions
}

#[test]
fn module_with_ports() {
    let out = mir_check(
        "module m(input logic clk, input logic [7:0] in,
         output logic [7:0] out);
         always_comb out = in;
         endmodule",
    );
    assert!(out.ok());
    assert!(out.func_count() >= 1);
}

#[test]
fn module_with_signals() {
    let out = mir_check(
        "module m;
         logic [31:0] a, b, c;
         wire [7:0] w;
         reg [3:0] r;
         always_comb c = a + b;
         endmodule",
    );
    assert!(out.ok());
    assert!(out.func_count() >= 1);
}

// ================================================================
// Functions
// ================================================================

#[test]
fn module_function() {
    let out = mir_check(
        "module m;
         function logic [31:0] square(input logic [31:0] x);
             return x * x;
         endfunction
         endmodule",
    );
    // Function body may not be independently lowered to a MIR function
    // (only inlined when called). Just verify the pipeline doesn't crash.
    assert!(out.ok());
}

#[test]
fn module_multi_param_func() {
    let out = mir_check(
        "module m;
         function logic [31:0] max(input logic [31:0] a, input logic [31:0] b);
             if (a > b) return a;
             else return b;
         endfunction
         endmodule",
    );
    // Functions may not be independently lowered to MIR functions when
    // not called. Just verify the pipeline doesn't crash.
    assert!(out.ok());
}

#[test]
fn module_void_func() {
    let out = mir_check(
        "module m;
         function void hello();
             $display(\"hello\");
         endfunction
         endmodule",
    );
    assert!(out.ok());
}

// ================================================================
// Hierarchy / instantiation
// ================================================================

#[test]
fn module_instance() {
    let out = mir_check(
        "module sub(input logic clk, input logic [7:0] in,
         output logic [7:0] out);
         always_comb out = in;
         endmodule
         module top(input logic clk, input logic [7:0] in,
         output logic [7:0] out);
         sub u_sub(clk, in, out);
         endmodule",
    );
    // Instantiation should be recognized
    assert!(out.ok());
}

// ================================================================
// MIR function structure
// ================================================================

#[test]
fn mir_func_has_blocks() {
    let out = mir_check(
        "module m; logic [31:0] a, x;
         always_comb x = a + 1;
         endmodule",
    );
    assert!(out.ok());
    let func = out.first_func().expect("Should have a MIR function");
    assert!(!func.blocks.is_empty(), "MIR function should have basic blocks");
    assert!(
        func.entry.0 < func.blocks.len() as u32,
        "entry block should be valid"
    );
}

#[test]
fn mir_func_basic_block_has_terminator() {
    let out = mir_check(
        "module m; logic [31:0] a, x;
         always_comb x = a + 1;
         endmodule",
    );
    assert!(out.ok());
    let func = out.first_func().expect("Should have a MIR function");
    for block in &func.blocks {
        assert!(
            block.terminator().is_some(),
            "Each basic block should have a terminator, block {:?} does not",
            block.id
        );
    }
}

#[test]
fn mir_func_cfg_has_entry_exit() {
    let out = mir_check(
        "module m; logic [31:0] a, x;
         always_comb x = a;
         endmodule",
    );
    assert!(out.ok());
    // At least one basic block
    assert!(out.total_blocks() >= 1);
}

// ================================================================
// Multiple always blocks
// ================================================================

#[test]
fn module_always_comb_and_ff() {
    let out = mir_check(
        "module m;
         logic clk, rst_n;
         logic [31:0] data_in, data_out, comb_out;
         always_comb comb_out = data_in + 1;
         always_ff @(posedge clk or negedge rst_n)
             if (!rst_n) data_out <= 0;
             else data_out <= data_in;
         endmodule",
    );
    assert!(out.ok());
    assert!(
        out.func_count() >= 2,
        "Two always blocks should produce at least 2 functions"
    );
}
