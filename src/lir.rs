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

//! LIR (Low-level IR) — technology-independent hardware netlist.
//!
//! ## Architecture
//!
//! LIR sits below MIR and above RTLIL/FIRRTL serialisation:
//!
//! ```text
//! MIR (simulation IR)  →  LIR (netlist IR)  →  RTLIL / FIRRTL
//! ```
//!
//! Each `LIRModule` contains ports, wires, cells (~20 hardware primitives),
//! and sub-module instances.  Cells are one-to-one mappable to RTLIL `$cell`
//! or FIRRTL primitives.
//!
//! ## Modules
//!
//! - `cell` — `LIRCellKind` enum + `LIRCell` struct
//! - `module` — `LIRModule`, `LIRWire`, `LIRPort`, `LIRInstance`
//! - `pool` — `LIRPool` (top-level container)
//! - `builder` — `LIRBuilder` (MIR → LIR lowering)
//!
//! ## Future
//!
//! Optimisation passes (constant folding, dead-wire elimination,
//! De Morgan merging, CSE) will live under `crate::transform::lir::`.

pub mod builder;
pub mod cell;
pub mod module;
pub mod pool;

use crate::mir;

/// Netlist serialisation format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetlistFormat {
    /// Yosys RTLIL text format
    Rtlil,
    /// Chisel/FIRRTL intermediate representation
    Firrtl,
}

impl NetlistFormat {
    /// Human-readable name.
    pub fn name(&self) -> &'static str {
        match self {
            NetlistFormat::Rtlil => "RTLIL",
            NetlistFormat::Firrtl => "FIRRTL",
        }
    }

    /// Default file extension.
    pub fn extension(&self) -> &'static str {
        match self {
            NetlistFormat::Rtlil => "il",
            NetlistFormat::Firrtl => "fir",
        }
    }
}

/// Emit a MIR module as a netlist in the requested format.
///
/// Currently a stub — MIR→LIR lowering is not yet implemented.
/// Returns `None` when the lowering chain is unavailable.
pub fn emit_netlist(
    _module: &mir::MIRModule,
    _format: NetlistFormat,
) -> Option<String> {
    // TODO: MIR → LIR lowering
    // TODO: LIR optimisation
    // TODO: LIR → RTLIL / FIRRTL serialisation
    None
}
