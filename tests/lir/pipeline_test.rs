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

//! Full pipeline integration tests.
//!
//! Exercises multiple passes interacting on complex netlists.

use hdlsim::base::SymbolId;
use hdlsim::base::TypeId;
use hdlsim::lir::cell::{CellId, CellPort, LIRCellKind, ParamValue, WireId};
use hdlsim::lir::module::{LIRModule, PortDirection};

fn sym(id: u32) -> SymbolId {
    SymbolId(id)
}
fn wire(id: u32) -> WireId {
    WireId(id)
}
fn port(name: u32, wid: u32) -> CellPort {
    CellPort { name: sym(name), wire: wire(wid), range: None }
}
fn make_const(m: &mut LIRModule, width: u32, value: i64) -> (WireId, CellId) {
    let w = m.alloc_wire(None, width);
    m.alloc_cell(
        LIRCellKind::Const,
        None,
        vec![port(0, w.0)],
        vec![
            (sym(0), ParamValue::Int(width as i64)),
            (sym(1), ParamValue::Int(value)),
        ],
        TypeId::INVALID,
    );
    (w, CellId((m.cells.len() - 1) as u32))
}

// -----------------------------------------------------------
// empty module passes through cleanly
// -----------------------------------------------------------
#[test]
fn test_pipeline_empty_module() {
    let mut m = LIRModule::new(sym(0));
    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert_eq!(stats.identity_elim, 0);
    assert_eq!(stats.const_fold, 0);
    assert_eq!(stats.dead_cells, 0);
    assert_eq!(stats.dead_wires, 0);
    assert_eq!(stats.logic_merge, 0);
    assert_eq!(stats.cse, 0);
    assert!(m.cells.is_empty());
    assert!(m.wires.is_empty());
}

