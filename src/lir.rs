// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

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
