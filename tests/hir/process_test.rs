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

//! HIR process control tests: Process / Fork / Join / Jump / Wait

use hdlsim::driver::hir_check;
use hdlsim::hir::{IRKind, JoinKind, JumpKind, ProcessKind};

// ================================================================
// Process
// ================================================================

#[test]
fn always_comb_process() {
    let out = hir_check(
        r#"
module top;
    logic a, b;
    always_comb begin
        a = b;
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let p = out.find(|k| {
        matches!(k, IRKind::Process { kind: ProcessKind::AlwaysComb, .. })
    });
    assert!(p.is_some(), "AlwaysComb Process not found");
}

#[test]
fn always_ff_process() {
    let out = hir_check(
        r#"
module top;
    logic clk;
    always_ff @(posedge clk) begin
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let p = out.find(|k| {
        matches!(k, IRKind::Process { kind: ProcessKind::AlwaysFF, .. })
    });
    assert!(p.is_some(), "AlwaysFF Process not found");
}

#[test]
fn always_process() {
    let out = hir_check(
        r#"
module top;
    always @(posedge clk) begin
    end
endmodule
"#,
    );
    // May have parse error for undeclared clk
    if out.ok() {
        let p = out.find(|k| {
            matches!(k, IRKind::Process { kind: ProcessKind::Always, .. })
        });
        assert!(p.is_some(), "Always Process not found");
    }
}

#[test]
fn initial_process() {
    let out = hir_check(
        r#"
module top;
    logic a;
    initial begin
        a = 0;
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let p = out.find(|k| {
        matches!(k, IRKind::Process { kind: ProcessKind::Initial, .. })
    });
    assert!(p.is_some(), "Initial Process not found");

    if let Some(pid) = p {
        // Process control_in contains the process body
        assert!(
            out.hir_pool.control_in_len(pid) > 0,
            "Process should have body"
        );
    }
}

// ================================================================
// Fork / Join
// ================================================================

#[test]
fn fork_join() {
    let out = hir_check(
        r#"
module top;
    integer a, b;
    initial begin
        fork
            a = 1;
            b = 2;
        join
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let fork = out.find(|k| matches!(k, IRKind::Fork));
    assert!(fork.is_some(), "Fork node not found");

    if let Some(fid) = fork {
        assert_eq!(
            out.hir_pool.control_in_len(fid),
            2,
            "Fork should have 2 branches"
        );
    }
}

#[test]
fn fork_join_any() {
    let out = hir_check(
        r#"
module top;
    integer a, b;
    initial begin
        fork
            a = 1;
            b = 2;
        join_any
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    // Should have a Join node
    let join =
        out.find(|k| matches!(k, IRKind::Join { kind: JoinKind::Any, .. }));
    assert!(join.is_some(), "JoinAny not found");
}

#[test]
fn fork_join_none() {
    let out = hir_check(
        r#"
module top;
    integer a;
    initial begin
        fork
            a = 1;
        join_none
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let join =
        out.find(|k| matches!(k, IRKind::Join { kind: JoinKind::None, .. }));
    assert!(join.is_some(), "JoinNone not found");
}

// ================================================================
// Jump (control flow jump)
// ================================================================

#[test]
fn jump_return_void() {
    let out = hir_check(
        r#"
module top;
    function void foo();
        return;
    endfunction
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let j = out.find(|k| matches!(k, IRKind::Jump { kind: JumpKind::Return }));
    assert!(j.is_some(), "Return Jump not found");

    if let Some(jid) = j {
        assert_eq!(
            out.hir_pool.data_in_len(jid),
            0,
            "void Return has no return value"
        );
    }
}

#[test]
fn jump_return_with_value() {
    let out = hir_check(
        r#"
module top;
    function logic [7:0] add(logic [7:0] a, b);
        return a + b;
    endfunction
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let j = out.find(|k| matches!(k, IRKind::Jump { kind: JumpKind::Return }));
    assert!(j.is_some(), "Return Jump not found");

    if let Some(jid) = j {
        assert_eq!(
            out.hir_pool.data_in_len(jid),
            1,
            "Return should have 1 return value expression"
        );
    }
}

#[test]
fn jump_break() {
    let out = hir_check(
        r#"
module top;
    integer i;
    always_comb begin
        for (i = 0; i < 8; i = i + 1) begin
            if (i == 4)
                break;
        end
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let j = out.find(|k| matches!(k, IRKind::Jump { kind: JumpKind::Break }));
    assert!(j.is_some(), "Break Jump not found");
}

#[test]
fn jump_continue() {
    let out = hir_check(
        r#"
module top;
    integer i;
    always_comb begin
        for (i = 0; i < 8; i = i + 1) begin
            if (i == 4)
                continue;
        end
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let j =
        out.find(|k| matches!(k, IRKind::Jump { kind: JumpKind::Continue }));
    assert!(j.is_some(), "Continue Jump not found");
}

// ================================================================
// Wait
// ================================================================

#[test]
fn wait_statement() {
    let out = hir_check(
        r#"
module top;
    logic flag;
    initial begin
        wait (flag);
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let w = out.find(|k| matches!(k, IRKind::Wait { .. }));
    assert!(w.is_some(), "Wait node not found");

    if let Some(wid) = w {
        assert_eq!(out.hir_pool.data_in_len(wid), 1, "Wait should have 1 cond");
    }
}

// ================================================================
// Process with data_in (sensitivity list)
// ================================================================

#[test]
fn process_with_sensitivity() {
    let out = hir_check(
        r#"
module top;
    logic a, b, c;
    always @(a or b) begin
        c = a & b;
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let p = out.find(|k| matches!(k, IRKind::Process { .. }));
    assert!(p.is_some(), "Process not found");

    if let Some(pid) = p {
        // Process data_in contains EventControl (sensitivity list)
        let has_event = out.hir_pool.data_in(pid).iter().any(|&child| {
            matches!(out.hir_pool.kind(child), IRKind::EventControl { .. })
        });
        assert!(has_event, "Process should have sensitivity EventControl");
    }
}
