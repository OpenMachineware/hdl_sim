// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! Shared IR infrastructure for the Sea of Nodes architecture.
//!
//! This module provides types that are common to all IR layers
//! (HIR, MIR, etc.), including:
//! - `NodeId` / `EdgeRange` — core Sea of Nodes primitives
//! - `ConstValue` / `BinaryOpKind` / `UnaryOpKind` — expression types
//! - `LoopKind` / `JumpKind` / `AssignKind` — control-flow types

pub mod ctrl;
pub mod node;
pub mod ops;

pub use ctrl::{AssignKind, JumpKind, LoopKind};
pub use node::{EdgeRange, NodeId};
pub use ops::{BinaryOpKind, ConstValue, UnaryOpKind};
