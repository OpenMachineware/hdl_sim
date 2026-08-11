// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! Integration tests for logic merge (De Morgan) pass.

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
// $not($or) → $nor
// -----------------------------------------------------------
#[test]
fn test_de_morgan_nor() {
    let mut m = LIRModule::new(sym(0));
    let aw = m.alloc_wire(Some(sym(1)), 8);
    let bw = m.alloc_wire(Some(sym(2)), 8);
    let mw = m.alloc_wire(None, 8);
    let yw = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::Or,
        None,
        vec![port(1, aw.0), port(2, bw.0), port(3, mw.0)],
        vec![],
        TypeId::INVALID,
    );
    m.alloc_cell(
        LIRCellKind::Not,
        None,
        vec![port(1, mw.0), port(2, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.logic_merge >= 1);
    // After merge, the surviving cell should be $nor.
    let has_nor = m.cells.iter().any(|c| c.kind == LIRCellKind::Nor);
    assert!(
        has_nor,
        "expected merged $nor cell; cells: {:?}",
        m.cells.iter().map(|c| &c.kind).collect::<Vec<_>>()
    );
}

// -----------------------------------------------------------
// $not($xor) → $xnor
// -----------------------------------------------------------
#[test]
fn test_de_morgan_xnor() {
    let mut m = LIRModule::new(sym(0));
    let aw = m.alloc_wire(Some(sym(1)), 8);
    let bw = m.alloc_wire(Some(sym(2)), 8);
    let mw = m.alloc_wire(None, 8);
    let yw = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::Xor,
        None,
        vec![port(1, aw.0), port(2, bw.0), port(3, mw.0)],
        vec![],
        TypeId::INVALID,
    );
    m.alloc_cell(
        LIRCellKind::Not,
        None,
        vec![port(1, mw.0), port(2, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.logic_merge >= 1);
    let has_xnor = m.cells.iter().any(|c| c.kind == LIRCellKind::Xnor);
    assert!(has_xnor, "expected merged $xnor cell");
}

// -----------------------------------------------------------
// De Morgan blocked by multi-fanout
// -----------------------------------------------------------
#[test]
fn test_de_morgan_blocked_by_fanout() {
    let mut m = LIRModule::new(sym(0));
    let aw = m.alloc_wire(Some(sym(1)), 8);
    let bw = m.alloc_wire(Some(sym(2)), 8);
    let mw = m.alloc_wire(None, 8);
    let y1 = m.alloc_wire(None, 8);
    let y2 = m.alloc_wire(None, 8);
    // $and drives mw, consumed by $not AND another cell → fanout=2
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
    // Extra consumer of mw (different kind, not $not) → fanout > 1
    m.alloc_cell(
        LIRCellKind::Or,
        None,
        vec![port(1, mw.0), port(2, mw.0), port(3, y2.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    // The De Morgan merge ($not($and) → $nand) is blocked because
    // $and's output has fanout 2 (>1).
    // Note: CSE may still merge something else, so only check De Morgan.
    assert_eq!(stats.logic_merge, 0);
}

// -----------------------------------------------------------
// only $not without matching → no merge
// -----------------------------------------------------------
#[test]
fn test_not_alone_no_merge() {
    let mut m = LIRModule::new(sym(0));
    let aw = m.alloc_wire(Some(sym(1)), 8);
    let yw = m.alloc_wire(None, 8);
    m.alloc_cell(
        LIRCellKind::Not,
        None,
        vec![port(1, aw.0), port(2, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert_eq!(stats.logic_merge, 0);
}
