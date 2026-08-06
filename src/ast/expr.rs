//! SystemVerilog 表达式 AST

use crate::ast::literal::{IntegerBase, TimeUnit};
use crate::ast::r#type::AstType;
use crate::base::{Span, StringId, SymbolId, SyntaxId};

/// 表达式节点（带生命周期，在 Arena 中分配）
#[derive(Debug, Clone)]
pub enum AstExpr<'a> {
    // ========================================================================
    // 字面量
    // ========================================================================
    LiteralInt {
        syntax_id: SyntaxId,
        value: String, // digits
        width: Option<u64>,
        signed: bool,
        base: IntegerBase,
        span: Span,
    },
    LiteralReal {
        syntax_id: SyntaxId,
        value: f64,
        span: Span,
    },
    LiteralString {
        syntax_id: SyntaxId,
        value: StringId,
        span: Span,
    },
    LiteralTime {
        syntax_id: SyntaxId,
        value: f64,
        unit: TimeUnit,
        span: Span,
    },

    // ========================================================================
    // 标识符 / 路径
    // ========================================================================
    Identifier {
        syntax_id: SyntaxId,
        name: SymbolId,
        span: Span,
    },
    HierarchicalPath {
        syntax_id: SyntaxId,
        segments: &'a [SymbolId],
        span: Span,
    },

    // ========================================================================
    // 一元运算
    // ========================================================================
    UnaryOp {
        syntax_id: SyntaxId,
        op: UnaryOp,
        operand: &'a AstExpr<'a>,
        span: Span,
    },
    // ++ --
    PostIncrement {
        syntax_id: SyntaxId,
        operand: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // 二元运算
    // ========================================================================
    BinaryOp {
        syntax_id: SyntaxId,
        op: BinaryOp,
        left: &'a AstExpr<'a>,
        right: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // 序列延迟: a ##1 b
    // ========================================================================
    SeqDelay {
        syntax_id: SyntaxId,
        left: &'a AstExpr<'a>,
        delay: &'a AstExpr<'a>,
        right: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // 条件运算 ( ? : )
    // ========================================================================
    Conditional {
        syntax_id: SyntaxId,
        cond: &'a AstExpr<'a>,
        then_expr: &'a AstExpr<'a>,
        else_expr: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // 成员访问 / 索引 / 切片
    // ========================================================================
    MemberAccess {
        syntax_id: SyntaxId,
        object: &'a AstExpr<'a>,
        field: SymbolId,
        span: Span,
    },
    Index {
        syntax_id: SyntaxId,
        array: &'a AstExpr<'a>,
        index: &'a AstExpr<'a>,
        span: Span,
    },
    Slice {
        syntax_id: SyntaxId,
        array: &'a AstExpr<'a>,
        left: &'a AstExpr<'a>,
        right: &'a AstExpr<'a>,
        span: Span,
    },
    PartSelect {
        syntax_id: SyntaxId,
        array: &'a AstExpr<'a>,
        msb: &'a AstExpr<'a>,
        lsb: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // 函数 / 任务调用
    // ========================================================================
    Call {
        syntax_id: SyntaxId,
        func: &'a AstExpr<'a>,
        args: &'a [&'a AstExpr<'a>],
        span: Span,
    },

    // ========================================================================
    // 系统调用 ($display, $time, etc.)
    // ========================================================================
    SystemCall {
        syntax_id: SyntaxId,
        name: SymbolId,
        args: &'a [&'a AstExpr<'a>],
        span: Span,
    },

    // ========================================================================
    // 类型转换 ( ' )
    // ========================================================================
    Cast {
        syntax_id: SyntaxId,
        ty: &'a AstType<'a>,
        expr: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // 连接 / 复制
    // ========================================================================
    Concatenate {
        syntax_id: SyntaxId,
        elems: &'a [&'a AstExpr<'a>],
        span: Span,
    },
    Replicate {
        syntax_id: SyntaxId,
        count: &'a AstExpr<'a>,
        expr: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // 流操作符 (<<, >>)
    // ========================================================================
    Stream {
        syntax_id: SyntaxId,
        direction: StreamDirection,
        slice: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // 通配符 (inside, dist, matches)
    // ========================================================================
    Inside {
        syntax_id: SyntaxId,
        expr: &'a AstExpr<'a>,
        set: &'a [&'a AstExpr<'a>],
        span: Span,
    },
    Dist {
        syntax_id: SyntaxId,
        expr: &'a AstExpr<'a>,
        dist_list: &'a [AstDistItem<'a>],
        span: Span,
    },
    Matches {
        syntax_id: SyntaxId,
        expr: &'a AstExpr<'a>,
        pattern: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // 事件表达式
    // ========================================================================
    EventExpr {
        syntax_id: SyntaxId,
        kind: EventKind,
        expr: &'a AstExpr<'a>,
        span: Span,
    },
    /// 多事件列表 —— 用于 `@(a or b or posedge rst)` 组合事件控制。
    /// 当 `parse_event_control` 返回单个 `AstEvent` 时，其 `expr` 字段
    /// 可能是 `EventList` 而非单一 signal，提醒下游（VHIR build_event）
    /// 需遍历展开为多个 EventControl 节点。
    EventList {
        syntax_id: SyntaxId,
        events: &'a [&'a AstEvent<'a>],
        span: Span,
    },
    /// `@(*)` / `@*` 隐式敏感列表占位 —— 没有显式事件表达式，
    /// 实际敏感列表由后续 HIR 从过程块 body 推导。
    EventWildcard {
        syntax_id: SyntaxId,
        span: Span,
    },

    // ========================================================================
    // 数组字面量
    // ========================================================================
    ArrayLiteral {
        syntax_id: SyntaxId,
        elems: &'a [&'a AstExpr<'a>],
        span: Span,
    },
    StructLiteral {
        syntax_id: SyntaxId,
        fields: &'a [AstStructLiteralField<'a>],
        span: Span,
    },

    // ========================================================================
    // constraint
    // ========================================================================
    Range {
        syntax_id: SyntaxId,
        range: &'a AstRange<'a>,
        span: Span,
    },
    // dist 里的单项: value := weight 或 value :/ weight
    DistItem {
        syntax_id: SyntaxId,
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
            AstExpr::EventList { span, .. } => *span,
            AstExpr::EventWildcard { span, .. } => *span,
            AstExpr::ArrayLiteral { span, .. } => *span,
            AstExpr::StructLiteral { span, .. } => *span,
            AstExpr::Range { span, .. } => *span,
            AstExpr::DistItem { span, .. } => *span,
        }
    }

    /// Returns this expression's syntax_id.
    ///
    /// Every AstExpr variant carries a `syntax_id` (assigned by the parser).
    /// This is the canonical handle used to look up resolved semantic info
    /// (type, symbol binding) in the SemaContext annotation pool.
    pub fn syntax_id(&self) -> SyntaxId {
        match self {
            AstExpr::LiteralInt { syntax_id, .. }
            | AstExpr::LiteralReal { syntax_id, .. }
            | AstExpr::LiteralString { syntax_id, .. }
            | AstExpr::LiteralTime { syntax_id, .. }
            | AstExpr::Identifier { syntax_id, .. }
            | AstExpr::HierarchicalPath { syntax_id, .. }
            | AstExpr::UnaryOp { syntax_id, .. }
            | AstExpr::PostIncrement { syntax_id, .. }
            | AstExpr::BinaryOp { syntax_id, .. }
            | AstExpr::SeqDelay { syntax_id, .. }
            | AstExpr::Conditional { syntax_id, .. }
            | AstExpr::MemberAccess { syntax_id, .. }
            | AstExpr::Index { syntax_id, .. }
            | AstExpr::Slice { syntax_id, .. }
            | AstExpr::PartSelect { syntax_id, .. }
            | AstExpr::Call { syntax_id, .. }
            | AstExpr::SystemCall { syntax_id, .. }
            | AstExpr::Cast { syntax_id, .. }
            | AstExpr::Concatenate { syntax_id, .. }
            | AstExpr::Replicate { syntax_id, .. }
            | AstExpr::Stream { syntax_id, .. }
            | AstExpr::Inside { syntax_id, .. }
            | AstExpr::Dist { syntax_id, .. }
            | AstExpr::Matches { syntax_id, .. }
            | AstExpr::EventExpr { syntax_id, .. }
            | AstExpr::EventList { syntax_id, .. }
            | AstExpr::EventWildcard { syntax_id, .. }
            | AstExpr::ArrayLiteral { syntax_id, .. }
            | AstExpr::StructLiteral { syntax_id, .. }
            | AstExpr::Range { syntax_id, .. }
            | AstExpr::DistItem { syntax_id, .. } => *syntax_id,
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
    pub syntax_id: SyntaxId,
    pub expr: &'a AstExpr<'a>,
    pub weight: &'a AstExpr<'a>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct AstStructLiteralField<'a> {
    pub syntax_id: SyntaxId,
    pub name: SymbolId,
    pub value: &'a AstExpr<'a>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct AstEvent<'a> {
    pub syntax_id: SyntaxId,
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
    pub syntax_id: SyntaxId,
    pub msb: &'a AstExpr<'a>,
    pub lsb: &'a AstExpr<'a>,
    pub span: Span,
}
