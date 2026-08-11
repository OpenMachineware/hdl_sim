// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! Integration tests for dead cell / dead wire elimination.

use hdlsim::base::SymbolId;
use hdlsim::base::TypeId;
use hdlsim::lir::cell::{CellPort, LIRCellKind, WireId};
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
// chain of dead cells (no identity/logic-merge interference)
// -----------------------------------------------------------
#[test]
fn test_dead_chain() {
    let mut m = LIRModule::new(sym(0));
    let aw = m.alloc_wire(Some(sym(1)), 8);
    let mw1 = m.alloc_wire(None, 8);
    let mw2 = m.alloc_wire(None, 8);
    // Use $and and $or instead of $not to avoid logic_merge double-negation.
    m.alloc_cell(
        LIRCellKind::And,
        None,
        vec![port(1, aw.0), port(2, aw.0), port(3, mw1.0)],
        vec![],
        TypeId::INVALID,
    );
    m.alloc_cell(
        LIRCellKind::Or,
        None,
        vec![port(1, mw1.0), port(2, mw1.0), port(3, mw2.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.dead_cells >= 1);
}

// -----------------------------------------------------------
// cell driving a port wire → not dead
// -----------------------------------------------------------
#[test]
fn test_port_cell_not_dead() {
    let mut m = LIRModule::new(sym(0));
    let aw = m.alloc_wire(Some(sym(1)), 8);
    let yw = m.alloc_wire(None, 8);
    m.add_port(sym(10), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::Not,
        None,
        vec![port(1, aw.0), port(2, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let n_before = m.cells.len();
    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert_eq!(stats.dead_cells, 0);
    assert_eq!(m.cells.len(), n_before);
}

// -----------------------------------------------------------
// wire with fanout → cell not dead
// -----------------------------------------------------------
#[test]
fn test_fanout_keeps_cell_alive() {
    let mut m = LIRModule::new(sym(0));
    let aw = m.alloc_wire(Some(sym(1)), 8);
    let bw = m.alloc_wire(Some(sym(2)), 8);
    let mw = m.alloc_wire(None, 8);
    let y1 = m.alloc_wire(None, 8);
    let y2 = m.alloc_wire(None, 8);
    m.add_port(sym(10), PortDirection::Output, y1);
    m.add_port(sym(11), PortDirection::Output, y2);

    // $and(aw, bw, mw) — mw consumed by two different cells → fanout 2.
    m.alloc_cell(
        LIRCellKind::And,
        None,
        vec![port(1, aw.0), port(2, bw.0), port(3, mw.0)],
        vec![],
        TypeId::INVALID,
    );
    m.alloc_cell(
        LIRCellKind::Not,
        None,
        vec![port(1, mw.0), port(2, y1.0)],
        vec![],
        TypeId::INVALID,
    );
    // Different cell kind so CSE won't merge: $and instead of $not
    m.alloc_cell(
        LIRCellKind::And,
        None,
        vec![port(1, mw.0), port(2, mw.0), port(3, y2.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert_eq!(stats.dead_cells, 0);
    assert_eq!(m.cells.len(), 3);
}

// -----------------------------------------------------------
// dead cell cascade: removing one creates another dead
// (avoid double-negation so logic_merge doesn't clean up first)
// -----------------------------------------------------------
#[test]
fn test_dead_cascade() {
    let mut m = LIRModule::new(sym(0));
    let aw = m.alloc_wire(Some(sym(1)), 8);
    let mw = m.alloc_wire(None, 8);
    let yw = m.alloc_wire(None, 8);
    m.alloc_cell(
        LIRCellKind::And,
        None,
        vec![port(1, aw.0), port(2, aw.0), port(3, mw.0)],
        vec![],
        TypeId::INVALID,
    );
    m.alloc_cell(
        LIRCellKind::Or,
        None,
        vec![port(1, mw.0), port(2, mw.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    // Both cells should be eliminated by fixed-point iteration.
    assert!(stats.dead_cells >= 2);
}

// -----------------------------------------------------------
// empty module → nothing to eliminate
// -----------------------------------------------------------
#[test]
fn test_empty_module_no_elimination() {
    let mut m = LIRModule::new(sym(0));
    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert_eq!(stats.dead_cells, 0);
    assert_eq!(stats.dead_wires, 0);
}
