// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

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
