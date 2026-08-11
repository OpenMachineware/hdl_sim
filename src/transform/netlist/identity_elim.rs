// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! Pass 1: Identity Elimination
//!
//! Eliminates trivially-redundant cells:
//!
//!   $add (x, $const(0))     →  x         (x + 0 = x)
//!   $sub (x, $const(0))     →  x         (x - 0 = x)
//!   $mul (x, $const(1))     →  x         (x * 1 = x)
//!   $mul (x, $const(0))     →  $const(0) (x * 0 = 0)
//!   $shl (x, $const(0))     →  x         (x << 0 = x)
//!   $shr (x, $const(0))     →  x         (x >> 0 = x)
//!   $sshr(x, $const(0))     →  x
//!   $and (x, $const(all-ones)) -> x
//!   $or  (x, $const(0))     →  x
//!   $xor (x, $const(0))     →  x
//!   $mux ($const(0), a, b)  →  a         (S=0 ⇒ Y=A)
//!   $mux ($const(1), a, b)  →  b         (S=1 ⇒ Y=B)
//!   $not ($not (x))         →  x         (covered in logic_merge)
//!   $concat(a)              →  a         (single-input concat)
//!
//! Port layout convention:
//!   Binary:  ports[0]=A, ports[1]=B, ports[2]=Y
//!   Mux:     ports[0]=S, ports[1]=A(false), ports[2]=B(true), ports[3]=Y
//!   Concat:  ports[0..n-1]=inputs, ports[n-1]=Y

use crate::lir::cell::LIRCellKind;
use crate::lir::module::LIRModule;

use super::{
    DeadCells, WireMap, apply_rewrites, build_driver_map, const_of, is_all_ones,
};

