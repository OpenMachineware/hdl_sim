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

//! LIR cell types — technology-independent hardware primitives.
//!
//! Each cell represents a single hardware operation that maps directly to
//! an RTLIL `$cell` or FIRRTL primitive.  EDA/FPGA vendors read these
//! cells and perform technology mapping for their target platform.

use crate::base::{SymbolId, TypeId};

// ============================================================================
// Cell ID / Wire ID
// ============================================================================

/// Wire identifier within an `LIRModule`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WireId(pub u32);

impl WireId {
    pub const INVALID: WireId = WireId(u32::MAX);
}

/// Cell identifier within an `LIRModule`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CellId(pub u32);

impl CellId {
    pub const INVALID: CellId = CellId(u32::MAX);
}

// ============================================================================
// Bit-slice range
// ============================================================================

/// Optional bit-range on a wire connection: `[hi:lo]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BitRange {
    pub hi: u32,
    pub lo: u32,
}

// ============================================================================
// Port connection
// ============================================================================

/// A cell port connected to a wire with an optional bit-range.
#[derive(Debug, Clone)]
pub struct CellPort {
    /// Port name (e.g. "A", "B", "Y", "S", "CLK", "D", "Q").
    pub name: SymbolId,
    pub wire: WireId,
    pub range: Option<BitRange>,
}

// ============================================================================
// LIRCellKind — ~20 technology-independent primitives
// ============================================================================

/// Technology-independent hardware cell kind.
///
/// These are identical to the RTLIL cell conventions so that
/// serialization to RTLIL is a trivial 1:1 translation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LIRCellKind {
    // ---- bitwise logic ----
    /// Y = ~A
    Not,
    /// Y = A & B
    And,
    /// Y = A | B
    Or,
    /// Y = A ^ B
    Xor,
    /// Y = ~(A & B)
    Nand,
    /// Y = ~(A | B)
    Nor,
    /// Y = ~(A ^ B)
    Xnor,

    // ---- reduction logic ----
    /// Y = &A  (AND-reduce all bits of A)
    ReduceAnd,
    /// Y = |A  (OR-reduce)
    ReduceOr,
    /// Y = ^A  (XOR-reduce)
    ReduceXor,

    // ---- arithmetic ----
    /// Y = A + B
    Add,
    /// Y = A - B
    Sub,
    /// Y = A * B
    Mul,
    /// Y = A / B
    Div,
    /// Y = A % B
    Mod,

    // ---- comparison ----
    /// Y = (A == B)
    Eq,
    /// Y = (A != B)
    Ne,
    /// Y = (A < B)  unsigned
    Lt,
    /// Y = (A <= B) unsigned
    Le,
    /// Y = (A > B)  unsigned
    Gt,
    /// Y = (A >= B) unsigned
    Ge,

    // ---- shift ----
    /// Y = A << B  (logical left)
    Shl,
    /// Y = A >> B  (logical right)
    Shr,
    /// Y = A >>> B (arithmetic right)
    SShr,

    // ---- select ----
    /// Y = S ? B : A   (2:1 mux)
    Mux,
    /// N:1 priority mux (for case/if-else chains)
    Pmux,

    // ---- bit manipulation ----
    /// Y = {A, B, C, ...}  (N-ary concatenation)
    Concat,
    /// Y = A[offset+width-1 : offset]  (bit slice)
    Slice,

    // ---- constant driver ----
    /// wire driven by a constant value
    Const,

    // ---- sequential ----
    /// D flip-flop with optional async reset/set
    Dff,
    /// D latch
    DLatch,

    // ---- memory ----
    /// Generic memory with configurable width/depth/ports
    Mem,
}

// ============================================================================
// LIRCell
// ============================================================================

/// A cell instance in an LIR module.
#[derive(Debug, Clone)]
pub struct LIRCell {
    pub id: CellId,
    /// Cell kind + parameters
    pub kind: LIRCellKind,
    /// Human-readable name (for debugging / RTLIL output)
    pub name: Option<SymbolId>,
    /// Port connections: (port_name, wire, optional bit-range)
    pub ports: Vec<CellPort>,
    /// Integer parameters (e.g. WIDTH, OFFSET, CLK_POLARITY)
    pub params: Vec<(SymbolId, ParamValue)>,
    /// Result type (used for serialisation)
    pub ty: TypeId,
}

/// Integer-like parameter value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamValue {
    Int(i64),
    Bit(bool),
    Str(SymbolId),
}
