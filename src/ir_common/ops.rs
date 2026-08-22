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

//! Shared operation and value types.
//!
//! These are used by all Sea-of-Nodes IR layers (HIR, MIR)
//! to represent expressions, constants, and operator kinds.

use crate::base::StringId;

// ============================================================================
// BinaryOpKind
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOpKind {
    // Arithmetic
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Power,
    // Shift
    LShift,
    RShift,
    ArithLShift,
    ArithRShift,
    // Relational
    Eq,
    Neq,
    WildcardEq,
    WildcardNeq,
    Lt,
    Gt,
    Le,
    Ge,
    CaseEq,
    CaseNeq,
    // Logical
    LogicalAnd,
    LogicalOr,
    // Bitwise
    BitAnd,
    BitOr,
    BitXor,
    BitXnor,
    // Other
    Inside,
    Dist,
    Matches,
    Implication,
    Equivalence,
}

// ============================================================================
// UnaryOpKind
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOpKind {
    Plus,
    Minus,
    LogicalNot,
    BitNot,
    BitAnd,
    BitNand,
    BitOr,
    BitNor,
    BitXor,
    BitXnor,
}

// ============================================================================
// ConstValue — 4-state aware constant
// ============================================================================

/// Constant value (4-state aware: X/Z are first-class).
#[derive(Debug, Clone, PartialEq)]
pub enum ConstValue {
    Int(u64),
    Real(f64),
    String(StringId),
    Time(f64),
    Undefined,
    X,
    Z,
}

impl std::hash::Hash for ConstValue {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        use ConstValue::*;
        match self {
            Int(v) => {
                0u8.hash(state);
                v.hash(state);
            }
            Real(v) => {
                1u8.hash(state);
                v.to_bits().hash(state);
            }
            String(s) => {
                2u8.hash(state);
                s.hash(state);
            }
            Time(v) => {
                3u8.hash(state);
                v.to_bits().hash(state);
            }
            Undefined => 4u8.hash(state),
            X => 5u8.hash(state),
            Z => 6u8.hash(state),
        }
    }
}
