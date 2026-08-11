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
