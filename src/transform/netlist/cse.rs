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

//! Pass 5: Common Sub-Expression Elimination (CSE)
//!
//! Hash each cell by (kind, sorted input wires with ranges, params).
//! When two cells produce identical results, merge them:
//! redirect the second's output wire → first's output wire, delete second.

use rustc_hash::FxHashMap;

use crate::lir::cell::{CellId, LIRCell, LIRCellKind, ParamValue, WireId};
use crate::lir::module::LIRModule;

use super::{DeadCells, WireMap, apply_rewrites};

/// Run CSE on a single module.
/// Returns the number of duplicate cells merged.
pub fn run(module: &mut LIRModule) -> u32 {
    let mut wire_map = WireMap::default();
    let mut dead = DeadCells::default();
    let mut seen: FxHashMap<CSEKey, (CellId, WireId)> = FxHashMap::default();
    let mut count = 0u32;

    for cell in &module.cells {
        // Don't CSE const cells (identity_elim / const_fold handles those).
        if cell.kind == LIRCellKind::Const {
            // Still deduplicate identical consts.
            let key = cse_key(cell);
            if let Some(&(_, existing_out)) = seen.get(&key) {
                let out = cell
                    .ports
                    .last()
                    .map(|p| p.wire)
                    .unwrap_or(WireId::INVALID);
                wire_map.insert(out, existing_out);
                dead.insert(cell.id);
                count += 1;
            } else {
                let out = cell
                    .ports
                    .last()
                    .map(|p| p.wire)
                    .unwrap_or(WireId::INVALID);
                seen.insert(key, (cell.id, out));
            }
            continue;
        }

        // Dff/DLatch/Mem/Pmux have side-effects or complex state — skip.
        match cell.kind {
            LIRCellKind::Dff
            | LIRCellKind::DLatch
            | LIRCellKind::Mem
            | LIRCellKind::Pmux => continue,
            _ => {}
        }

        let key = cse_key(cell);
        if let Some(&(_, existing_out)) = seen.get(&key) {
            let out =
                cell.ports.last().map(|p| p.wire).unwrap_or(WireId::INVALID);
            wire_map.insert(out, existing_out);
            dead.insert(cell.id);
            count += 1;
        } else {
            let out =
                cell.ports.last().map(|p| p.wire).unwrap_or(WireId::INVALID);
            seen.insert(key, (cell.id, out));
        }
    }

    if count > 0 {
        apply_rewrites(module, &wire_map, &dead);
    }
    count
}

/// Opaque hash key for CSE deduplication.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct CSEKey {
    kind: CSECellKind,
    inputs: Vec<(WireId, Option<(u32, u32)>)>, // (wire, bit_range.hi, bit_range.lo)
    params: Vec<(u32, i64)>, // (param_sym_idx, value) – crude hash over SymbolId
}

/// Mirrors LIRCellKind exactly but is Hash + Eq compatible.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum CSECellKind {
    Not,
    And,
    Or,
    Xor,
    Nand,
    Nor,
    Xnor,
    ReduceAnd,
    ReduceOr,
    ReduceXor,
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Shl,
    Shr,
    SShr,
    Mux,
    Pmux,
    Concat,
    Slice,
    Const,
    Dff,
    DLatch,
    Mem,
}

impl From<&LIRCellKind> for CSECellKind {
    fn from(k: &LIRCellKind) -> Self {
        match k {
            LIRCellKind::Not => CSECellKind::Not,
            LIRCellKind::And => CSECellKind::And,
            LIRCellKind::Or => CSECellKind::Or,
            LIRCellKind::Xor => CSECellKind::Xor,
            LIRCellKind::Nand => CSECellKind::Nand,
            LIRCellKind::Nor => CSECellKind::Nor,
            LIRCellKind::Xnor => CSECellKind::Xnor,
            LIRCellKind::ReduceAnd => CSECellKind::ReduceAnd,
            LIRCellKind::ReduceOr => CSECellKind::ReduceOr,
            LIRCellKind::ReduceXor => CSECellKind::ReduceXor,
            LIRCellKind::Add => CSECellKind::Add,
            LIRCellKind::Sub => CSECellKind::Sub,
            LIRCellKind::Mul => CSECellKind::Mul,
            LIRCellKind::Div => CSECellKind::Div,
            LIRCellKind::Mod => CSECellKind::Mod,
            LIRCellKind::Eq => CSECellKind::Eq,
            LIRCellKind::Ne => CSECellKind::Ne,
            LIRCellKind::Lt => CSECellKind::Lt,
            LIRCellKind::Le => CSECellKind::Le,
            LIRCellKind::Gt => CSECellKind::Gt,
            LIRCellKind::Ge => CSECellKind::Ge,
            LIRCellKind::Shl => CSECellKind::Shl,
            LIRCellKind::Shr => CSECellKind::Shr,
            LIRCellKind::SShr => CSECellKind::SShr,
            LIRCellKind::Mux => CSECellKind::Mux,
            LIRCellKind::Pmux => CSECellKind::Pmux,
            LIRCellKind::Concat => CSECellKind::Concat,
            LIRCellKind::Slice => CSECellKind::Slice,
            LIRCellKind::Const => CSECellKind::Const,
            LIRCellKind::Dff => CSECellKind::Dff,
            LIRCellKind::DLatch => CSECellKind::DLatch,
            LIRCellKind::Mem => CSECellKind::Mem,
        }
    }
}

fn cse_key(cell: &LIRCell) -> CSEKey {
    let n_in = cell.ports.len().saturating_sub(1);
    let inputs: Vec<(WireId, Option<(u32, u32)>)> = cell.ports[..n_in]
        .iter()
        .map(|p| {
            let range = p.range.map(|r| (r.hi, r.lo));
            (p.wire, range)
        })
        .collect();

    let params: Vec<(u32, i64)> = cell
        .params
        .iter()
        .map(|(sym, val)| {
            let v = match val {
                ParamValue::Int(v) => *v,
                ParamValue::Bit(b) => {
                    if *b {
                        1
                    } else {
                        0
                    }
                }
                ParamValue::Str(s) => s.0 as i64,
            };
            (sym.0, v)
        })
        .collect();

    CSEKey { kind: CSECellKind::from(&cell.kind), inputs, params }
}
