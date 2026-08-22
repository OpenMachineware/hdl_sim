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

//! Pass 2: Constant Folding
//!
//! When all input operands of an arithmetic/logic/comparison cell are
//! constants, evaluate the result at compile time and replace the cell
//! with a single $const.
//!
//! Also handles short-circuit cases:
//!   $and (x, $const(0))  →  $const(0)
//!   $or  (x, $const(all-ones)) -> $const(all-ones)

use crate::base::{SymbolId, TypeId};
use crate::lir::cell::{CellId, CellPort, LIRCellKind, ParamValue, WireId};
use crate::lir::module::LIRModule;

use super::{
    DeadCells, WireMap, all_ones_mask, apply_rewrites, build_driver_map,
    const_of, is_all_ones,
};

/// Run constant folding on a single module.
/// Returns the number of cells folded.
pub fn run(module: &mut LIRModule) -> u32 {
    let dm = build_driver_map(module);
    let mut wire_map = WireMap::default();
    let mut dead = DeadCells::default();
    // Deferred full folds: (cell_id, output_wire, width, value)
    let mut deferred_folds: Vec<(CellId, WireId, u32, i64)> = Vec::new();
    let mut count = 0u32;

    for cell in &module.cells {
        if dead.contains(&cell.id) {
            continue;
        }

        let out_wire = match cell.ports.last() {
            Some(p) => p.wire,
            None => continue,
        };

        let n_in = cell.ports.len().saturating_sub(1);
        if n_in == 0 {
            continue;
        }

        // Gather input consts.
        let consts: Vec<Option<(i64, u32)>> = cell.ports[..n_in]
            .iter()
            .map(|p| {
                dm.get(&p.wire)
                    .and_then(|&id| module.cell(id))
                    .and_then(const_of)
            })
            .collect();

        // Check short-circuit patterns first (partial const propagation).
        match &cell.kind {
            LIRCellKind::And => {
                for (i, cv) in consts.iter().enumerate() {
                    if let Some((v, _w)) = cv {
                        if *v == 0 {
                            wire_map.insert(out_wire, cell.ports[i].wire);
                            dead.insert(cell.id);
                            count += 1;
                            break;
                        }
                    }
                }
                if dead.contains(&cell.id) {
                    continue;
                }
            }
            LIRCellKind::Or => {
                for (i, cv) in consts.iter().enumerate() {
                    if let Some((v, w)) = cv {
                        if is_all_ones(*v, *w) {
                            wire_map.insert(out_wire, cell.ports[i].wire);
                            dead.insert(cell.id);
                            count += 1;
                            break;
                        }
                    }
                }
                if dead.contains(&cell.id) {
                    continue;
                }
            }
            _ => {}
        }

        // Full const folding: all inputs must be const.
        if consts.iter().any(|c| c.is_none()) {
            continue;
        }
        let vals: Vec<(i64, u32)> =
            consts.into_iter().map(|c| c.unwrap()).collect();

        let result = eval_binary_fold(&cell.kind, &vals);
        if let Some((value, width)) = result {
            deferred_folds.push((cell.id, out_wire, width, value));
            count += 1;
        }
    }

    // Apply deferred folds (creates new cells/wires, requires &mut).
    for (cell_id, out_wire, width, value) in deferred_folds {
        let new_wire = module.alloc_wire(None, width);
        module.alloc_cell(
            LIRCellKind::Const,
            None,
            vec![CellPort { name: SymbolId(0), wire: new_wire, range: None }],
            vec![
                (SymbolId(0), ParamValue::Int(width as i64)),
                (SymbolId(1), ParamValue::Int(value)),
            ],
            TypeId::INVALID,
        );
        wire_map.insert(out_wire, new_wire);
        dead.insert(cell_id);
    }

    // Apply rewrites.
    if count > 0 {
        apply_rewrites(module, &wire_map, &dead);
    }
    count
}

