// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! Pass 3: Dead Cell / Dead Wire Elimination
//!
//! Removes cells that drive zero-fanout wires, and wires that are
//! referenced by zero ports/cells.  Repeated until fixed point.

use rustc_hash::FxHashSet;

use crate::lir::cell::WireId;
use crate::lir::module::LIRModule;

use super::{DeadCells, build_driver_map, build_fanout, compact_cells};

/// Run dead cell / dead wire elimination on a single module.
/// Returns (cells_removed, wires_removed).
pub fn run(module: &mut LIRModule) -> (u32, u32) {
    let mut cells_removed = 0u32;
    let mut wires_removed = 0u32;

    loop {
        let _dm = build_driver_map(module);
        let mut fanout = build_fanout(module);
        let mut changed = false;

        // Collect dead wires (zero fanout, not a port).
        let port_wires: FxHashSet<WireId> =
            module.ports.iter().map(|p| p.wire).collect();

        // Inverse fanout: for each wire, which cells reference it?
        let mut dead_cells = DeadCells::default();

        // A cell is dead if its output wire has zero fanout AND is not a port.
        for cell in &module.cells {
            if let Some(out) = cell.ports.last() {
                let fo = fanout.get(&out.wire).copied().unwrap_or(0);
                if fo == 0 && !port_wires.contains(&out.wire) {
                    dead_cells.insert(cell.id);
                }
            }
        }

        if !dead_cells.is_empty() {
            // Record input wires of dead cells (their fanout will decrease).
            for cell in &module.cells {
                if dead_cells.contains(&cell.id) {
                    for port in
                        &cell.ports[..cell.ports.len().saturating_sub(1)]
                    {
                        if let Some(fo) = fanout.get_mut(&port.wire) {
                            *fo = fo.saturating_sub(1);
                        }
                    }
                }
            }
            module.cells.retain(|c| !dead_cells.contains(&c.id));
            compact_cells(module);
            cells_removed += dead_cells.len() as u32;
            changed = true;
        }

        // Rebuild fanout after removing cells.
        let fanout_after = build_fanout(module);

        // Remove wires that have zero fanout and aren't ports.
        let dead_wires: FxHashSet<WireId> = module
            .wires
            .iter()
            .filter(|w| {
                let fo = fanout_after.get(&w.id).copied().unwrap_or(0);
                fo == 0 && !port_wires.contains(&w.id)
            })
            .map(|w| w.id)
            .collect();

        if !dead_wires.is_empty() {
            // Remove cells that drive dead wires.
            let dm2 = build_driver_map(module);
            let mut extra_dead = DeadCells::default();
            for &dw in &dead_wires {
                if let Some(&driver) = dm2.get(&dw) {
                    // Only kill if the driver's output is this dead wire.
                    if let Some(cell) = module.cell(driver) {
                        if cell.ports.last().map(|p| p.wire) == Some(dw) {
                            extra_dead.insert(driver);
                        }
                    }
                }
            }
            module.cells.retain(|c| !extra_dead.contains(&c.id));
            compact_cells(module);
            cells_removed += extra_dead.len() as u32;

            module.wires.retain(|w| !dead_wires.contains(&w.id));
            wires_removed += dead_wires.len() as u32;
            changed = true;
        }

        if !changed {
            break;
        }
    }

    (cells_removed, wires_removed)
}
