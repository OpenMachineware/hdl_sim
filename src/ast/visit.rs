//! Visitor 模式支持
//!
//! 提供 AST 遍历的 Visitor trait，方便后续分析、转换、代码生成。

use crate::ast::decl::AstDecl;
use crate::ast::expr::AstExpr;
use crate::ast::node::AstNode;
use crate::ast::node::AstNodeKind;
use crate::ast::stmt::AstStmt;
use crate::ast::r#type::AstType;

/// 不可变 Visitor
pub trait Visitor<'ast> {
    type Output;

    fn visit_node(&mut self, node: &'ast AstNode) -> Self::Output {
        // 匹配AstNode的内部kind，而非顶层枚举（适配新的AstNode结构）
        // node.syntax_id()后续可用于SemanticDB查询，当前暂不处理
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
// 默认空实现（方便快速实现自定义 Visitor）
// ============================================================================

pub struct NoopVisitor;

impl<'ast> Visitor<'ast> for NoopVisitor {
    type Output = ();

    fn visit_decl(&mut self, _decl: &'ast AstDecl) -> Self::Output {}
    fn visit_stmt(&mut self, _stmt: &'ast AstStmt) -> Self::Output {}
    fn visit_expr(&mut self, _expr: &'ast AstExpr) -> Self::Output {}
    fn visit_type(&mut self, _ty: &'ast AstType) -> Self::Output {}
}
