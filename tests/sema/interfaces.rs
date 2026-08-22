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

//! Interface (interface / modport) tests
//!
//! Coverage: interface declarations, modport definitions,
//! clocking blocks, interface signal declarations

use hdlsim::driver::sema_check;

// ── basic interface ─────────────────────────────────────

#[test]
fn basic_interface() {
    let out = sema_check(
        r#"
interface bus_if;
    logic req;
    logic [7:0] addr;
    logic ack;
endinterface
module top;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

#[test]
fn interface_with_modport() {
    let out = sema_check(
        r#"
interface bus_if;
    logic req;
    logic [7:0] addr;
    logic ack;
    modport master(
        output req,
        output addr,
        input ack
    );
    modport slave(
        input req,
        input addr,
        output ack
    );
endinterface
module top;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

#[test]
fn interface_with_clocking() {
    let out = sema_check(
        r#"
interface bus_if(input logic clk);
    logic req;
    logic [7:0] addr;
    clocking cb @(posedge clk);
        output req;
        output addr;
    endclocking
endinterface
module top;
    logic clk;
    bus_if bf(clk);
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

#[test]
fn interface_with_internal_wires() {
    let out = sema_check(
        r#"
interface mem_if;
    logic clk;
    logic rst_n;
    logic [31:0] addr;
    logic [31:0] wdata;
    wire [31:0] rdata;
    logic wen;
endinterface
module top;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

// ── types inside interface ──────────────────────────────

#[test]
fn interface_with_typedef() {
    let out = sema_check(
        r#"
interface typed_if;
    typedef logic [7:0] byte_t;
    byte_t data;
endinterface
module top;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}
