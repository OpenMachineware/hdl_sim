//! SystemVerilog 语句 AST

use crate::ast::decl::{AstDecl, AstGenItem};
use crate::ast::expr::{AstEvent, AstExpr};
use crate::base::{NodeId, Span, SymbolId};

/// 语句节点（带生命周期，在 Arena 中分配）
#[derive(Debug, Clone)]
pub enum AstStmt<'a> {
    // ========================================================================
    // 过程块
    // ========================================================================
    Begin {
        node_id: NodeId,
        items: &'a [AstStmt<'a>],
        span: Span,
    },
    Fork {
        node_id: NodeId,
        items: &'a [AstStmt<'a>],
        join_type: JoinType,
        span: Span,
    },
    Always {
        node_id: NodeId,
        event: &'a AstEvent<'a>, // 或者直接用 &'a AstExpr<'a> 暂时
        body: &'a AstStmt<'a>,
        span: Span,
    },
    Initial {
        node_id: NodeId,
        body: &'a AstStmt<'a>,
        span: Span,
    },
    Final {
        node_id: NodeId,
        body: &'a AstStmt<'a>,
        span: Span,
    },
    ImmediateAssert {
        node_id: NodeId,
        cond: &'a AstExpr<'a>,
        then_branch: Option<&'a AstStmt<'a>>,
        else_branch: Option<&'a AstStmt<'a>>,
        span: Span,
    },
    AlwaysComb {
        node_id: NodeId,
        body: &'a AstStmt<'a>,
        span: Span,
    },
    AlwaysFf {
        node_id: NodeId,
        event: &'a AstEvent<'a>,
        body: &'a AstStmt<'a>,
        span: Span,
    },
    AlwaysLatch {
        node_id: NodeId,
        body: &'a AstStmt<'a>,
        span: Span,
    },
    DelayControl {
        node_id: NodeId,
        delay: &'a AstExpr<'a>,
        body: &'a AstStmt<'a>,
        span: Span,
    },

    // ========================================================================
    // 控制流
    // ========================================================================
    If {
        node_id: NodeId,
        cond: &'a AstExpr<'a>,
        then_block: &'a AstStmt<'a>,
        else_block: Option<&'a AstStmt<'a>>,
        span: Span,
    },
    Case {
        node_id: NodeId,
        expr: &'a AstExpr<'a>,
        items: &'a [AstCaseItem<'a>],
        span: Span,
    },
    For {
        node_id: NodeId,
        init: Option<&'a AstStmt<'a>>,
        cond: Option<&'a AstExpr<'a>>,
        step: Option<&'a AstStmt<'a>>,
        body: &'a AstStmt<'a>,
        span: Span,
    },
    While {
        node_id: NodeId,
        cond: &'a AstExpr<'a>,
        body: &'a AstStmt<'a>,
        span: Span,
    },
    DoWhile {
        node_id: NodeId,
        body: &'a AstStmt<'a>,
        cond: &'a AstExpr<'a>,
        span: Span,
    },
    Repeat {
        node_id: NodeId,
        count: &'a AstExpr<'a>,
        body: &'a AstStmt<'a>,
        span: Span,
    },
    Forever {
        node_id: NodeId,
        body: &'a AstStmt<'a>,
        span: Span,
    },
    Foreach {
        node_id: NodeId,
        array: &'a AstExpr<'a>,
        vars: &'a [SymbolId],
        body: &'a AstStmt<'a>,
        span: Span,
    },

    // ========================================================================
    // 跳转
    // ========================================================================
    Break {
        node_id: NodeId,
        span: Span,
    },
    Continue {
        node_id: NodeId,
        span: Span,
    },
    Return {
        node_id: NodeId,
        expr: Option<&'a AstExpr<'a>>,
        span: Span,
    },
    Disable {
        node_id: NodeId,
        target: DisableTarget<'a>,
        span: Span,
    },
    DisableFork {
        node_id: NodeId,
        span: Span,
    },

    // ========================================================================
    // 赋值
    // ========================================================================
    Assign {
        node_id: NodeId,
        lhs: &'a AstExpr<'a>,
        rhs: &'a AstExpr<'a>,
        span: Span,
    },
    AssignOp {
        node_id: NodeId,
        op: AssignOp,
        lhs: &'a AstExpr<'a>,
        rhs: &'a AstExpr<'a>,
        span: Span,
    },
    Deassign {
        node_id: NodeId,
        lhs: &'a AstExpr<'a>,
        span: Span,
    },
    Force {
        node_id: NodeId,
        lhs: &'a AstExpr<'a>,
        rhs: &'a AstExpr<'a>,
        span: Span,
    },
    Release {
        node_id: NodeId,
        lhs: &'a AstExpr<'a>,
        span: Span,
    },
    BlockingAssign {
        node_id: NodeId,
        lhs: &'a AstExpr<'a>,
        rhs: &'a AstExpr<'a>,
        span: Span,
    },
    NonblockingAssign {
        node_id: NodeId,
        lhs: &'a AstExpr<'a>,
        rhs: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // 过程控制
    // ========================================================================
    EventControl {
        node_id: NodeId,
        event: &'a AstExpr<'a>,
        stmt: &'a AstStmt<'a>,
        span: Span,
    },
    Wait {
        node_id: NodeId,
        cond: &'a AstExpr<'a>,
        stmt: Option<&'a AstStmt<'a>>,
        span: Span,
    },
    WaitFork {
        node_id: NodeId,
        span: Span,
    },
    WaitOrder {
        node_id: NodeId,
        events: &'a [&'a AstExpr<'a>],
        span: Span,
    },

    // ========================================================================
    // 声明语句
    // ========================================================================
    Decl {
        node_id: NodeId,
        decl: &'a AstDecl<'a>,
        span: Span,
    },

    // ========================================================================
    // 表达式语句
    // ========================================================================
    ExprStmt {
        node_id: NodeId,
        expr: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // 空语句
    // ========================================================================
    Empty {
        node_id: NodeId,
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
// 辅助结构体
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinType {
    Join,     // join
    JoinAny,  // join_any
    JoinNone, // join_none
}

#[derive(Debug, Clone)]
pub struct AstCaseItem<'a> {
    pub node_id: NodeId,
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
    pub node_id: NodeId,
    // 空切片 = default 分支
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
