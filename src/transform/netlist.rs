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

//! Netlist-level LIR optimization passes.
//!
//! Each pass is implemented in its own file under `netlist/`.
//!
//! Pass pipeline:
//!   1. identity_elim  — x+0→x, x*1→x, mux(const,...)→wire, etc.
//!   2. const_fold     — compile-time evaluation of constant expressions
//!   3. logic_merge    — De Morgan: $not($and)→$nand, $not($not)→wire
//!   4. cse            — common sub-expression elimination by hashing
//!   5. dead_cell      — remove cells/wires with zero fanout
//!   6. identity_elim  — tail call (cleanup after previous passes)
//!   7. dead_cell      — tail call (cleanup after previous passes)
//!
//! Entry point: [`run_lir_passes`]

use rustc_hash::FxHashMap;

use crate::lir::cell::{CellId, LIRCellKind, WireId};
use crate::lir::module::LIRModule;

pub(crate) mod const_fold;
pub(crate) mod cse;
pub(crate) mod dead_cell;
pub(crate) mod identity_elim;
pub(crate) mod logic_merge;

// Re-export pass entry points for test convenience.
#[allow(unused_imports)]
pub(crate) use self::{
    const_fold::run as run_const_fold, cse::run as run_cse,
    dead_cell::run as run_dead_cell, identity_elim::run as run_identity_elim,
    logic_merge::run as run_logic_merge,
};

/// Aggregate statistics for one pass invocation.
#[derive(Debug, Clone, Default)]
pub struct LIRPassStats {
    /// Identity eliminations.
    pub identity_elim: u32,
    /// Const folds.
    pub const_fold: u32,
    /// Dead cells removed.
    pub dead_cells: u32,
    /// Dead wires removed.
    pub dead_wires: u32,
    /// Logic merges.
    pub logic_merge: u32,
    /// CSE merges.
    pub cse: u32,
}

// ---- shared types ----

type WireMap = FxHashMap<WireId, WireId>;
type DeadCells = rustc_hash::FxHashSet<CellId>;
type DriverMap = FxHashMap<WireId, CellId>;
type FanoutMap = FxHashMap<WireId, u32>;

// ---- analysis helpers ----

/// Build a map: wire → CellId of its driver.
/// Only considers each cell's last port (the output).
fn build_driver_map(module: &LIRModule) -> DriverMap {
    let mut dm = DriverMap::default();
    for cell in &module.cells {
        if let Some(port) = cell.ports.last() {
            dm.insert(port.wire, cell.id);
        }
    }
    dm
}

/// Build a fanout map: wire → number of cells that read it.
/// Counts only input ports (all but the last), not output.
fn build_fanout(module: &LIRModule) -> FanoutMap {
    let mut fo = FanoutMap::default();
    for cell in &module.cells {
        let n_in = cell.ports.len().saturating_sub(1);
        for port in &cell.ports[..n_in] {
            *fo.entry(port.wire).or_insert(0) += 1;
        }
    }
    fo
}

/// Extract (value, width) from a $const cell.
fn const_of(cell: &crate::lir::cell::LIRCell) -> Option<(i64, u32)> {
    if cell.kind != LIRCellKind::Const {
        return None;
    }
    let mut width: Option<u32> = None;
    let mut value: Option<i64> = None;
    for (_, pv) in &cell.params {
        match pv {
            crate::lir::cell::ParamValue::Int(v) => {
                if width.is_none() {
                    width = Some(*v as u32);
                } else {
                    value = Some(*v);
                }
            }
            _ => {}
        }
    }
    match (width, value) {
        (Some(w), Some(v)) => Some((v, w)),
        _ => None,
    }
}

/// Return the all-ones mask for a given bit-width.
/// For width ≥ 64, returns full u64::MAX (caller must check width).
fn all_ones_mask(width: u32) -> i64 {
    if width >= 64 {
        -1i64
    } else if width == 0 {
        0
    } else {
        (1i64 << width) - 1
    }
}

/// True when the const value fills all its bits with 1.
fn is_all_ones(value: i64, width: u32) -> bool {
    value == all_ones_mask(width)
}

// ---- compaction / rewrite utilities ----

/// Compact cells after deletion: re-index so that `CellId ≡ Vec index`.
fn compact_cells(module: &mut LIRModule) {
    for (i, cell) in module.cells.iter_mut().enumerate() {
        cell.id = CellId(i as u32);
    }
    module.next_cell_id = module.cells.len() as u32;
}

