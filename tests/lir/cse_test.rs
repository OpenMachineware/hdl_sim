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

//! Integration tests for CSE (Common Sub-Expression Elimination).

use hdlsim::base::SymbolId;
use hdlsim::base::TypeId;
use hdlsim::lir::cell::{CellPort, LIRCellKind, ParamValue, WireId};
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

// -----------------------------------------------------------
// duplicate $add → merge
// -----------------------------------------------------------
#[test]
fn test_cse_duplicate_add() {
    let mut m = LIRModule::new(sym(0));
    let aw = m.alloc_wire(Some(sym(1)), 8);
    let bw = m.alloc_wire(Some(sym(2)), 8);
    let y1 = m.alloc_wire(None, 8);
    let y2 = m.alloc_wire(None, 8);
    // Both outputs must be ports so dead_cell doesn't kill them before CSE.
    m.add_port(sym(50), PortDirection::Output, y1);
    m.add_port(sym(51), PortDirection::Output, y2);
    m.alloc_cell(
        LIRCellKind::Add,
        None,
        vec![port(1, aw.0), port(2, bw.0), port(3, y1.0)],
        vec![],
        TypeId::INVALID,
    );
    m.alloc_cell(
        LIRCellKind::Add,
        None,
        vec![port(1, aw.0), port(2, bw.0), port(3, y2.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.cse >= 1);
    // y1 and y2 are ports → merged cell survives; <3 original cells remain.
    assert!(m.cells.len() < 4);
}

// -----------------------------------------------------------
// different inputs → no CSE
// -----------------------------------------------------------
#[test]
fn test_cse_different_inputs_no_merge() {
    let mut m = LIRModule::new(sym(0));
    let aw = m.alloc_wire(Some(sym(1)), 8);
    let bw = m.alloc_wire(Some(sym(2)), 8);
    let cw = m.alloc_wire(Some(sym(3)), 8);
    let y1 = m.alloc_wire(None, 8);
    let y2 = m.alloc_wire(None, 8);
    m.alloc_cell(
        LIRCellKind::Add,
        None,
        vec![port(1, aw.0), port(2, bw.0), port(3, y1.0)],
        vec![],
        TypeId::INVALID,
    );
    m.alloc_cell(
        LIRCellKind::Add,
        None,
        vec![port(1, aw.0), port(2, cw.0), port(3, y2.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert_eq!(stats.cse, 0);
}

// -----------------------------------------------------------
// duplicate const → merge
// -----------------------------------------------------------
#[test]
fn test_cse_duplicate_const() {
    let mut m = LIRModule::new(sym(0));
    let cw1 = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, cw1);
    m.alloc_cell(
        LIRCellKind::Const,
        None,
        vec![port(0, cw1.0)],
        vec![(sym(0), ParamValue::Int(8)), (sym(1), ParamValue::Int(42))],
        TypeId::INVALID,
    );
    let cw2 = m.alloc_wire(None, 8);
    m.add_port(sym(51), PortDirection::Output, cw2);
    m.alloc_cell(
        LIRCellKind::Const,
        None,
        vec![port(0, cw2.0)],
        vec![(sym(0), ParamValue::Int(8)), (sym(1), ParamValue::Int(42))],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.cse >= 1);
}

// -----------------------------------------------------------
// different const values → no CSE
// -----------------------------------------------------------
#[test]
fn test_cse_different_const_no_merge() {
    let mut m = LIRModule::new(sym(0));
    let cw1 = m.alloc_wire(None, 8);
    m.alloc_cell(
        LIRCellKind::Const,
        None,
        vec![port(0, cw1.0)],
        vec![(sym(0), ParamValue::Int(8)), (sym(1), ParamValue::Int(1))],
        TypeId::INVALID,
    );
    let cw2 = m.alloc_wire(None, 8);
    m.alloc_cell(
        LIRCellKind::Const,
        None,
        vec![port(0, cw2.0)],
        vec![(sym(0), ParamValue::Int(8)), (sym(1), ParamValue::Int(2))],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert_eq!(stats.cse, 0);
}

// -----------------------------------------------------------
// $not with same input → CSE merge
// -----------------------------------------------------------
#[test]
fn test_cse_duplicate_not() {
    let mut m = LIRModule::new(sym(0));
    let aw = m.alloc_wire(Some(sym(1)), 8);
    let y1 = m.alloc_wire(None, 8);
    let y2 = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, y1);
    m.add_port(sym(51), PortDirection::Output, y2);
    m.alloc_cell(
        LIRCellKind::Not,
        None,
        vec![port(1, aw.0), port(2, y1.0)],
        vec![],
        TypeId::INVALID,
    );
    m.alloc_cell(
        LIRCellKind::Not,
        None,
        vec![port(1, aw.0), port(2, y2.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.cse >= 1);
}

// -----------------------------------------------------------
// dff is skipped by CSE (stateful)
// -----------------------------------------------------------
#[test]
fn test_cse_skips_dff() {
    let mut m = LIRModule::new(sym(0));
    let cw = m.alloc_wire(Some(sym(1)), 1);
    let dw = m.alloc_wire(Some(sym(2)), 8);
    let q1 = m.alloc_wire(None, 8);
    let q2 = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, q1);
    m.add_port(sym(51), PortDirection::Output, q2);
    m.alloc_cell(
        LIRCellKind::Dff,
        None,
        vec![port(1, cw.0), port(2, dw.0), port(3, q1.0)],
        vec![],
        TypeId::INVALID,
    );
    m.alloc_cell(
        LIRCellKind::Dff,
        None,
        vec![port(1, cw.0), port(2, dw.0), port(3, q2.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    // DFFs are never CSE'd.
    assert_eq!(stats.cse, 0);
    assert_eq!(m.cells.len(), 2);
}

// -----------------------------------------------------------
// swapped input order → no CSE (commutative not implemented)
// -----------------------------------------------------------
#[test]
fn test_cse_no_commutative() {
    let mut m = LIRModule::new(sym(0));
    let aw = m.alloc_wire(Some(sym(1)), 8);
    let bw = m.alloc_wire(Some(sym(2)), 8);
    let y1 = m.alloc_wire(None, 8);
    let y2 = m.alloc_wire(None, 8);
    m.alloc_cell(
        LIRCellKind::Add,
        None,
        vec![port(1, aw.0), port(2, bw.0), port(3, y1.0)],
        vec![],
        TypeId::INVALID,
    );
    m.alloc_cell(
        LIRCellKind::Add,
        None,
        vec![port(1, bw.0), port(2, aw.0), port(3, y2.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    // Commutative CSE is not implemented (may be added later).
    assert_eq!(stats.cse, 0, "commutative CSE not yet supported");
}
