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

//! HIR module structure tests: Module / Port / Signal / Instance / Connection

use hdlsim::driver::hir_check;
use hdlsim::hir::{IRKind, NodeId, PortDirection};

// ================================================================
// Helpers
// ================================================================

fn first_module(out: &hdlsim::driver::HirTestOutput) -> NodeId {
    assert!(!out.module_ids.is_empty(), "No top-level module");
    out.module_ids[0]
}

// ================================================================
// Module basic structure
// ================================================================

#[test]
fn empty_module() {
    let out = hir_check("module top; endmodule");
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());
    assert!(!out.module_ids.is_empty());

    let m = first_module(&out);
    let kind = out.hir_pool.kind(m);
    assert!(
        matches!(kind, IRKind::Module { .. }),
        "expected Module, got {:?}",
        kind
    );
    // port_cnt=0, signal_cnt=0
    assert_eq!(out.hir_pool.data_in_len(m), 0);
}

#[test]
fn module_with_ports() {
    let out = hir_check("module top(input logic a, output logic b); endmodule");
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let m = first_module(&out);
    let kind = out.hir_pool.kind(m);
    if let IRKind::Module { port_cnt, .. } = kind {
        assert_eq!(*port_cnt, 2, "expected 2 ports");
    } else {
        panic!("not a Module");
    }
    // data_in[0..port_cnt] are port nodes
    assert!(out.hir_pool.data_in_len(m) >= 2);

    // Check port nodes
    let ports: Vec<NodeId> = out.hir_pool.data_in(m).to_vec();
    assert!(ports.len() >= 2);

    // First is input (Port has direction field)
    for &pid in &ports[..2] {
        if let IRKind::Port { direction, .. } = out.hir_pool.kind(pid) {
            assert!(matches!(
                direction,
                PortDirection::Input | PortDirection::Output
            ));
        } else {
            panic!("expected Port, got {:?}", out.hir_pool.kind(pid));
        }
    }
}

#[test]
fn module_with_signal_decl() {
    let out = hir_check("module top; logic [7:0] a; logic b; endmodule");
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let m = first_module(&out);
    let kind = out.hir_pool.kind(m);
    if let IRKind::Module { signal_cnt, .. } = kind {
        assert_eq!(*signal_cnt, 2, "expected 2 signals");
    } else {
        panic!("not a Module");
    }
}

#[test]
fn module_with_instance() {
    let out = hir_check(
        r#"
module sub(input logic a, output logic b);
    assign b = a;
endmodule
module top;
    logic x, y;
    sub u0(.a(x), .b(y));
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    // top module should have Instance node
    let top_ids: Vec<_> = out.find_all(|k| matches!(k, IRKind::Module { .. }));
    assert!(top_ids.len() >= 2, "expected at least 2 modules");

    // Find the module containing Instance
    let top = top_ids.into_iter().find(|&mid| {
        out.hir_pool.data_in(mid).iter().any(|&child| {
            matches!(out.hir_pool.kind(child), IRKind::Instance { .. })
        })
    });
    assert!(top.is_some(), "No module containing Instance found");

    // Verify Instance children
    let inst = out.find(|k| matches!(k, IRKind::Instance { .. }));
    assert!(inst.is_some(), "Instance node not found");

    if let Some(inst_id) = inst {
        // Instance data_in should contain Connection child nodes
        let conns: Vec<_> = out
            .hir_pool
            .data_in(inst_id)
            .iter()
            .filter(|&&c| {
                matches!(out.hir_pool.kind(c), IRKind::Connection { .. })
            })
            .collect();
        assert!(
            !conns.is_empty(),
            "Instance should have Connection child nodes"
        );
    }
}
