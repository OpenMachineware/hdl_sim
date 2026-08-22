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

//! Unified AST node enum

use crate::ast::decl::AstDecl;
use crate::ast::expr::AstExpr;
use crate::ast::stmt::AstStmt;
use crate::base::{Span, SyntaxId};

#[derive(Debug, Clone)]
pub struct AstNode<'a> {
    /// Globally unique node ID, assigned by the Parser when creating an AST
    /// node; valid for the lifetime of the AST.
    /// After the AST Arena is released this ID becomes invalid and does not
    /// leak into the HIR or later stages.
    pub syntax_id: SyntaxId,
    /// AST node type (the original enum logic is flattened into an inner kind)
    pub kind: AstNodeKind<'a>,
    pub span: Span,
}
/// The logical variants of the original AstNode enum, now used as the inner
/// kind of AstNode.
#[derive(Debug, Clone)]
pub enum AstNodeKind<'a> {
    Decl(&'a AstDecl<'a>),
    Stmt(&'a AstStmt<'a>),
    Expr(&'a AstExpr<'a>),
}

impl<'a> AstNode<'a> {
    /// Constructor: only called by the Parser when creating an AST node, and
    /// requires a NodeId.
    pub fn new(syntax_id: SyntaxId, kind: AstNodeKind<'a>, span: Span) -> Self {
        Self { syntax_id, kind, span }
    }
    /// Returns the node Span (for error location; Spans live as long as the
    /// SourceDb and are unaffected by AST Arena release).
    pub fn span(&self) -> Span {
        self.span
    }
    /// Returns the node ID for the Sema stage to query the SemanticDB.
    pub fn syntax_id(&self) -> SyntaxId {
        self.syntax_id
    }
    /// For compatibility with the later Visitor traversal:
    /// match the inner kind.
    pub fn kind(&self) -> &AstNodeKind<'a> {
        &self.kind
    }
}
