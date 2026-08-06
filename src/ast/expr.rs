//! SystemVerilog 表达式 AST

use crate::ast::literal::{IntegerBase, TimeUnit};
use crate::ast::r#type::AstType;
use crate::base::{NodeId, Span, StringId, SymbolId};

/// 表达式节点（带生命周期，在 Arena 中分配）
#[derive(Debug, Clone)]
pub enum AstExpr<'a> {
    // ========================================================================
    // 字面量
    // ========================================================================
    LiteralInt {
        node_id: NodeId,
        value: String, // digits
        width: Option<u64>,
        signed: bool,
        base: IntegerBase,
        span: Span,
    },
    LiteralReal {
        node_id: NodeId,
        value: f64,
        span: Span,
    },
    LiteralString {
        node_id: NodeId,
        value: StringId,
        span: Span,
    },
    LiteralTime {
        node_id: NodeId,
        value: f64,
        unit: TimeUnit,
        span: Span,
    },

    // ========================================================================
    // 标识符 / 路径
    // ========================================================================
    Identifier {
        node_id: NodeId,
        name: SymbolId,
        span: Span,
    },
    HierarchicalPath {
        node_id: NodeId,
        segments: &'a [SymbolId],
        span: Span,
    },

    // ========================================================================
    // 一元运算
    // ========================================================================
    UnaryOp {
        node_id: NodeId,
        op: UnaryOp,
        operand: &'a AstExpr<'a>,
        span: Span,
    },
    // ++ --
    PostIncrement {
        node_id: NodeId,
        operand: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // 二元运算
    // ========================================================================
    BinaryOp {
        node_id: NodeId,
        op: BinaryOp,
        left: &'a AstExpr<'a>,
        right: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // 序列延迟: a ##1 b
    // ========================================================================
    SeqDelay {
        node_id: NodeId,
        left: &'a AstExpr<'a>,
        delay: &'a AstExpr<'a>,
        right: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // 条件运算 ( ? : )
    // ========================================================================
    Conditional {
        node_id: NodeId,
        cond: &'a AstExpr<'a>,
        then_expr: &'a AstExpr<'a>,
        else_expr: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // 成员访问 / 索引 / 切片
    // ========================================================================
    MemberAccess {
        node_id: NodeId,
        object: &'a AstExpr<'a>,
        field: SymbolId,
        span: Span,
    },
    Index {
        node_id: NodeId,
        array: &'a AstExpr<'a>,
        index: &'a AstExpr<'a>,
        span: Span,
    },
    Slice {
        node_id: NodeId,
        array: &'a AstExpr<'a>,
        left: &'a AstExpr<'a>,
        right: &'a AstExpr<'a>,
        span: Span,
    },
    PartSelect {
        node_id: NodeId,
        array: &'a AstExpr<'a>,
        msb: &'a AstExpr<'a>,
        lsb: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // 函数 / 任务调用
    // ========================================================================
    Call {
        node_id: NodeId,
        func: &'a AstExpr<'a>,
        args: &'a [&'a AstExpr<'a>],
        span: Span,
    },

    // ========================================================================
    // 系统调用 ($display, $time, etc.)
    // ========================================================================
    SystemCall {
        node_id: NodeId,
        name: SymbolId,
        args: &'a [&'a AstExpr<'a>],
        span: Span,
    },

    // ========================================================================
    // 类型转换 ( ' )
    // ========================================================================
    Cast {
        node_id: NodeId,
        ty: &'a AstType<'a>,
        expr: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // 连接 / 复制
    // ========================================================================
    Concatenate {
        node_id: NodeId,
        elems: &'a [&'a AstExpr<'a>],
        span: Span,
    },
    Replicate {
        node_id: NodeId,
        count: &'a AstExpr<'a>,
        expr: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // 流操作符 (<<, >>)
    // ========================================================================
    Stream {
        node_id: NodeId,
        direction: StreamDirection,
        slice: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // 通配符 (inside, dist, matches)
    // ========================================================================
    Inside {
        node_id: NodeId,
        expr: &'a AstExpr<'a>,
        set: &'a [&'a AstExpr<'a>],
        span: Span,
    },
    Dist {
        node_id: NodeId,
        expr: &'a AstExpr<'a>,
        dist_list: &'a [AstDistItem<'a>],
        span: Span,
    },
    Matches {
        node_id: NodeId,
        expr: &'a AstExpr<'a>,
        pattern: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // 事件表达式
    // ========================================================================
    EventExpr {
        node_id: NodeId,
        kind: EventKind,
        expr: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // 数组字面量
    // ========================================================================
    ArrayLiteral {
        node_id: NodeId,
        elems: &'a [&'a AstExpr<'a>],
        span: Span,
    },
    StructLiteral {
        node_id: NodeId,
        fields: &'a [AstStructLiteralField<'a>],
        span: Span,
    },

    // ========================================================================
    // constraint
    // ========================================================================
    Range {
        node_id: NodeId,
        range: &'a AstRange<'a>,
        span: Span,
    },
    // dist 里的单项: value := weight 或 value :/ weight
    DistItem {
        node_id: NodeId,
        value: &'a AstExpr<'a>,
        weight: Option<&'a AstExpr<'a>>, // := w 有，否则 None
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
            AstExpr::ArrayLiteral { span, .. } => *span,
            AstExpr::StructLiteral { span, .. } => *span,
            AstExpr::Range { span, .. } => *span,
            AstExpr::DistItem { span, .. } => *span,
        }
    }
}

// ============================================================================
// 运算符枚举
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
    BitXnor,    // ~^ 或 ^~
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
    pub node_id: NodeId,
    pub expr: &'a AstExpr<'a>,
    pub weight: &'a AstExpr<'a>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct AstStructLiteralField<'a> {
    pub node_id: NodeId,
    pub name: SymbolId,
    pub value: &'a AstExpr<'a>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct AstEvent<'a> {
    pub node_id: NodeId,
    pub edge: Option<EdgeKind>,
    pub expr: &'a AstExpr<'a>,
    pub span: Span,
}

#[derive(Debug, Clone, Copy)]
pub enum EdgeKind {
    Posedge,
    Negedge,
    Edge, // SV 里的 `edge`
}

/// `[msb:lsb]` 范围，用于类型位宽声明
#[derive(Debug, Clone)]
pub struct AstRange<'a> {
    pub node_id: NodeId,
    pub msb: &'a AstExpr<'a>,
    pub lsb: &'a AstExpr<'a>,
    pub span: Span,
}
