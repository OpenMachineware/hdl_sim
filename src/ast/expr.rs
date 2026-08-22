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

//! SystemVerilog expression AST

use crate::ast::literal::{IntegerBase, TimeUnit};
use crate::ast::r#type::AstType;
use crate::base::{Span, StringId, SymbolId, SyntaxId};

/// Expression node (with a lifetime, allocated in the Arena)
#[derive(Debug, Clone)]
pub enum AstExpr<'a> {
    // ========================================================================
    // Literals
    // ========================================================================
    LiteralInt {
        syntax_id: SyntaxId,
        value: String, // digits
        width: Option<u64>,
        signed: bool,
        base: IntegerBase,
        span: Span,
    },
    LiteralReal {
        syntax_id: SyntaxId,
        value: f64,
        span: Span,
    },
    LiteralString {
        syntax_id: SyntaxId,
        value: StringId,
        span: Span,
    },
    LiteralTime {
        syntax_id: SyntaxId,
        value: f64,
        unit: TimeUnit,
        span: Span,
    },

    // ========================================================================
    // Identifiers / paths
    // ========================================================================
    Identifier {
        syntax_id: SyntaxId,
        name: SymbolId,
        span: Span,
    },
    HierarchicalPath {
        syntax_id: SyntaxId,
        segments: &'a [SymbolId],
        span: Span,
    },

    // ========================================================================
    // Unary operations
    // ========================================================================
    UnaryOp {
        syntax_id: SyntaxId,
        op: UnaryOp,
        operand: &'a AstExpr<'a>,
        span: Span,
    },
    // ++ --
    PostIncrement {
        syntax_id: SyntaxId,
        operand: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // Binary operations
    // ========================================================================
    BinaryOp {
        syntax_id: SyntaxId,
        op: BinaryOp,
        left: &'a AstExpr<'a>,
        right: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // Sequence delay: a ##1 b
    // ========================================================================
    SeqDelay {
        syntax_id: SyntaxId,
        left: &'a AstExpr<'a>,
        delay: &'a AstExpr<'a>,
        right: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // Conditional operation ( ? : )
    // ========================================================================
    Conditional {
        syntax_id: SyntaxId,
        cond: &'a AstExpr<'a>,
        then_expr: &'a AstExpr<'a>,
        else_expr: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // Member access / indexing / slicing
    // ========================================================================
    MemberAccess {
        syntax_id: SyntaxId,
        object: &'a AstExpr<'a>,
        field: SymbolId,
        span: Span,
    },
    Index {
        syntax_id: SyntaxId,
        array: &'a AstExpr<'a>,
        index: &'a AstExpr<'a>,
        span: Span,
    },
    Slice {
        syntax_id: SyntaxId,
        array: &'a AstExpr<'a>,
        left: &'a AstExpr<'a>,
        right: &'a AstExpr<'a>,
        span: Span,
    },
    PartSelect {
        syntax_id: SyntaxId,
        array: &'a AstExpr<'a>,
        msb: &'a AstExpr<'a>,
        lsb: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // Function / task calls
    // ========================================================================
    Call {
        syntax_id: SyntaxId,
        func: &'a AstExpr<'a>,
        args: &'a [&'a AstExpr<'a>],
        span: Span,
    },

    // ========================================================================
    // System calls ($display, $time, etc.)
    // ========================================================================
    SystemCall {
        syntax_id: SyntaxId,
        name: SymbolId,
        args: &'a [&'a AstExpr<'a>],
        span: Span,
    },

    // ========================================================================
    // Type cast ( ' )
    // ========================================================================
    Cast {
        syntax_id: SyntaxId,
        ty: &'a AstType<'a>,
        expr: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // Concatenation / replication
    // ========================================================================
    Concatenate {
        syntax_id: SyntaxId,
        elems: &'a [&'a AstExpr<'a>],
        span: Span,
    },
    Replicate {
        syntax_id: SyntaxId,
        count: &'a AstExpr<'a>,
        expr: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // Stream operators (<<, >>)
    // ========================================================================
    Stream {
        syntax_id: SyntaxId,
        direction: StreamDirection,
        slice: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // Wildcard (inside, dist, matches)
    // ========================================================================
    Inside {
        syntax_id: SyntaxId,
        expr: &'a AstExpr<'a>,
        set: &'a [&'a AstExpr<'a>],
        span: Span,
    },
    Dist {
        syntax_id: SyntaxId,
        expr: &'a AstExpr<'a>,
        dist_list: &'a [AstDistItem<'a>],
        span: Span,
    },
    Matches {
        syntax_id: SyntaxId,
        expr: &'a AstExpr<'a>,
        pattern: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // Event expressions
    // ========================================================================
    EventExpr {
        syntax_id: SyntaxId,
        kind: EventKind,
        expr: &'a AstExpr<'a>,
        span: Span,
    },
    /// A multi-event list — used for combined event controls such as
    /// `@(a or b or posedge rst)`.
    /// When `parse_event_control` returns a single `AstEvent`, its `expr`
    /// field may be an `EventList` rather than a single signal, so downstream
    /// (HIR build_event) must iterate and expand it into multiple
    /// EventControl nodes.
    EventList {
        syntax_id: SyntaxId,
        events: &'a [&'a AstEvent<'a>],
        span: Span,
    },
    /// `@(*)` / `@*` implicit sensitivity-list placeholder — there is no
    /// explicit event expression; the actual sensitivity list is derived
    /// later in the HIR from the procedural block body.
    EventWildcard {
        syntax_id: SyntaxId,
        span: Span,
    },

    // ========================================================================
    // Array literals
    // ========================================================================
    ArrayLiteral {
        syntax_id: SyntaxId,
        elems: &'a [&'a AstExpr<'a>],
        span: Span,
    },
    StructLiteral {
        syntax_id: SyntaxId,
        fields: &'a [AstStructLiteralField<'a>],
        span: Span,
    },

    // ========================================================================
    // Constraint
    // ========================================================================
    Range {
        syntax_id: SyntaxId,
        range: &'a AstRange<'a>,
        span: Span,
    },
    // A single item in a dist: value := weight or value :/ weight
    DistItem {
        syntax_id: SyntaxId,
        value: &'a AstExpr<'a>,
        weight: Option<&'a AstExpr<'a>>, // present with := w, otherwise None
        span: Span,
    },
}

impl<'a> AstExpr<'a> {
    pub fn span(&self) -> Span {
        match self {
            AstExpr::LiteralInt { span, .. } => *span,
            AstExpr::LiteralReal { span, .. } => *span,
            AstExpr::LiteralString { span, .. } => *span,
            AstExpr::LiteralTime { span, .. } => *span,
            AstExpr::Identifier { span, .. } => *span,
            AstExpr::HierarchicalPath { span, .. } => *span,
            AstExpr::UnaryOp { span, .. } => *span,
            AstExpr::PostIncrement { span, .. } => *span,
            AstExpr::BinaryOp { span, .. } => *span,
            AstExpr::SeqDelay { span, .. } => *span,
            AstExpr::Conditional { span, .. } => *span,
            AstExpr::MemberAccess { span, .. } => *span,
            AstExpr::Index { span, .. } => *span,
            AstExpr::Slice { span, .. } => *span,
            AstExpr::PartSelect { span, .. } => *span,
            AstExpr::Call { span, .. } => *span,
            AstExpr::SystemCall { span, .. } => *span,
            AstExpr::Cast { span, .. } => *span,
            AstExpr::Concatenate { span, .. } => *span,
            AstExpr::Replicate { span, .. } => *span,
            AstExpr::Stream { span, .. } => *span,
            AstExpr::Inside { span, .. } => *span,
            AstExpr::Dist { span, .. } => *span,
            AstExpr::Matches { span, .. } => *span,
            AstExpr::EventExpr { span, .. } => *span,
            AstExpr::EventList { span, .. } => *span,
            AstExpr::EventWildcard { span, .. } => *span,
            AstExpr::ArrayLiteral { span, .. } => *span,
            AstExpr::StructLiteral { span, .. } => *span,
            AstExpr::Range { span, .. } => *span,
            AstExpr::DistItem { span, .. } => *span,
        }
    }

    /// Returns this expression's syntax_id.
    ///
    /// Every AstExpr variant carries a `syntax_id` (assigned by the parser).
    /// This is the canonical handle used to look up resolved semantic info
    /// (type, symbol binding) in the SemaContext annotation pool.
    pub fn syntax_id(&self) -> SyntaxId {
        match self {
            AstExpr::LiteralInt { syntax_id, .. }
            | AstExpr::LiteralReal { syntax_id, .. }
            | AstExpr::LiteralString { syntax_id, .. }
            | AstExpr::LiteralTime { syntax_id, .. }
            | AstExpr::Identifier { syntax_id, .. }
            | AstExpr::HierarchicalPath { syntax_id, .. }
            | AstExpr::UnaryOp { syntax_id, .. }
            | AstExpr::PostIncrement { syntax_id, .. }
            | AstExpr::BinaryOp { syntax_id, .. }
            | AstExpr::SeqDelay { syntax_id, .. }
            | AstExpr::Conditional { syntax_id, .. }
            | AstExpr::MemberAccess { syntax_id, .. }
            | AstExpr::Index { syntax_id, .. }
            | AstExpr::Slice { syntax_id, .. }
            | AstExpr::PartSelect { syntax_id, .. }
            | AstExpr::Call { syntax_id, .. }
            | AstExpr::SystemCall { syntax_id, .. }
            | AstExpr::Cast { syntax_id, .. }
            | AstExpr::Concatenate { syntax_id, .. }
            | AstExpr::Replicate { syntax_id, .. }
            | AstExpr::Stream { syntax_id, .. }
            | AstExpr::Inside { syntax_id, .. }
            | AstExpr::Dist { syntax_id, .. }
            | AstExpr::Matches { syntax_id, .. }
            | AstExpr::EventExpr { syntax_id, .. }
            | AstExpr::EventList { syntax_id, .. }
            | AstExpr::EventWildcard { syntax_id, .. }
            | AstExpr::ArrayLiteral { syntax_id, .. }
            | AstExpr::StructLiteral { syntax_id, .. }
            | AstExpr::Range { syntax_id, .. }
            | AstExpr::DistItem { syntax_id, .. } => *syntax_id,
        }
    }
}

// ============================================================================
// Operator enums
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Plus,       // +
    Minus,      // -
    LogicalNot, // !
    BitNot,     // ~
    BitAnd,     // & (reduction)
    BitNand,    // ~&
    BitOr,      // | (reduction)
    BitNor,     // ~|
    BitXor,     // ^ (reduction)
    BitXnor,    // ~^ or ^~
    ReductionAnd,
    ReductionOr,
    ReductionXor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Power,
    LShift,
    RShift,
    ArithLShift,
    ArithRShift,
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
    WildcardCaseEq,
    WildcardCaseNeq,
    LogicalAnd,
    LogicalOr,
    BitAnd,
    BitOr,
    BitXor,
    BitXnor,
    Inside,
    Dist,
    Matches,
    Implication, // ->
    Equivalence, // <->
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamDirection {
    LeftToRight, // <<
    RightToLeft, // >>
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    Posedge,
    Negedge,
    Edge,
    Any,
}

#[derive(Debug, Clone)]
pub struct AstDistItem<'a> {
    pub syntax_id: SyntaxId,
    pub expr: &'a AstExpr<'a>,
    pub weight: &'a AstExpr<'a>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct AstStructLiteralField<'a> {
    pub syntax_id: SyntaxId,
    pub name: SymbolId,
    pub value: &'a AstExpr<'a>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct AstEvent<'a> {
    pub syntax_id: SyntaxId,
    pub edge: Option<EdgeKind>,
    pub expr: &'a AstExpr<'a>,
    pub span: Span,
}

#[derive(Debug, Clone, Copy)]
pub enum EdgeKind {
    Posedge,
    Negedge,
    Edge, // `edge` in SV
}

/// A `[msb:lsb]` range, used for type bit-width declarations
#[derive(Debug, Clone)]
pub struct AstRange<'a> {
    pub syntax_id: SyntaxId,
    pub msb: &'a AstExpr<'a>,
    pub lsb: &'a AstExpr<'a>,
    pub span: Span,
}