/// Apply wire redirections and remove dead cells from a module.
///
/// `wire_map`: old wire → replacement wire
/// `dead`: set of CellIds to purge
///
/// Returns the number of cells removed.
fn apply_rewrites(
    module: &mut LIRModule,
    wire_map: &WireMap,
    dead: &DeadCells,
) -> u32 {
    if wire_map.is_empty() && dead.is_empty() {
        return 0;
    }

    // 1. Rewrite all cell port connections.
    for cell in &mut module.cells {
        for port in &mut cell.ports {
            if let Some(&new_wire) = wire_map.get(&port.wire) {
                port.wire = new_wire;
            }
        }
    }

    // 2. Rewrite port wires.
    for port in &mut module.ports {
        if let Some(&new_wire) = wire_map.get(&port.wire) {
            port.wire = new_wire;
        }
    }

    // 3. Rewrite instance connections.
    for inst in &mut module.instances {
        for (wire, _) in &mut inst.connections {
            if let Some(&new_wire) = wire_map.get(wire) {
                *wire = new_wire;
            }
        }
    }

    // 4. Purge dead cells.
    let before = module.cells.len();
    module.cells.retain(|c| !dead.contains(&c.id));
    compact_cells(module);
    (before - module.cells.len()) as u32
}

// ---- public API ----

/// Run the full LIR netlist optimization pipeline.
///
/// Returns aggregate statistics.
pub fn run_lir_passes(module: &mut LIRModule) -> LIRPassStats {
    let mut stats = LIRPassStats::default();

    // Phase 1: identity_elim
    stats.identity_elim += identity_elim::run(module);

    // Phase 2: const_fold
    stats.const_fold += const_fold::run(module);

    // Phase 3: logic_merge
    stats.logic_merge += logic_merge::run(module);

    // Phase 4: cse (needs cells alive, runs before dead_cell)
    stats.cse += cse::run(module);

    // Phase 5: dead_cell (cleans up after all above)
    let (cells, wires) = dead_cell::run(module);
    stats.dead_cells += cells;
    stats.dead_wires += wires;

    // Phase 6-7: tail cleanup
    stats.identity_elim += identity_elim::run(module);
    let (cells, wires) = dead_cell::run(module);
    stats.dead_cells += cells;
    stats.dead_wires += wires;

    stats
}

// ---- tests ----

#[cfg(test)]
#[allow(unused_variables)]
mod tests {
    use super::*;
    use crate::base::SymbolId;
    use crate::lir::module::PortDirection;

    fn sym(id: u32) -> SymbolId {
        SymbolId(id)
    }

    fn wire(id: u32) -> WireId {
        WireId(id)
    }

    #[allow(unused)]
    fn port(name: u32, wid: u32) -> crate::lir::cell::CellPort {
        crate::lir::cell::CellPort {
            name: sym(name),
            wire: wire(wid),
            range: None,
        }
    }

    // ----------------------------------------------------------------
    // identity_elim
    // ----------------------------------------------------------------

    #[test]
    fn test_add_zero_identity() {
        let mut m = LIRModule::new(sym(0));
        // $add (a, $const(0)) → a
        let cw = m.alloc_wire(None, 8); // const(0) wire
        m.alloc_cell(
            LIRCellKind::Const,
            None,
            vec![port(0, 0)], // wire(0) = cw after rewind
            vec![
                (sym(0), crate::lir::cell::ParamValue::Int(8)),
                (sym(1), crate::lir::cell::ParamValue::Int(0)),
            ],
            crate::base::TypeId::INVALID,
        );
        let aw = m.alloc_wire(Some(sym(1)), 8);
        let yw = m.alloc_wire(None, 8);
        m.alloc_cell(
            LIRCellKind::Add,
            None,
            vec![port(1, 1), port(2, 0), port(3, 2)],
            vec![],
            crate::base::TypeId::INVALID,
        );

        let n = run_identity_elim(&mut m);
        assert_eq!(n, 1);
    }

    #[test]
    fn test_mux_const_select() {
        let mut m = LIRModule::new(sym(0));
        // $mux ($const(0), a, b) → a
        let cw = m.alloc_wire(None, 1); // wire(0) = const(0)
        m.alloc_cell(
            LIRCellKind::Const,
            None,
            vec![port(0, 0)],
            vec![
                (sym(0), crate::lir::cell::ParamValue::Int(1)),
                (sym(1), crate::lir::cell::ParamValue::Int(0)),
            ],
            crate::base::TypeId::INVALID,
        );
        let aw = m.alloc_wire(Some(sym(1)), 8);
        let bw = m.alloc_wire(Some(sym(2)), 8);
        let yw = m.alloc_wire(None, 8);
        m.alloc_cell(
            LIRCellKind::Mux,
            None,
            vec![port(1, 0), port(2, 1), port(3, 2), port(4, 3)],
            vec![],
            crate::base::TypeId::INVALID,
        );

        let n = run_identity_elim(&mut m);
        assert_eq!(n, 1);
    }