/// Evaluate a binary cell with all-const operands → Option<(result_value, width)>.
pub(crate) fn eval_binary_fold(
    kind: &LIRCellKind,
    vals: &[(i64, u32)],
) -> Option<(i64, u32)> {
    let width = vals.iter().map(|&(_, w)| w).max()?;
    if width > 63 {
        // Wider than i64 can represent — skip (correctness first).
        return None;
    }

    let a = vals[0].0;
    let b = vals.get(1).map(|v| v.0).unwrap_or(0);
    let mask = all_ones_mask(width);

    let result = match kind {
        // Arithmetic
        LIRCellKind::Add => a.wrapping_add(b) & mask,
        LIRCellKind::Sub => a.wrapping_sub(b) & mask,
        LIRCellKind::Mul => a.wrapping_mul(b) & mask,
        LIRCellKind::Div => {
            if b == 0 {
                return None;
            }
            a.wrapping_div(b) & mask
        }
        LIRCellKind::Mod => {
            if b == 0 {
                return None;
            }
            a.wrapping_rem(b) & mask
        }

        // Bitwise
        LIRCellKind::And => a & b,
        LIRCellKind::Or => a | b,
        LIRCellKind::Xor => a ^ b,

        // Comparison
        LIRCellKind::Eq => {
            if a == b {
                1
            } else {
                0
            }
        }
        LIRCellKind::Ne => {
            if a != b {
                1
            } else {
                0
            }
        }
        LIRCellKind::Lt => {
            if (a as u64) < (b as u64) {
                1
            } else {
                0
            }
        }
        LIRCellKind::Le => {
            if (a as u64) <= (b as u64) {
                1
            } else {
                0
            }
        }
        LIRCellKind::Gt => {
            if (a as u64) > (b as u64) {
                1
            } else {
                0
            }
        }
        LIRCellKind::Ge => {
            if (a as u64) >= (b as u64) {
                1
            } else {
                0
            }
        }

        // Shift
        LIRCellKind::Shl => {
            if b >= width as i64 {
                0
            } else {
                (a << b) & mask
            }
        }
        LIRCellKind::Shr => {
            if b >= width as i64 {
                0
            } else {
                ((a as u64) >> b) as i64
            }
        }
        LIRCellKind::SShr => {
            if b >= width as i64 {
                if a < 0 { mask } else { 0 }
            } else {
                a >> b
            }
        }

        // Mux: S selects A or B
        LIRCellKind::Mux => {
            if vals.len() >= 3 {
                if a == 0 { vals[1].0 } else { vals[2].0 }
            } else {
                return None;
            }
        }

        // Not
        LIRCellKind::Not => (!a) & mask,

        // Nand, Nor, Xnor
        LIRCellKind::Nand => !(a & b) & mask,
        LIRCellKind::Nor => !(a | b) & mask,
        LIRCellKind::Xnor => !(a ^ b) & mask,

        // Reduction: result is 1-bit
        LIRCellKind::ReduceAnd => {
            if (a & mask) == mask {
                1
            } else {
                0
            }
        }
        LIRCellKind::ReduceOr => {
            if (a & mask) != 0 {
                1
            } else {
                0
            }
        }
        LIRCellKind::ReduceXor => {
            let mut x = a & mask;
            x ^= x >> 32;
            x ^= x >> 16;
            x ^= x >> 8;
            x ^= x >> 4;
            x ^= x >> 2;
            x ^= x >> 1;
            (x & 1) as i64
        }

        // Concat: {a, b}
        LIRCellKind::Concat => {
            if vals.len() == 1 {
                return Some(vals[0]);
            }
            let total_width: u32 = vals.iter().map(|&(_, w)| w).sum();
            if total_width > 63 {
                return None;
            }
            let mut r: i64 = 0;
            for &(v, w) in vals.iter().rev() {
                r = (r << w) | (v & all_ones_mask(w));
            }
            r
        }

        // Unfolding cell kinds — no meaningful const fold.
        LIRCellKind::Dff | LIRCellKind::DLatch | LIRCellKind::Mem => {
            return None;
        }

        // Slice: A[offset+width-1 : offset]. Params needed.
        LIRCellKind::Slice => return None,

        // Pmux: variable arity, skip for now.
        LIRCellKind::Pmux => return None,

        // Const inside const-fold shouldn't happen.
        LIRCellKind::Const => return None,
    };

    Some((result, width))
}
