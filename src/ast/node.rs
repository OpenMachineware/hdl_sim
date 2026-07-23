//! AST 统一节点枚举

use crate::ast::decl::AstDecl;
use crate::ast::expr::AstExpr;
use crate::ast::stmt::AstStmt;
use crate::base::Span;

/// AST 顶层节点枚举（带生命周期）
#[derive(Debug, Clone)]
pub enum AstNode<'a> {
    Decl(&'a AstDecl<'a>, Span),
    Stmt(&'a AstStmt<'a>, Span),
    Expr(&'a AstExpr<'a>, Span),
}

impl<'a> AstNode<'a> {
    pub fn span(&self) -> Span {
        match self {
            AstNode::Decl(_, span) => *span,
            AstNode::Stmt(_, span) => *span,
            AstNode::Expr(_, span) => *span,
        }
    }
}
