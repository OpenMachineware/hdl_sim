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

//! LIR module — structural netlist container.
//!
//! An `LIRModule` holds ports, wires, cells, and sub-module instances.
//! This is the unit of compilation for synthesis back-ends.

use crate::base::SymbolId;
use crate::lir::cell::{CellId, LIRCell, WireId};

// ============================================================================
// Port direction
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortDirection {
    Input,
    Output,
    InOut,
}

// ============================================================================
// LIRPort
// ============================================================================

/// A module port.
#[derive(Debug, Clone)]
pub struct LIRPort {
    pub name: SymbolId,
    pub direction: PortDirection,
    /// The wire this port is connected to.
    pub wire: WireId,
}

// ============================================================================
// LIRWire
// ============================================================================

/// A named or anonymous wire in a module.
#[derive(Debug, Clone)]
pub struct LIRWire {
    pub id: WireId,
    /// None for compiler-generated anonymous wires.
    pub name: Option<SymbolId>,
    /// Bit-width of the wire.
    pub width: u32,
}

// ============================================================================
// LIRInstance
// ============================================================================

/// A sub-module instance.
#[derive(Debug, Clone)]
pub struct LIRInstance {
    pub name: SymbolId,
    /// Target module name (SymbolId from the global context).
    pub module: SymbolId,
    /// Port connections: (external wire, internal port name)
    pub connections: Vec<(WireId, SymbolId)>,
}

// ============================================================================
// LIRModule
// ============================================================================

/// A technology-independent netlist module.
#[derive(Debug, Clone)]
pub struct LIRModule {
    pub name: SymbolId,
    pub ports: Vec<LIRPort>,
    pub wires: Vec<LIRWire>,
    pub cells: Vec<LIRCell>,
    pub instances: Vec<LIRInstance>,

    // counters for ID allocation
    pub(crate) next_wire_id: u32,
    pub(crate) next_cell_id: u32,
}

impl LIRModule {
    pub fn new(name: SymbolId) -> Self {
        LIRModule {
            name,
            ports: Vec::new(),
            wires: Vec::new(),
            cells: Vec::new(),
            instances: Vec::new(),
            next_wire_id: 0,
            next_cell_id: 0,
        }
    }

    // ---- wire helpers ----

    pub fn alloc_wire(&mut self, name: Option<SymbolId>, width: u32) -> WireId {
        let id = WireId(self.next_wire_id);
        self.next_wire_id += 1;
        self.wires.push(LIRWire { id, name, width });
        id
    }

    pub fn wire(&self, id: WireId) -> Option<&LIRWire> {
        self.wires.get(id.0 as usize)
    }

    // ---- cell helpers ----

    pub fn alloc_cell(
        &mut self,
        kind: super::cell::LIRCellKind,
        name: Option<SymbolId>,
        ports: Vec<super::cell::CellPort>,
        params: Vec<(SymbolId, super::cell::ParamValue)>,
        ty: crate::base::TypeId,
    ) -> CellId {
        let id = CellId(self.next_cell_id);
        self.next_cell_id += 1;
        self.cells.push(super::cell::LIRCell {
            id,
            kind,
            name,
            ports,
            params,
            ty,
        });
        id
    }

    pub fn cell(&self, id: CellId) -> Option<&super::cell::LIRCell> {
        self.cells.get(id.0 as usize)
    }

    pub fn cell_mut(
        &mut self,
        id: CellId,
    ) -> Option<&mut super::cell::LIRCell> {
        self.cells.get_mut(id.0 as usize)
    }

    /// Number of wires.
    pub fn num_wires(&self) -> usize {
        self.wires.len()
    }

    /// Number of cells.
    pub fn num_cells(&self) -> usize {
        self.cells.len()
    }

    /// Add a port connected to an existing wire.
    pub fn add_port(
        &mut self,
        name: SymbolId,
        direction: PortDirection,
        wire: WireId,
    ) {
        self.ports.push(LIRPort { name, direction, wire });
    }
}