/// Run identity elimination on a single module.
/// Returns the number of cells eliminated.
pub fn run(module: &mut LIRModule) -> u32 {
    let dm = build_driver_map(module);
    let mut wire_map = WireMap::default();
    let mut dead = DeadCells::default();
    let mut count = 0u32;

    for cell in &module.cells {
        if dead.contains(&cell.id) {
            continue;
        }

        let out_wire = match cell.ports.last() {
            Some(p) => p.wire,
            None => continue,
        };

        match &cell.kind {
            // ---- binary arithmetic ----
            LIRCellKind::Add
            | LIRCellKind::Sub
            | LIRCellKind::Shl
            | LIRCellKind::Shr
            | LIRCellKind::SShr => {
                // port[1] is B; check if B == const(0)
                if cell.ports.len() >= 3 {
                    let b_wire = cell.ports[1].wire;
                    if let Some(b_cell) =
                        dm.get(&b_wire).and_then(|&id| module.cell(id))
                    {
                        if let Some((v, _)) = const_of(b_cell) {
                            if v == 0 {
                                // x <binop> 0 = x → redirect output to A
                                wire_map.insert(out_wire, cell.ports[0].wire);
                                dead.insert(cell.id);
                                count += 1;
                                continue;
                            }
                        }
                    }
                }
                // $add: check commutative A side for const(0)
                if matches!(cell.kind, LIRCellKind::Add) {
                    let a_wire = cell.ports[0].wire;
                    if let Some(a_cell) =
                        dm.get(&a_wire).and_then(|&id| module.cell(id))
                    {
                        if let Some((v, _)) = const_of(a_cell) {
                            if v == 0 {
                                wire_map.insert(out_wire, cell.ports[1].wire);
                                dead.insert(cell.id);
                                count += 1;
                                continue;
                            }
                        }
                    }
                }
            }

            // ---- mul specific ----
            LIRCellKind::Mul => {
                if cell.ports.len() < 3 {
                    continue;
                }
                // Check B side: x*1→x, x*0→0
                let b_wire = cell.ports[1].wire;
                if let Some(b_cell) =
                    dm.get(&b_wire).and_then(|&id| module.cell(id))
                {
                    if let Some((v, _)) = const_of(b_cell) {
                        if v == 1 {
                            wire_map.insert(out_wire, cell.ports[0].wire);
                            dead.insert(cell.id);
                            count += 1;
                            continue;
                        }
                        if v == 0 {
                            wire_map.insert(out_wire, b_wire);
                            dead.insert(cell.id);
                            count += 1;
                            continue;
                        }
                    }
                }
                // Check A side (commutative)
                let a_wire = cell.ports[0].wire;
                if let Some(a_cell) =
                    dm.get(&a_wire).and_then(|&id| module.cell(id))
                {
                    if let Some((v, _)) = const_of(a_cell) {
                        if v == 1 {
                            wire_map.insert(out_wire, b_wire);
                            dead.insert(cell.id);
                            count += 1;
                            continue;
                        }
                        if v == 0 {
                            wire_map.insert(out_wire, a_wire);
                            dead.insert(cell.id);
                            count += 1;
                            continue;
                        }
                    }
                }
            }

            // ---- bitwise logic ----
            LIRCellKind::And => {
                if cell.ports.len() < 3 {
                    continue;
                }
                // Check B side: x & all_ones = x
                let b_wire = cell.ports[1].wire;
                if let Some(b_cell) =
                    dm.get(&b_wire).and_then(|&id| module.cell(id))
                {
                    if let Some((v, w)) = const_of(b_cell) {
                        if is_all_ones(v, w) {
                            wire_map.insert(out_wire, cell.ports[0].wire);
                            dead.insert(cell.id);
                            count += 1;
                            continue;
                        }
                        if v == 0 {
                            // x & 0 = 0
                            wire_map.insert(out_wire, b_wire);
                            dead.insert(cell.id);
                            count += 1;
                            continue;
                        }
                    }
                }
                // Check A side (commutative)
                let a_wire = cell.ports[0].wire;
                if let Some(a_cell) =
                    dm.get(&a_wire).and_then(|&id| module.cell(id))
                {
                    if let Some((v, w)) = const_of(a_cell) {
                        if is_all_ones(v, w) {
                            wire_map.insert(out_wire, b_wire);
                            dead.insert(cell.id);
                            count += 1;
                            continue;
                        }
                        if v == 0 {
                            wire_map.insert(out_wire, a_wire);
                            dead.insert(cell.id);
                            count += 1;
                            continue;
                        }
                    }
                }
            }

            LIRCellKind::Or => {
                if cell.ports.len() < 3 {
                    continue;
                }
                // Check B side: x | 0 = x
                let b_wire = cell.ports[1].wire;
                if let Some(b_cell) =
                    dm.get(&b_wire).and_then(|&id| module.cell(id))
                {
                    if let Some((v, _)) = const_of(b_cell) {
                        if v == 0 {
                            wire_map.insert(out_wire, cell.ports[0].wire);
                            dead.insert(cell.id);
                            count += 1;
                            continue;
                        }
                    }
                }
                // Check A side (commutative)
                let a_wire = cell.ports[0].wire;
                if let Some(a_cell) =
                    dm.get(&a_wire).and_then(|&id| module.cell(id))
                {
                    if let Some((v, _)) = const_of(a_cell) {
                        if v == 0 {
                            wire_map.insert(out_wire, b_wire);
                            dead.insert(cell.id);
                            count += 1;
                            continue;
                        }
                    }
                }
            }

            LIRCellKind::Xor => {
                if cell.ports.len() < 3 {
                    continue;
                }
                // Check B side: x ^ 0 = x
                let b_wire = cell.ports[1].wire;
                if let Some(b_cell) =
                    dm.get(&b_wire).and_then(|&id| module.cell(id))
                {
                    if let Some((v, _)) = const_of(b_cell) {
                        if v == 0 {
                            wire_map.insert(out_wire, cell.ports[0].wire);
                            dead.insert(cell.id);
                            count += 1;
                            continue;
                        }
                    }
                }
                // Check A side (commutative)
                let a_wire = cell.ports[0].wire;
                if let Some(a_cell) =
                    dm.get(&a_wire).and_then(|&id| module.cell(id))
                {
                    if let Some((v, _)) = const_of(a_cell) {
                        if v == 0 {
                            wire_map.insert(out_wire, b_wire);
                            dead.insert(cell.id);
                            count += 1;
                            continue;
                        }
                    }
                }
            }

            // ---- mux (S, A, B, Y) ----
            LIRCellKind::Mux => {
                if cell.ports.len() < 4 {
                    continue;
                }
                let s_wire = cell.ports[0].wire;
                if let Some(s_cell) =
                    dm.get(&s_wire).and_then(|&id| module.cell(id))
                {
                    if let Some((v, _)) = const_of(s_cell) {
                        if v == 0 {
                            // S=0 → select A (false path)
                            wire_map.insert(out_wire, cell.ports[1].wire);
                            dead.insert(cell.id);
                            count += 1;
                            continue;
                        }
                        if v == 1 {
                            // S=1 → select B (true path)
                            wire_map.insert(out_wire, cell.ports[2].wire);
                            dead.insert(cell.id);
                            count += 1;
                            continue;
                        }
                    }
                }
            }

            // ---- single-input concat (A → Y) ----
            LIRCellKind::Concat => {
                // ports[0..n-1]=inputs, ports[n-1]=Y
                // If there's only one input, it's an identity.
                if cell.ports.len() == 2 {
                    wire_map.insert(out_wire, cell.ports[0].wire);
                    dead.insert(cell.id);
                    count += 1;
                }
                // If all inputs are the same wire, keep only one.
                if cell.ports.len() > 2 {
                    let first_in = cell.ports[0].wire;
                    if cell.ports[..cell.ports.len() - 1]
                        .iter()
                        .all(|p| p.wire == first_in)
                    {
                        wire_map.insert(out_wire, first_in);
                        dead.insert(cell.id);
                        count += 1;
                    }
                }
            }

            _ => {}
        }
    }

    if count > 0 {
        apply_rewrites(module, &wire_map, &dead);
    }
    count
}
