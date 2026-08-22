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

//! SystemVerilog statement AST

use crate::ast::decl::{AstDecl, AstGenItem};
use crate::ast::expr::{AstEvent, AstExpr};
use crate::base::{Span, SymbolId, SyntaxId};

/// Statement node (with a lifetime, allocated in the Arena)
#[derive(Debug, Clone)]
pub enum AstStmt<'a> {
    // ========================================================================
    // Procedural blocks
    // ========================================================================
    Begin {
        syntax_id: SyntaxId,
        label: Option<SymbolId>,
        items: &'a [AstStmt<'a>],
        span: Span,
    },
    Fork {
        syntax_id: SyntaxId,
        label: Option<SymbolId>,
        items: &'a [AstStmt<'a>],
        join_type: JoinType,
        span: Span,
    },
    Always {
        syntax_id: SyntaxId,
        event: Option<&'a AstEvent<'a>>,
        body: &'a AstStmt<'a>,
        span: Span,
    },
    Initial {
        syntax_id: SyntaxId,
        body: &'a AstStmt<'a>,
        span: Span,
    },
    Final {
        syntax_id: SyntaxId,
        body: &'a AstStmt<'a>,
        span: Span,
    },
    ImmediateAssert {
        syntax_id: SyntaxId,
        cond: &'a AstExpr<'a>,
        then_branch: Option<&'a AstStmt<'a>>,
        else_branch: Option<&'a AstStmt<'a>>,
        span: Span,
    },
    AlwaysComb {
        syntax_id: SyntaxId,
        body: &'a AstStmt<'a>,
        span: Span,
    },
    AlwaysFf {
        syntax_id: SyntaxId,
        event: &'a AstEvent<'a>,
        body: &'a AstStmt<'a>,
        span: Span,
    },
    AlwaysLatch {
        syntax_id: SyntaxId,
        /// Level-sensitive event control.
        ///
        /// When omitted syntactically (`always_latch begin..end` without
        /// an explicit `@(...)`), the sensitivity list must be derived from
        /// the body later (during HIR elaboration). The AST stores only
        /// what is syntactically present: `Some(event)` when `@(...)` is
        /// explicitly written, or `None` when it is not.
        event: Option<&'a AstEvent<'a>>,
        body: &'a AstStmt<'a>,
        span: Span,
    },
    DelayControl {
        syntax_id: SyntaxId,
        delay: &'a AstExpr<'a>,
        body: &'a AstStmt<'a>,
        span: Span,
    },

    // ========================================================================
    // Control flow
    // ========================================================================
    If {
        syntax_id: SyntaxId,
        cond: &'a AstExpr<'a>,
        then_block: &'a AstStmt<'a>,
        else_block: Option<&'a AstStmt<'a>>,
        span: Span,
    },
    Case {
        syntax_id: SyntaxId,
        expr: &'a AstExpr<'a>,
        items: &'a [AstCaseItem<'a>],
        span: Span,
    },
    For {
        syntax_id: SyntaxId,
        init: Option<&'a AstStmt<'a>>,
        cond: Option<&'a AstExpr<'a>>,
        step: Option<&'a AstStmt<'a>>,
        body: &'a AstStmt<'a>,
        span: Span,
    },
    While {
        syntax_id: SyntaxId,
        cond: &'a AstExpr<'a>,
        body: &'a AstStmt<'a>,
        span: Span,
    },
    DoWhile {
        syntax_id: SyntaxId,
        body: &'a AstStmt<'a>,
        cond: &'a AstExpr<'a>,
        span: Span,
    },
    Repeat {
        syntax_id: SyntaxId,
        count: &'a AstExpr<'a>,
        body: &'a AstStmt<'a>,
        span: Span,
    },
    Forever {
        syntax_id: SyntaxId,
        body: &'a AstStmt<'a>,
        span: Span,
    },
    Foreach {
        syntax_id: SyntaxId,
        array: &'a AstExpr<'a>,
        vars: &'a [SymbolId],
        body: &'a AstStmt<'a>,
        span: Span,
    },

    // ========================================================================
    // Jumps
    // ========================================================================
    Break {
        syntax_id: SyntaxId,
        span: Span,
    },
    Continue {
        syntax_id: SyntaxId,
        span: Span,
    },
    Return {
        syntax_id: SyntaxId,
        expr: Option<&'a AstExpr<'a>>,
        span: Span,
    },
    Disable {
        syntax_id: SyntaxId,
        target: DisableTarget<'a>,
        span: Span,
    },
    DisableFork {
        syntax_id: SyntaxId,
        span: Span,
    },

    // ========================================================================
    // Assignments
    // ========================================================================
    Assign {
        syntax_id: SyntaxId,
        lhs: &'a AstExpr<'a>,
        rhs: &'a AstExpr<'a>,
        span: Span,
    },
    AssignOp {
        syntax_id: SyntaxId,
        op: AssignOp,
        lhs: &'a AstExpr<'a>,
        rhs: &'a AstExpr<'a>,
        span: Span,
    },
    Deassign {
        syntax_id: SyntaxId,
        lhs: &'a AstExpr<'a>,
        span: Span,
    },
    Force {
        syntax_id: SyntaxId,
        lhs: &'a AstExpr<'a>,
        rhs: &'a AstExpr<'a>,
        span: Span,
    },
    Release {
        syntax_id: SyntaxId,
        lhs: &'a AstExpr<'a>,
        span: Span,
    },
    BlockingAssign {
        syntax_id: SyntaxId,
        lhs: &'a AstExpr<'a>,
        rhs: &'a AstExpr<'a>,
        span: Span,
    },
    NonblockingAssign {
        syntax_id: SyntaxId,
        lhs: &'a AstExpr<'a>,
        rhs: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // Procedural control
    // ========================================================================
    EventControl {
        syntax_id: SyntaxId,
        event: &'a AstExpr<'a>,
        stmt: &'a AstStmt<'a>,
        span: Span,
    },
    Wait {
        syntax_id: SyntaxId,
        cond: &'a AstExpr<'a>,
        stmt: Option<&'a AstStmt<'a>>,
        span: Span,
    },
    WaitFork {
        syntax_id: SyntaxId,
        span: Span,
    },
    WaitOrder {
        syntax_id: SyntaxId,
        events: &'a [&'a AstExpr<'a>],
        span: Span,
    },

    // ========================================================================
    // Declaration statements
    // ========================================================================
    Decl {
        syntax_id: SyntaxId,
        decl: &'a AstDecl<'a>,
        span: Span,
    },

    // ========================================================================
    // Expression statements
    // ========================================================================
    ExprStmt {
        syntax_id: SyntaxId,
        expr: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // Empty statements
    // ========================================================================
    Empty {
        syntax_id: SyntaxId,
        span: Span,
    },
}

impl<'a> AstStmt<'a> {
    pub fn span(&self) -> Span {
        match self {
            AstStmt::Begin { span, .. } => *span,
            AstStmt::Fork { span, .. } => *span,
            AstStmt::Always { span, .. } => *span,
            AstStmt::Initial { span, .. } => *span,
            AstStmt::Final { span, .. } => *span,
            AstStmt::ImmediateAssert { span, .. } => *span,
            AstStmt::AlwaysComb { span, .. } => *span,
            AstStmt::AlwaysFf { span, .. } => *span,
            AstStmt::AlwaysLatch { span, .. } => *span,
            AstStmt::DelayControl { span, .. } => *span,
            AstStmt::If { span, .. } => *span,
            AstStmt::Case { span, .. } => *span,
            AstStmt::For { span, .. } => *span,
            AstStmt::While { span, .. } => *span,
            AstStmt::DoWhile { span, .. } => *span,
            AstStmt::Repeat { span, .. } => *span,
            AstStmt::Forever { span, .. } => *span,
            AstStmt::Foreach { span, .. } => *span,
            AstStmt::Break { span, .. } => *span,
            AstStmt::Continue { span, .. } => *span,
            AstStmt::Return { span, .. } => *span,
            AstStmt::Disable { span, .. } => *span,
            AstStmt::DisableFork { span, .. } => *span,
            AstStmt::Assign { span, .. } => *span,
            AstStmt::AssignOp { span, .. } => *span,
            AstStmt::Deassign { span, .. } => *span,
            AstStmt::Force { span, .. } => *span,
            AstStmt::Release { span, .. } => *span,
            AstStmt::BlockingAssign { span, .. } => *span,
            AstStmt::NonblockingAssign { span, .. } => *span,
            AstStmt::EventControl { span, .. } => *span,
            AstStmt::Wait { span, .. } => *span,
            AstStmt::WaitFork { span, .. } => *span,
            AstStmt::WaitOrder { span, .. } => *span,
            AstStmt::Decl { span, .. } => *span,
            AstStmt::ExprStmt { span, .. } => *span,
            AstStmt::Empty { span, .. } => *span,
        }
    }
}

// ============================================================================
// Helper structures
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinType {
    Join,     // join
    JoinAny,  // join_any
    JoinNone, // join_none
}

#[derive(Debug, Clone)]
pub struct AstCaseItem<'a> {
    pub syntax_id: SyntaxId,
    pub patterns: &'a [&'a AstExpr<'a>],
    pub stmt: &'a AstStmt<'a>,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignOp {
    Plus,
    Minus,
    Mul,
    Div,
    Mod,
    And,
    Or,
    Xor,
    LShift,
    RShift,
    ArithLShift,
    ArithRShift,
}

#[derive(Debug, Clone)]
pub struct AstGenCaseItem<'a> {
    pub syntax_id: SyntaxId,
    // empty slice = default branch
    pub patterns: &'a [&'a AstExpr<'a>],
    pub items: &'a [AstGenItem<'a>],
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum DisableTarget<'a> {
    Fork,                  // disable fork;
    Label(SymbolId),       // disable block_label;
    Expr(&'a AstExpr<'a>), // disable some_hierarchical_path;
}