    #[test]
    fn test_single_concat() {
        let mut m = LIRModule::new(sym(0));
        // $concat (a) → a
        let aw = m.alloc_wire(Some(sym(1)), 8);
        let yw = m.alloc_wire(None, 8);
        m.alloc_cell(
            LIRCellKind::Concat,
            None,
            vec![port(1, 0), port(2, 1)],
            vec![],
            crate::base::TypeId::INVALID,
        );

        let n = run_identity_elim(&mut m);
        assert_eq!(n, 1);
    }

    #[test]
    fn test_and_all_ones() {
        let mut m = LIRModule::new(sym(0));
        // $and (x, $const(all-ones)) -> x
        let cw = m.alloc_wire(None, 8);
        m.alloc_cell(
            LIRCellKind::Const,
            None,
            vec![port(0, 0)],
            vec![
                (sym(0), crate::lir::cell::ParamValue::Int(8)),
                (sym(1), crate::lir::cell::ParamValue::Int(0xFF)),
            ],
            crate::base::TypeId::INVALID,
        );
        let xw = m.alloc_wire(Some(sym(10)), 8);
        let yw = m.alloc_wire(None, 8);
        m.alloc_cell(
            LIRCellKind::And,
            None,
            vec![port(1, 1), port(2, 0), port(3, 2)],
            vec![],
            crate::base::TypeId::INVALID,
        );

        let n = run_identity_elim(&mut m);
        assert_eq!(n, 1);
    }

    // ----------------------------------------------------------------
    // const_fold
    // ----------------------------------------------------------------

    #[test]
    fn test_fold_add_consts() {
        let mut m = LIRModule::new(sym(0));
        // $add ($const(3), $const(4)) → $const(7)
        let c3 = m.alloc_wire(None, 8);
        m.alloc_cell(
            LIRCellKind::Const,
            None,
            vec![port(0, 0)],
            vec![
                (sym(0), crate::lir::cell::ParamValue::Int(8)),
                (sym(1), crate::lir::cell::ParamValue::Int(3)),
            ],
            crate::base::TypeId::INVALID,
        );
        let c4 = m.alloc_wire(None, 8);
        m.alloc_cell(
            LIRCellKind::Const,
            None,
            vec![port(0, 1)],
            vec![
                (sym(0), crate::lir::cell::ParamValue::Int(8)),
                (sym(1), crate::lir::cell::ParamValue::Int(4)),
            ],
            crate::base::TypeId::INVALID,
        );
        let yw = m.alloc_wire(None, 8);
        m.alloc_cell(
            LIRCellKind::Add,
            None,
            vec![port(1, 0), port(2, 1), port(3, 2)],
            vec![],
            crate::base::TypeId::INVALID,
        );

        let n = run_const_fold(&mut m);
        assert_eq!(n, 1);
    }

    #[test]
    fn test_fold_and_short_circuit() {
        let mut m = LIRModule::new(sym(0));
        // $and (x, $const(0)) → $const(0)
        let c0 = m.alloc_wire(None, 8);
        m.alloc_cell(
            LIRCellKind::Const,
            None,
            vec![port(0, 0)],
            vec![
                (sym(0), crate::lir::cell::ParamValue::Int(8)),
                (sym(1), crate::lir::cell::ParamValue::Int(0)),
            ],
            crate::base::TypeId::INVALID,
        );
        let xw = m.alloc_wire(Some(sym(10)), 8);
        let yw = m.alloc_wire(None, 8);
        m.alloc_cell(
            LIRCellKind::And,
            None,
            vec![port(1, 1), port(2, 0), port(3, 2)],
            vec![],
            crate::base::TypeId::INVALID,
        );

        let n = run_const_fold(&mut m);
        assert_eq!(n, 1);
    }

    // ----------------------------------------------------------------
    // dead_cell
    // ----------------------------------------------------------------

    #[test]
    fn test_dead_cell_elimination() {
        let mut m = LIRModule::new(sym(0));
        // Cell with zero-fanout output → dead
        let xw = m.alloc_wire(None, 8);
        let yw = m.alloc_wire(None, 8);
        m.alloc_cell(
            LIRCellKind::Not,
            None,
            vec![port(0, 0), port(1, 1)],
            vec![],
            crate::base::TypeId::INVALID,
        );

        let (c, w) = run_dead_cell(&mut m);
        assert!(c > 0);
    }

    // ----------------------------------------------------------------
    // logic_merge
    // ----------------------------------------------------------------

