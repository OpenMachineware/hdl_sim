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

//! Integration tests for constant folding pass.
//!
//! Covers wide vectors, division, comparison, reduction operators, etc.
//! Note: after the full pipeline, cells without fanout are removed
//! by dead_cell, so we attach ports to output wires where we want
//! to inspect the final cell state.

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
// sub const fold
// -----------------------------------------------------------
#[test]
fn test_fold_sub_consts() {
    let mut m = LIRModule::new(sym(0));
    let (a, _) = make_const(&mut m, 8, 10);
    let (b, _) = make_const(&mut m, 8, 3);
    let yw = m.alloc_wire(None, 8);
    m.alloc_cell(
        LIRCellKind::Sub,
        None,
        vec![port(1, a.0), port(2, b.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.const_fold >= 1);
}

// -----------------------------------------------------------
// mul const fold → 6*7=42
// -----------------------------------------------------------
#[test]
fn test_fold_mul_consts() {
    let mut m = LIRModule::new(sym(0));
    let (a, _) = make_const(&mut m, 8, 6);
    let (b, _) = make_const(&mut m, 8, 7);
    let yw = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::Mul,
        None,
        vec![port(1, a.0), port(2, b.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.const_fold >= 1);
    // The result const(42) survives because yw is a port.
    let has42 = m.cells.iter().any(|c| {
        c.kind == LIRCellKind::Const
            && c.params.iter().any(|(_, v)| *v == ParamValue::Int(42))
    });
    assert!(
        has42,
        "expected a const cell with value 42; cells: {:?}",
        m.cells.iter().map(|c| &c.params).collect::<Vec<_>>()
    );
}

// -----------------------------------------------------------
// div const fold
// -----------------------------------------------------------
#[test]
fn test_fold_div_consts() {
    let mut m = LIRModule::new(sym(0));
    let (a, _) = make_const(&mut m, 8, 20);
    let (b, _) = make_const(&mut m, 8, 4);
    let yw = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::Div,
        None,
        vec![port(1, a.0), port(2, b.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.const_fold >= 1);
    let has5 = m.cells.iter().any(|c| {
        c.kind == LIRCellKind::Const
            && c.params.iter().any(|(_, v)| *v == ParamValue::Int(5))
    });
    assert!(has5, "expected 20/4=5");
}

// -----------------------------------------------------------
// mod const fold
// -----------------------------------------------------------
#[test]
fn test_fold_mod_consts() {
    let mut m = LIRModule::new(sym(0));
    let (a, _) = make_const(&mut m, 8, 20);
    let (b, _) = make_const(&mut m, 8, 6);
    let yw = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::Mod,
        None,
        vec![port(1, a.0), port(2, b.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.const_fold >= 1);
    let has2 = m.cells.iter().any(|c| {
        c.kind == LIRCellKind::Const
            && c.params.iter().any(|(_, v)| *v == ParamValue::Int(2))
    });
    assert!(has2, "expected 20%6=2");
}

// -----------------------------------------------------------
// div by zero → skipped (safe)
// -----------------------------------------------------------
#[test]
fn test_fold_div_by_zero_skipped() {
    let mut m = LIRModule::new(sym(0));
    let (a, _) = make_const(&mut m, 8, 10);
    let (b, _) = make_const(&mut m, 8, 0);
    let yw = m.alloc_wire(None, 8);
    m.alloc_cell(
        LIRCellKind::Div,
        None,
        vec![port(1, a.0), port(2, b.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert_eq!(stats.const_fold, 0);
}

// -----------------------------------------------------------
// and const fold
// -----------------------------------------------------------
#[test]
fn test_fold_and_consts() {
    let mut m = LIRModule::new(sym(0));
    let (a, _) = make_const(&mut m, 8, 0xF0);
    let (b, _) = make_const(&mut m, 8, 0x0F);
    let yw = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::And,
        None,
        vec![port(1, a.0), port(2, b.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.const_fold >= 1);
    // 0xF0 & 0x0F = 0
    let has0 = m.cells.iter().any(|c| {
        c.kind == LIRCellKind::Const
            && c.params.iter().any(|(_, v)| *v == ParamValue::Int(0))
    });
    assert!(has0, "expected 0xF0 & 0x0F = 0");
}

// -----------------------------------------------------------
// or const fold
// -----------------------------------------------------------
#[test]
fn test_fold_or_consts() {
    let mut m = LIRModule::new(sym(0));
    let (a, _) = make_const(&mut m, 8, 0xF0);
    let (b, _) = make_const(&mut m, 8, 0x0F);
    let yw = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::Or,
        None,
        vec![port(1, a.0), port(2, b.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.const_fold >= 1);
    // 0xF0 | 0x0F = 0xFF
    let has_ff = m.cells.iter().any(|c| {
        c.kind == LIRCellKind::Const
            && c.params.iter().any(|(_, v)| *v == ParamValue::Int(0xFF))
    });
    assert!(has_ff, "expected 0xF0 | 0x0F = 0xFF");
}

// -----------------------------------------------------------
// xor const fold
// -----------------------------------------------------------
#[test]
fn test_fold_xor_consts() {
    let mut m = LIRModule::new(sym(0));
    let (a, _) = make_const(&mut m, 8, 0xAA);
    let (b, _) = make_const(&mut m, 8, 0x55);
    let yw = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::Xor,
        None,
        vec![port(1, a.0), port(2, b.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.const_fold >= 1);
    // 0xAA ^ 0x55 = 0xFF
    let has_ff = m.cells.iter().any(|c| {
        c.kind == LIRCellKind::Const
            && c.params.iter().any(|(_, v)| *v == ParamValue::Int(0xFF))
    });
    assert!(has_ff, "expected 0xAA ^ 0x55 = 0xFF");
}

// -----------------------------------------------------------
// eq const fold (true)
// -----------------------------------------------------------
#[test]
fn test_fold_eq_true() {
    let mut m = LIRModule::new(sym(0));
    let (a, _) = make_const(&mut m, 8, 42);
    let (b, _) = make_const(&mut m, 8, 42);
    let yw = m.alloc_wire(None, 1);
    m.add_port(sym(50), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::Eq,
        None,
        vec![port(1, a.0), port(2, b.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.const_fold >= 1);
    let has1 = m.cells.iter().any(|c| {
        c.kind == LIRCellKind::Const
            && c.params.iter().any(|(_, v)| *v == ParamValue::Int(1))
    });
    assert!(has1, "expected 42==42 → 1");
}

// -----------------------------------------------------------
// eq const fold (false)
// -----------------------------------------------------------
#[test]
fn test_fold_eq_false() {
    let mut m = LIRModule::new(sym(0));
    let (a, _) = make_const(&mut m, 8, 1);
    let (b, _) = make_const(&mut m, 8, 2);
    let yw = m.alloc_wire(None, 1);
    m.add_port(sym(50), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::Eq,
        None,
        vec![port(1, a.0), port(2, b.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.const_fold >= 1);
    let has0 = m.cells.iter().any(|c| {
        c.kind == LIRCellKind::Const
            && c.params.iter().any(|(_, v)| *v == ParamValue::Int(0))
    });
    assert!(has0, "expected 1==2 → 0");
}

// -----------------------------------------------------------
// ne const fold
// -----------------------------------------------------------
#[test]
fn test_fold_ne_consts() {
    let mut m = LIRModule::new(sym(0));
    let (a, _) = make_const(&mut m, 8, 1);
    let (b, _) = make_const(&mut m, 8, 2);
    let yw = m.alloc_wire(None, 1);
    m.add_port(sym(50), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::Ne,
        None,
        vec![port(1, a.0), port(2, b.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.const_fold >= 1);
    let has1 = m.cells.iter().any(|c| {
        c.kind == LIRCellKind::Const
            && c.params.iter().any(|(_, v)| *v == ParamValue::Int(1))
    });
    assert!(has1, "expected 1!=2 → 1");
}

// -----------------------------------------------------------
// unsigned comparison const fold (Lt)
// -----------------------------------------------------------
#[test]
fn test_fold_lt_unsigned() {
    let mut m = LIRModule::new(sym(0));
    let (a, _) = make_const(&mut m, 8, 5);
    let (b, _) = make_const(&mut m, 8, 10);
    let yw = m.alloc_wire(None, 1);
    m.add_port(sym(50), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::Lt,
        None,
        vec![port(1, a.0), port(2, b.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.const_fold >= 1);
    let has1 = m.cells.iter().any(|c| {
        c.kind == LIRCellKind::Const
            && c.params.iter().any(|(_, v)| *v == ParamValue::Int(1))
    });
    assert!(has1, "expected 5<10 → 1");
}

// -----------------------------------------------------------
// not const fold
// -----------------------------------------------------------
#[test]
fn test_fold_not() {
    let mut m = LIRModule::new(sym(0));
    let (a, _) = make_const(&mut m, 8, 0x0F);
    let yw = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::Not,
        None,
        vec![port(1, a.0), port(2, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.const_fold >= 1);
    // ~0x0F = 0xF0 on 8 bits
    let has_f0 = m.cells.iter().any(|c| {
        c.kind == LIRCellKind::Const
            && c.params.iter().any(|(_, v)| *v == ParamValue::Int(0xF0))
    });
    assert!(has_f0, "expected ~0x0F = 0xF0");
}

// -----------------------------------------------------------
// and short-circuit with non-const
// -----------------------------------------------------------
#[test]
fn test_fold_and_short_circuit_with_nonconst() {
    let mut m = LIRModule::new(sym(0));
    let xw = m.alloc_wire(Some(sym(10)), 8);
    let (cw, _) = make_const(&mut m, 8, 0);
    let yw = m.alloc_wire(None, 8);
    m.alloc_cell(
        LIRCellKind::And,
        None,
        vec![port(1, xw.0), port(2, cw.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    // Could be folded by either const_fold (short-circuit) or identity_elim (and 0 annihilation)
    assert!(stats.const_fold >= 1 || stats.identity_elim >= 1);
}

// -----------------------------------------------------------
// or short-circuit with non-const and all-ones
// -----------------------------------------------------------
#[test]
fn test_fold_or_all_ones_short_circuit() {
    let mut m = LIRModule::new(sym(0));
    let xw = m.alloc_wire(Some(sym(10)), 8);
    let (cw, _) = make_const(&mut m, 8, 0xFF);
    let yw = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::Or,
        None,
        vec![port(1, xw.0), port(2, cw.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.const_fold >= 1);
}

// -----------------------------------------------------------
// mux const fold
// -----------------------------------------------------------
#[test]
fn test_fold_mux_const() {
    let mut m = LIRModule::new(sym(0));
    let (sw, _) = make_const(&mut m, 1, 0);
    let (a, _) = make_const(&mut m, 8, 10);
    let (b, _) = make_const(&mut m, 8, 20);
    let yw = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::Mux,
        None,
        vec![port(1, sw.0), port(2, a.0), port(3, b.0), port(4, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    // Either identity_elim (mux const select → wire) or const_fold should handle this.
    assert!(stats.identity_elim >= 1 || stats.const_fold >= 1);
}

// -----------------------------------------------------------
// nand const fold
// -----------------------------------------------------------
#[test]
fn test_fold_nand() {
    let mut m = LIRModule::new(sym(0));
    let (a, _) = make_const(&mut m, 8, 0xF0);
    let (b, _) = make_const(&mut m, 8, 0x0F);
    let yw = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::Nand,
        None,
        vec![port(1, a.0), port(2, b.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.const_fold >= 1);
    // ~(0xF0 & 0x0F) = ~0x00 = 0xFF
    let has_ff = m.cells.iter().any(|c| {
        c.kind == LIRCellKind::Const
            && c.params.iter().any(|(_, v)| *v == ParamValue::Int(0xFF))
    });
    assert!(has_ff, "expected ~(0xF0 & 0x0F) = 0xFF");
}

// -----------------------------------------------------------
// nor const fold
// -----------------------------------------------------------
#[test]
fn test_fold_nor() {
    let mut m = LIRModule::new(sym(0));
    let (a, _) = make_const(&mut m, 8, 0x00);
    let (b, _) = make_const(&mut m, 8, 0x00);
    let yw = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::Nor,
        None,
        vec![port(1, a.0), port(2, b.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.const_fold >= 1);
    // ~(0 | 0) = ~0 = 0xFF
    let has_ff = m.cells.iter().any(|c| {
        c.kind == LIRCellKind::Const
            && c.params.iter().any(|(_, v)| *v == ParamValue::Int(0xFF))
    });
    assert!(has_ff, "expected ~(0 | 0) = 0xFF");
}

// -----------------------------------------------------------
// reduction and (all ones) → true
// -----------------------------------------------------------
#[test]
fn test_fold_reduce_and_all_ones() {
    let mut m = LIRModule::new(sym(0));
    let (a, _) = make_const(&mut m, 8, 0xFF);
    let yw = m.alloc_wire(None, 1);
    m.alloc_cell(
        LIRCellKind::ReduceAnd,
        None,
        vec![port(1, a.0), port(2, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.const_fold >= 1);
}

// -----------------------------------------------------------
// reduction or (non-zero) → true
// -----------------------------------------------------------
#[test]
fn test_fold_reduce_or_nonzero() {
    let mut m = LIRModule::new(sym(0));
    let (a, _) = make_const(&mut m, 8, 0x10);
    let yw = m.alloc_wire(None, 1);
    m.alloc_cell(
        LIRCellKind::ReduceOr,
        None,
        vec![port(1, a.0), port(2, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.const_fold >= 1);
}

// -----------------------------------------------------------
// >63 bit width skipped (safety)
// -----------------------------------------------------------
#[test]
fn test_fold_wide_skipped() {
    let mut m = LIRModule::new(sym(0));
    let (a, _) = make_const(&mut m, 64, 1);
    let (b, _) = make_const(&mut m, 64, 2);
    let yw = m.alloc_wire(None, 64);
    m.alloc_cell(
        LIRCellKind::Add,
        None,
        vec![port(1, a.0), port(2, b.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert_eq!(stats.const_fold, 0, "wide consts should not be folded");
}

// -----------------------------------------------------------
// shl const fold
// -----------------------------------------------------------
#[test]
fn test_fold_shift() {
    let mut m = LIRModule::new(sym(0));
    let (a, _) = make_const(&mut m, 8, 1);
    let (b, _) = make_const(&mut m, 8, 3);
    let yw = m.alloc_wire(None, 8);
    m.add_port(sym(50), PortDirection::Output, yw);
    m.alloc_cell(
        LIRCellKind::Shl,
        None,
        vec![port(1, a.0), port(2, b.0), port(3, yw.0)],
        vec![],
        TypeId::INVALID,
    );

    let stats = hdlsim::transform::run_lir_passes(&mut m);
    assert!(stats.const_fold >= 1);
    // 1 << 3 = 8
    let has8 = m.cells.iter().any(|c| {
        c.kind == LIRCellKind::Const
            && c.params.iter().any(|(_, v)| *v == ParamValue::Int(8))
    });
    assert!(has8, "expected 1<<3=8");
}
