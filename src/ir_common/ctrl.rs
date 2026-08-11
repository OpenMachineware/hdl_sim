// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! Shared control-flow types.
//!
//! These are used by all Sea-of-Nodes IR layers (HIR, MIR)
//! for assignment kinds, loop kinds, and jump kinds.

// ============================================================================
// AssignKind
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignKind {
    Blocking,
    NonBlocking,
    Continuous,
    /// `force lhs = rhs;` — override net/variable from anywhere.
    Force,
    /// `release lhs;` — release a previously forced net/variable.
    Release,
    /// `deassign lhs;` — remove procedural continuous assignment.
    Deassign,
}

// ============================================================================
// JumpKind — control-flow jump kinds
// ============================================================================

/// Control-flow jump kind.
///
/// Retained in HIR, consumed by MIR CFG construction to produce
/// the correct terminator instructions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpKind {
    /// `break;` — exit current loop or case.
    Break,
    /// `continue;` — go to next iteration of current loop.
    Continue,
    /// `return;` or `return expr;` — return from function/task.
    /// If the jump carries an expression, it's held in the node's `data_in[0]`.
    Return,
    /// `disable name;` — stop a named block or task.
    Disable,
    /// `disable fork;` — stop all current fork sub-processes.
    DisableFork,
}

// ============================================================================
// LoopKind
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopKind {
    For,
    While,
    DoWhile,
    Repeat,
    Forever,
    Foreach,
}
