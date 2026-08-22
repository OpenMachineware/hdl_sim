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

//! Operator precedence and associativity table.
//!
//! Used for a Pratt parser (precedence climbing).
//! Reference: SystemVerilog IEEE 1800-2017, Section 11.4.

/// Operator precedence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Precedence {
    /// Lowest precedence (assignment).
    Assignment,
    /// Conditional operation (?:).
    Conditional,
    /// Logical OR (||).
    LogicalOr,
    /// Logical AND (&&).
    LogicalAnd,
    /// Bitwise OR (|).
    BitOr,
    /// Bitwise XOR (^, ^~, ~^).
    BitXor,
    /// Bitwise AND (&).
    BitAnd,
    /// Equality comparison (==, !=, ===, !==, ==?, !=?).
    Equality,
    /// Relational comparison (<, >, <=, >=).
    Relational,
    /// Shift (<<, >>, <<<, >>>).
    Shift,
    /// Addition (+, -).
    Additive,
    /// Multiplication (*, /, %).
    Multiplicative,
    /// Power (**).
    Power,
    /// Unary operators (highest).
    Unary,
}

impl Precedence {
    /// Get the next higher precedence.
    pub fn next(self) -> Self {
        use Precedence::*;
        match self {
            Assignment => Conditional,
            Conditional => LogicalOr,
            LogicalOr => LogicalAnd,
            LogicalAnd => BitOr,
            BitOr => BitXor,
            BitXor => BitAnd,
            BitAnd => Equality,
            Equality => Relational,
            Relational => Shift,
            Shift => Additive,
            Additive => Multiplicative,
            Multiplicative => Power,
            Power => Unary,
            Unary => Unary,
        }
    }

    /// Get the numeric value of the precedence (used for comparison).
    pub fn value(self) -> u8 {
        use Precedence::*;
        match self {
            Assignment => 0,
            Conditional => 1,
            LogicalOr => 2,
            LogicalAnd => 3,
            BitOr => 4,
            BitXor => 5,
            BitAnd => 6,
            Equality => 7,
            Relational => 8,
            Shift => 9,
            Additive => 10,
            Multiplicative => 11,
            Power => 12,
            Unary => 13,
        }
    }
}
