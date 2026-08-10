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
