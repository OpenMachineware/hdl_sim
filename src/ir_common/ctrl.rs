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
