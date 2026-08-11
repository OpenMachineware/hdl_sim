// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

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
