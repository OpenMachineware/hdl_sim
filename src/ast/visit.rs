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

//! Visitor pattern support
//!
//! Provides a Visitor trait for traversing the AST, to ease later analysis,
//! transformation, and code generation.

use crate::ast::decl::AstDecl;
use crate::ast::expr::AstExpr;
use crate::ast::node::AstNode;
use crate::ast::node::AstNodeKind;
use crate::ast::stmt::AstStmt;
use crate::ast::r#type::AstType;

/// Immutable visitor
pub trait Visitor<'ast> {
    type Output;

    fn visit_node(&mut self, node: &'ast AstNode) -> Self::Output {
        // Match the inner kind of AstNode, not the top-level enum (adapting
        // to the new AstNode structure).
        // node.syntax_id() can later be used for SemanticDB queries; not
        // handled for now.
        match node.kind() {
            AstNodeKind::Decl(decl) => self.visit_decl(decl),
            AstNodeKind::Stmt(stmt) => self.visit_stmt(stmt),
            AstNodeKind::Expr(expr) => self.visit_expr(expr),
        }
    }

    fn visit_decl(&mut self, decl: &'ast AstDecl) -> Self::Output;
    fn visit_stmt(&mut self, stmt: &'ast AstStmt) -> Self::Output;
    fn visit_expr(&mut self, expr: &'ast AstExpr) -> Self::Output;
    fn visit_type(&mut self, ty: &'ast AstType) -> Self::Output;
}

// ============================================================================
// Default no-op implementation (for quickly implementing a custom Visitor)
// ============================================================================

pub struct NoopVisitor;

impl<'ast> Visitor<'ast> for NoopVisitor {
    type Output = ();

    fn visit_decl(&mut self, _decl: &'ast AstDecl) -> Self::Output {}
    fn visit_stmt(&mut self, _stmt: &'ast AstStmt) -> Self::Output {}
    fn visit_expr(&mut self, _expr: &'ast AstExpr) -> Self::Output {}
    fn visit_type(&mut self, _ty: &'ast AstType) -> Self::Output {}
}