// -----------------------------------------------------------
// identity → const_fold chain
// -----------------------------------------------------------
#[test]
fn test_identity_then_fold() {
    let mut m = LIRModule::new(sym(0));
    let xw = m.alloc_wire(Some(sym(10)), 8);
    let (cw, _) = make_const(&mut m, 8, 0);
    let yw = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::Add,
        None,
        vec![port(1, xw.0), port(2, cw.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.identity_elim >= 1);
}

// -----------------------------------------------------------
// identity + dead cascade
// -----------------------------------------------------------
#[test]
fn test_identity_diff_then_dead() {
    let mut m = LIRModule::new(sym(0));
    let xw = m.alloc_wire(Some(sym(10)), 8);
    let (cw, _) = make_const(&mut m, 8, 0);
    let yw = m.alloc_wire(None, 8);
    m.alloc_cell(
        LIRCellKind::Add,
        None,
        vec![port(1, xw.0), port(2, cw.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let n_cells_before = m.cells.len();
    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.identity_elim >= 1);
    assert!(m.cells.len() < n_cells_before, "cells should have reduced");
}

// -----------------------------------------------------------
// const_fold + dead cascade
// -----------------------------------------------------------
#[test]
fn test_fold_then_dead() {
    let mut m = LIRModule::new(sym(0));
    let (a, _) = make_const(&mut m, 8, 3);
    let (b, _) = make_const(&mut m, 8, 4);
    let yw = m.alloc_wire(None, 8);
    m.alloc_cell(
        LIRCellKind::Add,
        None,
        vec![port(1, a.0), port(2, b.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.const_fold >= 1);
}

// -----------------------------------------------------------
// logic_merge + CSE
// -----------------------------------------------------------
#[test]
fn test_merge_then_cse() {
    let mut m = LIRModule::new(sym(0));
    let aw = m.alloc_wire(Some(sym(1)), 8);
    let bw = m.alloc_wire(Some(sym(2)), 8);
    // Two identical $not($and(a,b)) → both become $nand(a,b),
    // then CSE merges the duplicate $nand.
    let m1 = m.alloc_wire(None, 8);
    let y1 = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, y1);
    m.alloc_cell(
        LIRCellKind::And,
        None,
        vec![port(1, aw.0), port(2, bw.0), port(3, m1.0)],
        vec![],
        TypeId::INVALID,
    );
    m.alloc_cell(
        LIRCellKind::Not,
        None,
        vec![port(1, m1.0), port(2, y1.0)],
        vec![],
        TypeId::INVALID,
    );

    let m2 = m.alloc_wire(None, 8);
    let y2 = m.alloc_wire(None, 8);
    m.alloc_cell(
        LIRCellKind::And,
        None,
        vec![port(1, aw.0), port(2, bw.0), port(3, m2.0)],
        vec![],
        TypeId::INVALID,
    );
    m.alloc_cell(
        LIRCellKind::Not,
        None,
        vec![port(1, m2.0), port(2, y2.0)],
        vec![],
        TypeId::INVALID,
    );

    let n_before = m.cells.len();
    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.logic_merge + stats.cse >= 1);
    assert!(m.cells.len() < n_before);
}

// -----------------------------------------------------------
// complex: identity → const_fold → dead → logic_merge → CSE
// -----------------------------------------------------------
#[test]
fn test_full_pipeline_complex() {
    let mut m = LIRModule::new(sym(0));

    // Block 1: $add(x, $const(0)) → identity
    let xw = m.alloc_wire(Some(sym(10)), 8);
    let (c0, _) = make_const(&mut m, 8, 0);
    let inner_y = m.alloc_wire(None, 8);
    m.alloc_cell(
        LIRCellKind::Add,
        None,
        vec![port(1, xw.0), port(2, c0.0), port(3, inner_y.0)],
        vec![],
        TypeId::INVALID,
    );

    // Block 2: $and(inner_y, $const(0xFF)) → identity
    let (cFF, _) = make_const(&mut m, 8, 0xFF);
    let and_y = m.alloc_wire(None, 8);
    m.alloc_cell(
        LIRCellKind::And,
        None,
        vec![port(1, inner_y.0), port(2, cFF.0), port(3, and_y.0)],
        vec![],
        TypeId::INVALID,
    );

    // Block 3: two identical $not(and_y) → CSE
    let not_y1 = m.alloc_wire(None, 8);
    let not_y2 = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, not_y1);
    m.alloc_cell(
        LIRCellKind::Not,
        None,
        vec![port(1, and_y.0), port(2, not_y1.0)],
        vec![],
        TypeId::INVALID,
    );
    m.alloc_cell(
        LIRCellKind::Not,
        None,
        vec![port(1, and_y.0), port(2, not_y2.0)],
        vec![],
        TypeId::INVALID,
    );

    let n_cells_before = m.cells.len();
    let stats = hdlsim::transform::run_lir_passes(&mut m);

    let total = stats.identity_elim
        + stats.const_fold
        + stats.dead_cells
        + stats.logic_merge
        + stats.cse;
    assert!(total > 0, "expected some optimizations to fire");
    assert!(m.cells.len() <= n_cells_before);
}

// -----------------------------------------------------------
// no false elimination
// -----------------------------------------------------------
#[test]
fn test_no_false_elimination() {
    let mut m = LIRModule::new(sym(0));
    let aw = m.alloc_wire(Some(sym(1)), 8);
    let bw = m.alloc_wire(Some(sym(2)), 8);
    let yw = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::Xor,
        None,
        vec![port(1, aw.0), port(2, bw.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert_eq!(stats.identity_elim, 0);
    assert_eq!(stats.const_fold, 0);
    assert_eq!(stats.dead_cells, 0);
    assert_eq!(stats.logic_merge, 0);
    assert_eq!(stats.cse, 0);
    assert_eq!(m.cells.len(), 1);
    assert_eq!(m.cells[0].kind, LIRCellKind::Xor);
}

// -----------------------------------------------------------
// idempotence: running twice yields same result
// -----------------------------------------------------------
#[test]
fn test_pipeline_idempotent() {
    let mut m = LIRModule::new(sym(0));
    let xw = m.alloc_wire(Some(sym(10)), 8);
    let (c0, _) = make_const(&mut m, 8, 0);
    let yw = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::Add,
        None,
        vec![port(1, xw.0), port(2, c0.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let _stats1 = hdlsim::transform::run_lir_passes(&mut m);
    let cells_after = m.cells.len();

    let stats2 = hdlsim::transform::run_lir_passes(&mut m);
    assert_eq!(stats2.identity_elim, 0);
    assert_eq!(stats2.const_fold, 0);
    assert_eq!(stats2.dead_cells, 0);
    assert_eq!(stats2.logic_merge, 0);
    assert_eq!(stats2.cse, 0);
    assert_eq!(m.cells.len(), cells_after);
}
