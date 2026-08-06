//! AST 统一节点枚举

use crate::ast::decl::AstDecl;
use crate::ast::expr::AstExpr;
use crate::ast::stmt::AstStmt;
use crate::base::{Span, SyntaxId};

#[derive(Debug, Clone)]
pub struct AstNode<'a> {
    /// 全局唯一节点ID，Parser创建AST节点时分配，AST生命周期内有效
    /// AST Arena释放后此ID自动失效，不会泄露到VHIR及后续阶段
    pub syntax_id: SyntaxId,
    /// AST节点类型（原枚举逻辑下沉为内部kind）
    pub kind: AstNodeKind<'a>,
    pub span: Span,
}
/// 原AstNode枚举的逻辑变体，现在作为AstNode的内部kind
#[derive(Debug, Clone)]
pub enum AstNodeKind<'a> {
    Decl(&'a AstDecl<'a>),
    Stmt(&'a AstStmt<'a>),
    Expr(&'a AstExpr<'a>),
}

impl<'a> AstNode<'a> {
    /// 构造函数：仅由Parser在创建AST节点时调用，强制传入NodeId
    pub fn new(syntax_id: SyntaxId, kind: AstNodeKind<'a>, span: Span) -> Self {
        Self { syntax_id, kind, span }
    }
    /// 获取节点Span（用于错误定位，Span基于FileRepo存活，不受AST Arena释放影响）
    pub fn span(&self) -> Span {
        self.span
    }
    /// 获取节点ID，供Sema阶段查询SemanticDB使用
    pub fn syntax_id(&self) -> SyntaxId {
        self.syntax_id
    }
    /// 兼容后续Visitor遍历：匹配内部kind
    pub fn kind(&self) -> &AstNodeKind<'a> {
        &self.kind
    }
}
