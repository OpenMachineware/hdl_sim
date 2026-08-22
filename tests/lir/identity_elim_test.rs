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

//! Integration tests for identity elimination pass.
//!
//! Tests edge cases beyond the unit tests already in `src/transform/netlist.rs`.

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
// sub 0 identity
// -----------------------------------------------------------
#[test]
fn test_sub_zero_identity() {
    let mut m = LIRModule::new(sym(0));
    let xw = m.alloc_wire(Some(sym(10)), 8);
    let (cw, _) = make_const(&mut m, 8, 0);
    let yw = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::Sub,
        None,
        vec![port(1, xw.0), port(2, cw.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.identity_elim >= 1);
}

// -----------------------------------------------------------
// shl 0 identity
// -----------------------------------------------------------
#[test]
fn test_shl_zero_identity() {
    let mut m = LIRModule::new(sym(0));
    let xw = m.alloc_wire(Some(sym(10)), 8);
    let (cw, _) = make_const(&mut m, 8, 0);
    let yw = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::Shl,
        None,
        vec![port(1, xw.0), port(2, cw.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.identity_elim >= 1);
}

// -----------------------------------------------------------
// shr 0 identity
// -----------------------------------------------------------
#[test]
fn test_shr_zero_identity() {
    let mut m = LIRModule::new(sym(0));
    let xw = m.alloc_wire(Some(sym(10)), 8);
    let (cw, _) = make_const(&mut m, 8, 0);
    let yw = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::Shr,
        None,
        vec![port(1, xw.0), port(2, cw.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.identity_elim >= 1);
}

// -----------------------------------------------------------
// sshr 0 identity
// -----------------------------------------------------------
#[test]
fn test_sshr_zero_identity() {
    let mut m = LIRModule::new(sym(0));
    let xw = m.alloc_wire(Some(sym(10)), 8);
    let (cw, _) = make_const(&mut m, 8, 0);
    let yw = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::SShr,
        None,
        vec![port(1, xw.0), port(2, cw.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.identity_elim >= 1);
}

// -----------------------------------------------------------
// mul 1 identity (B side)
// -----------------------------------------------------------
#[test]
fn test_mul_one_identity() {
    let mut m = LIRModule::new(sym(0));
    let xw = m.alloc_wire(Some(sym(10)), 8);
    let (cw, _) = make_const(&mut m, 8, 1);
    let yw = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::Mul,
        None,
        vec![port(1, xw.0), port(2, cw.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.identity_elim >= 1);
}

// -----------------------------------------------------------
// mul 0 identity (result is 0)
// -----------------------------------------------------------
#[test]
fn test_mul_zero_annihilate() {
    let mut m = LIRModule::new(sym(0));
    let xw = m.alloc_wire(Some(sym(10)), 8);
    let (cw, _) = make_const(&mut m, 8, 0);
    let yw = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::Mul,
        None,
        vec![port(1, xw.0), port(2, cw.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.identity_elim >= 1);
}

// -----------------------------------------------------------
// mul 1 identity (A side, commutative)
// -----------------------------------------------------------
#[test]
fn test_mul_one_commutative() {
    let mut m = LIRModule::new(sym(0));
    let (cw, _) = make_const(&mut m, 8, 1);
    let xw = m.alloc_wire(Some(sym(10)), 8);
    let yw = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::Mul,
        None,
        vec![port(1, cw.0), port(2, xw.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.identity_elim >= 1);
}

// -----------------------------------------------------------
// add 0 identity (A side, commutative)
// -----------------------------------------------------------
#[test]
fn test_add_zero_commutative() {
    let mut m = LIRModule::new(sym(0));
    let (cw, _) = make_const(&mut m, 8, 0);
    let xw = m.alloc_wire(Some(sym(10)), 8);
    let yw = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::Add,
        None,
        vec![port(1, cw.0), port(2, xw.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.identity_elim >= 1);
}

// -----------------------------------------------------------
// and all-ones identity (A side, commutative)
// -----------------------------------------------------------
#[test]
fn test_and_all_ones_commutative() {
    let mut m = LIRModule::new(sym(0));
    let (cw, _) = make_const(&mut m, 8, 0xFF);
    let xw = m.alloc_wire(Some(sym(10)), 8);
    let yw = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::And,
        None,
        vec![port(1, cw.0), port(2, xw.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.identity_elim >= 1);
}

// -----------------------------------------------------------
// and 0 annihilation (A side)
// -----------------------------------------------------------
#[test]
fn test_and_zero_annihilate_a() {
    let mut m = LIRModule::new(sym(0));
    let (cw, _) = make_const(&mut m, 8, 0);
    let xw = m.alloc_wire(Some(sym(10)), 8);
    let yw = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::And,
        None,
        vec![port(1, cw.0), port(2, xw.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.identity_elim >= 1);
}

// -----------------------------------------------------------
// or 0 identity (A side)
// -----------------------------------------------------------
#[test]
fn test_or_zero_commutative() {
    let mut m = LIRModule::new(sym(0));
    let (cw, _) = make_const(&mut m, 8, 0);
    let xw = m.alloc_wire(Some(sym(10)), 8);
    let yw = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::Or,
        None,
        vec![port(1, cw.0), port(2, xw.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.identity_elim >= 1);
}

// -----------------------------------------------------------
// xor 0 identity (A side)
// -----------------------------------------------------------
#[test]
fn test_xor_zero_commutative() {
    let mut m = LIRModule::new(sym(0));
    let (cw, _) = make_const(&mut m, 8, 0);
    let xw = m.alloc_wire(Some(sym(10)), 8);
    let yw = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::Xor,
        None,
        vec![port(1, cw.0), port(2, xw.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.identity_elim >= 1);
}

// -----------------------------------------------------------
// mux select=1 → B
// -----------------------------------------------------------
#[test]
fn test_mux_select_one() {
    let mut m = LIRModule::new(sym(0));
    let (sw, _) = make_const(&mut m, 1, 1);
    let aw = m.alloc_wire(Some(sym(1)), 8);
    let bw = m.alloc_wire(Some(sym(2)), 8);
    let yw = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::Mux,
        None,
        vec![port(1, sw.0), port(2, aw.0), port(3, bw.0), port(4, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.identity_elim >= 1);
}

// -----------------------------------------------------------
// concat with identical inputs → single wire
// -----------------------------------------------------------
#[test]
fn test_concat_identical_inputs() {
    let mut m = LIRModule::new(sym(0));
    let xw = m.alloc_wire(Some(sym(10)), 4);
    let yw = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::Concat,
        None,
        vec![port(1, xw.0), port(2, xw.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.identity_elim >= 1);
}

// -----------------------------------------------------------
// chain: identity on a port-wire should survive dead_cell
// -----------------------------------------------------------
#[test]
fn test_identity_chain_on_port() {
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
    // Port should still be there (rewritten to xw via identity_elim).
    assert!(m.ports.len() >= 1, "port should survive");
}

// -----------------------------------------------------------
// non-identity: no constant → nothing to eliminate
// -----------------------------------------------------------
#[test]
fn test_no_identity_for_non_const() {
    let mut m = LIRModule::new(sym(0));
    let aw = m.alloc_wire(Some(sym(1)), 8);
    let bw = m.alloc_wire(Some(sym(2)), 8);
    let yw = m.alloc_wire(None, 8);
    m.alloc_cell(
        LIRCellKind::Add,
        None,
        vec![port(1, aw.0), port(2, bw.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert_eq!(stats.identity_elim, 0);
}
