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

//! Pass 4: Logic Merge (De Morgan + double-negation)
//!
//!   $not($and (a, b))   →  $nand(a, b)   (when $and output has single fanout)
//!   $not($or  (a, b))   →  $nor (a, b)
//!   $not($xor (a, b))   →  $xnor(a, b)
//!   $not($not (x))      →  x

use crate::lir::cell::{CellId, LIRCellKind};
use crate::lir::module::LIRModule;

use super::{
    DeadCells, WireMap, apply_rewrites, build_driver_map, build_fanout,
};

/// Run logic merge on a single module.
/// Returns the number of gates merged.
pub fn run(module: &mut LIRModule) -> u32 {
    let dm = build_driver_map(module);
    let fanout = build_fanout(module);
    let mut wire_map = WireMap::default();
    let mut dead = DeadCells::default();
    let mut kind_changes: Vec<(CellId, LIRCellKind)> = Vec::new();
    let mut count = 0u32;

    for cell in &module.cells {
        if cell.kind != LIRCellKind::Not {
            continue;
        }
        if cell.ports.len() < 2 {
            continue;
        }
        let in_wire = cell.ports[0].wire;
        let out_wire = cell.ports[1].wire;

        // Double-negation: $not($not(x)) → x
        if let Some(&inner_id) = dm.get(&in_wire) {
            if let Some(inner) = module.cell(inner_id) {
                if inner.kind == LIRCellKind::Not && inner.ports.len() >= 2 {
                    let fo = fanout.get(&in_wire).copied().unwrap_or(0);
                    if fo <= 1 {
                        // x = inner.ports[0].wire
                        wire_map.insert(out_wire, inner.ports[0].wire);
                        dead.insert(cell.id);
                        dead.insert(inner_id);
                        count += 1;
                        continue;
                    }
                }
            }
        }

        // $not($and(a,b)) → $nand(a,b) — only if $and has single fanout.
        if let Some(&inner_id) = dm.get(&in_wire) {
            let fo = fanout.get(&in_wire).copied().unwrap_or(0);
            if fo > 1 {
                continue;
            }
            if let Some(inner) = module.cell(inner_id) {
                let merged_kind = match inner.kind {
                    LIRCellKind::And => Some(LIRCellKind::Nand),
                    LIRCellKind::Or => Some(LIRCellKind::Nor),
                    LIRCellKind::Xor => Some(LIRCellKind::Xnor),
                    _ => None,
                };
                if let Some(mk) = merged_kind {
                    // Replace the inner cell's kind with merged kind,
                    // and redirect $not's output to inner's output.
                    wire_map.insert(out_wire, in_wire);
                    dead.insert(cell.id);
                    kind_changes.push((inner_id, mk));
                    count += 1;
                }
            }
        }
    }

    // Apply kind changes after iteration.
    for (inner_id, mk) in kind_changes {
        if let Some(inner_mut) = module.cell_mut(inner_id) {
            inner_mut.kind = mk;
        }
    }

    if count > 0 {
        apply_rewrites(module, &wire_map, &dead);
    }
    count
}