    #[test]
    fn test_double_not() {
        let mut m = LIRModule::new(sym(0));
        // $not ($not (x)) → x
        let xw = m.alloc_wire(Some(sym(10)), 8);
        let mw = m.alloc_wire(None, 8); // middle wire
        let yw = m.alloc_wire(None, 8);
        m.alloc_cell(
            LIRCellKind::Not,
            None,
            vec![port(0, 0), port(1, 1)],
            vec![],
            crate::base::TypeId::INVALID,
        );
        m.alloc_cell(
            LIRCellKind::Not,
            None,
            vec![port(0, 1), port(1, 2)],
            vec![],
            crate::base::TypeId::INVALID,
        );

        let n = run_logic_merge(&mut m);
        assert_eq!(n, 1);
    }

    #[test]
    fn test_de_morgan_nand() {
        let mut m = LIRModule::new(sym(0));
        // $not ($and (a, b)) → $nand (a, b)
        let aw = m.alloc_wire(Some(sym(1)), 8);
        let bw = m.alloc_wire(Some(sym(2)), 8);
        let mw = m.alloc_wire(None, 8);
        let yw = m.alloc_wire(None, 8);
        m.alloc_cell(
            LIRCellKind::And,
            None,
            vec![port(0, 0), port(1, 1), port(2, 2)],
            vec![],
            crate::base::TypeId::INVALID,
        );
        m.alloc_cell(
            LIRCellKind::Not,
            None,
            vec![port(0, 2), port(1, 3)],
            vec![],
            crate::base::TypeId::INVALID,
        );

        let n = run_logic_merge(&mut m);
        assert_eq!(n, 1);
    }

    // ----------------------------------------------------------------
    // cse
    // ----------------------------------------------------------------

    #[test]
    fn test_cse_duplicate_add() {
        let mut m = LIRModule::new(sym(0));
        // Two identical $add(a, b) → merge into one
        let aw = m.alloc_wire(Some(sym(1)), 8);
        let bw = m.alloc_wire(Some(sym(2)), 8);
        let y1 = m.alloc_wire(None, 8);
        let y2 = m.alloc_wire(None, 8);
        m.alloc_cell(
            LIRCellKind::Add,
            None,
            vec![port(0, 0), port(1, 1), port(2, 2)],
            vec![],
            crate::base::TypeId::INVALID,
        );
        m.alloc_cell(
            LIRCellKind::Add,
            None,
            vec![port(0, 0), port(1, 1), port(2, 3)],
            vec![],
            crate::base::TypeId::INVALID,
        );

        let n = run_cse(&mut m);
        assert_eq!(n, 1);
    }

    // ----------------------------------------------------------------
    // full pipeline
    // ----------------------------------------------------------------

    #[test]
    fn test_full_pipeline_empty_module() {
        let mut m = LIRModule::new(sym(0));
        let stats = run_lir_passes(&mut m);
        assert_eq!(stats.identity_elim, 0);
        assert_eq!(stats.const_fold, 0);
        assert_eq!(stats.dead_cells, 0);
        assert_eq!(stats.dead_wires, 0);
        assert_eq!(stats.logic_merge, 0);
        assert_eq!(stats.cse, 0);
        assert_eq!(m.cells.len(), 0);
    }

    #[test]
    fn test_cascade_identity_then_dead() {
        let mut m = LIRModule::new(sym(0));
        // $add ($add (x, 0), 0) → after identity + dead → just x
        let xw = m.alloc_wire(Some(sym(10)), 8);
        // const(0) #1
        let cw1 = m.alloc_wire(None, 8);
        m.alloc_cell(
            LIRCellKind::Const,
            None,
            vec![port(0, 0)],
            vec![
                (sym(0), crate::lir::cell::ParamValue::Int(8)),
                (sym(1), crate::lir::cell::ParamValue::Int(0)),
            ],
            crate::base::TypeId::INVALID,
        );
        // const(0) #2
        let cw2 = m.alloc_wire(None, 8);
        m.alloc_cell(
            LIRCellKind::Const,
            None,
            vec![port(0, 1)],
            vec![
                (sym(0), crate::lir::cell::ParamValue::Int(8)),
                (sym(1), crate::lir::cell::ParamValue::Int(0)),
            ],
            crate::base::TypeId::INVALID,
        );
        // inner add: x + const(0)
        let inner_y = m.alloc_wire(None, 8);
        m.alloc_cell(
            LIRCellKind::Add,
            None,
            vec![port(1, 2), port(2, 0), port(3, 3)],
            vec![],
            crate::base::TypeId::INVALID,
        );
        // outer add: inner_y + const(0) #2
        let outer_y = m.alloc_wire(None, 8);
        m.add_port(sym(0), PortDirection::Output, outer_y); // mark as port so dead_cell keeps it
        m.alloc_cell(
            LIRCellKind::Add,
            None,
            vec![port(1, 3), port(2, 1), port(3, 4)],
            vec![],
            crate::base::TypeId::INVALID,
        );

        let stats = run_lir_passes(&mut m);
        assert!(stats.identity_elim > 0);
    }
}
