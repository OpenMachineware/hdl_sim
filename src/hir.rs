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

//! HIR - Hardware Intermediate Representation
//!
//! HIR is the intermediate representation layer for hardware designs,
//! situated between AST and MIR.
//!
//! Design principles:
//! 1. Language-agnostic: abstracts away SystemVerilog / VHDL / Chisel
//!    syntax differences (via LangTag annotation)
//! 2. Sea of Nodes: nodes carry no NodeId field; edges traverse a global
//!    edge pool; transformations add new nodes + redirect edges
//! 3. Independent memory pool: HIRPool is self-owned (Vec-backed),
//!    fully decoupled from the AST Arena. After sema, the AST can be
//!    freed entirely; HIR and downstream IRs live in the same memory pool
//! 4. Time-aware: Delay / EventControl / Wait / Fork / Join are
//!    first-class citizens, preserving event-driven semantics as
//!    a foundation for MIR JIT and LIR C++ translation
//! 5. 4-state ready: ConstValue inlines X/Z, TypeId inlines the node;
//!    the simulator computes via value + xz_mask later (SIMD-friendly
//!    2-bit encoding)
//! 6. No unsafe: pure Vec indexing, memory safety guaranteed by the
//!    type system

pub mod builder;
pub mod node;
pub mod pool;
pub mod scanner;

pub use builder::HIRBuilder;
pub use node::{
    AssignKind, BinaryOpKind, CaseStyle, ConstValue, EdgeKind, EdgeRange,
    IRKind, IRNode, JoinKind, JumpKind, LangTag, LoopKind, NodeId,
    PortDirection, ProcessKind, UnaryOpKind,
};
pub use pool::{
    HIRPool, OptPool, PoolReader, ProcessSubPool, resolve_control_in,
    resolve_data_in, resolve_is_dead, resolve_kind,
};
pub use scanner::{
    HierarchyScanner, InstanceInfo, ModuleHierarchy, PortInfo, SignalInfo,
};
