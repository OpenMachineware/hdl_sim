//! SystemVerilog 语句 AST

use crate::ast::decl::{AstDecl, AstGenItem};
use crate::ast::expr::{AstEvent, AstExpr};
use crate::base::{Span, SymbolId};

/// 语句节点（带生命周期，在 Arena 中分配）
#[derive(Debug, Clone)]
pub enum AstStmt<'a> {
    // ========================================================================
    // 过程块
    // ========================================================================
    Begin {
        items: &'a [AstStmt<'a>],
        span: Span,
    },
    Fork {
        items: &'a [AstStmt<'a>],
        join_type: JoinType,
        span: Span,
    },
    Always {
        event: &'a AstEvent<'a>, // 或者直接用 &'a AstExpr<'a> 暂时
        body: &'a AstStmt<'a>,
        span: Span,
    },
    Initial {
        body: &'a AstStmt<'a>,
        span: Span,
    },
    Final {
        body: &'a AstStmt<'a>,
        span: Span,
    },
    ImmediateAssert {
        cond: &'a AstExpr<'a>,
        then_branch: Option<&'a AstStmt<'a>>,
        else_branch: Option<&'a AstStmt<'a>>,
        span: Span,
    },
    AlwaysComb {
        body: &'a AstStmt<'a>,
        span: Span,
    },
    AlwaysFf {
        event: &'a AstEvent<'a>,
        body: &'a AstStmt<'a>,
        span: Span,
    },
    AlwaysLatch {
        body: &'a AstStmt<'a>,
        span: Span,
    },
    DelayControl {
        delay: &'a AstExpr<'a>,
        body: &'a AstStmt<'a>,
        span: Span,
    },

    // ========================================================================
    // 控制流
    // ========================================================================
    If {
        cond: &'a AstExpr<'a>,
        then_block: &'a AstStmt<'a>,
        else_block: Option<&'a AstStmt<'a>>,
        span: Span,
    },
    Case {
        expr: &'a AstExpr<'a>,
        items: &'a [AstCaseItem<'a>],
        span: Span,
    },
    For {
        init: Option<&'a AstStmt<'a>>,
        cond: Option<&'a AstExpr<'a>>,
        step: Option<&'a AstStmt<'a>>,
        body: &'a AstStmt<'a>,
        span: Span,
    },
    While {
        cond: &'a AstExpr<'a>,
        body: &'a AstStmt<'a>,
        span: Span,
    },
    DoWhile {
        body: &'a AstStmt<'a>,
        cond: &'a AstExpr<'a>,
        span: Span,
    },
    Repeat {
        count: &'a AstExpr<'a>,
        body: &'a AstStmt<'a>,
        span: Span,
    },
    Forever {
        body: &'a AstStmt<'a>,
        span: Span,
    },
    Foreach {
        array: &'a AstExpr<'a>,
        vars: &'a [SymbolId],
        body: &'a AstStmt<'a>,
        span: Span,
    },

    // ========================================================================
    // 跳转
    // ========================================================================
    Break {
        span: Span,
    },
    Continue {
        span: Span,
    },
    Return {
        expr: Option<&'a AstExpr<'a>>,
        span: Span,
    },
    Disable {
        target: DisableTarget<'a>,
        span: Span,
    },
    DisableFork {
        span: Span,
    },

    // ========================================================================
    // 赋值
    // ========================================================================
    Assign {
        lhs: &'a AstExpr<'a>,
        rhs: &'a AstExpr<'a>,
        span: Span,
    },
    AssignOp {
        op: AssignOp,
        lhs: &'a AstExpr<'a>,
        rhs: &'a AstExpr<'a>,
        span: Span,
    },
    Deassign {
        lhs: &'a AstExpr<'a>,
        span: Span,
    },
    Force {
        lhs: &'a AstExpr<'a>,
        rhs: &'a AstExpr<'a>,
        span: Span,
    },
    Release {
        lhs: &'a AstExpr<'a>,
        span: Span,
    },
    BlockingAssign {
        lhs: &'a AstExpr<'a>,
        rhs: &'a AstExpr<'a>,
        span: Span,
    },
    NonblockingAssign {
        lhs: &'a AstExpr<'a>,
        rhs: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // 过程控制
    // ========================================================================
    EventControl {
        event: &'a AstExpr<'a>,
        stmt: &'a AstStmt<'a>,
        span: Span,
    },
    Wait {
        cond: &'a AstExpr<'a>,
        stmt: Option<&'a AstStmt<'a>>,
        span: Span,
    },
    WaitFork {
        span: Span,
    },
    WaitOrder {
        events: &'a [&'a AstExpr<'a>],
        span: Span,
    },

    // ========================================================================
    // 声明语句
    // ========================================================================
    Decl {
        decl: &'a AstDecl<'a>,
        span: Span,
    },

    // ========================================================================
    // 表达式语句
    // ========================================================================
    ExprStmt {
        expr: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // 空语句
    // ========================================================================
    Empty {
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
