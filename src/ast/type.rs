//! SystemVerilog 类型系统 AST
//!
//! 所有类型节点在 Arena 中分配，生命周期绑定到 'a

use crate::ast::expr::AstExpr;
use crate::base::{Span, SymbolId};

/// 类型节点（带生命周期，在 Arena 中分配）
#[derive(Debug, Clone)]
pub enum AstType<'a> {
    // ========================================================================
    // 二值类型 (2-state)
    // ========================================================================
    Bit {
        signed: bool,
        width: Option<&'a AstExpr<'a>>,
        span: Span,
    },
    Byte {
        signed: bool,
        span: Span,
    },
    ShortInt {
        signed: bool,
        span: Span,
    },
    Int {
        signed: bool,
        span: Span,
    },
    LongInt {
        signed: bool,
        span: Span,
    },

    // ========================================================================
    // 四值类型 (4-state)
    // ========================================================================
    Logic {
        signed: bool,
        width: Option<&'a AstExpr<'a>>,
        span: Span,
    },
    Reg {
        signed: bool,
        width: Option<&'a AstExpr<'a>>,
        span: Span,
    },
    Wire {
        signed: bool,
        width: Option<&'a AstExpr<'a>>,
        span: Span,
    },
    Integer {
        signed: bool,
        span: Span,
    },
    Time {
        span: Span,
    },

    // ========================================================================
    // 浮点类型
    // ========================================================================
    Real {
        span: Span,
    },
    ShortReal {
        span: Span,
    },

    // ========================================================================
    // 特殊类型
    // ========================================================================
    String {
        span: Span,
    },
    Void {
        span: Span,
    },
    Chandle {
        span: Span,
    },
    Event {
        span: Span,
    },
    Mailbox {
        span: Span,
    },
    Semaphore {
        span: Span,
    },
    Genvar {
        span: Span,
    },

    // ========================================================================
    // 数组类型
    // ========================================================================
    PackedArray {
        elem_ty: &'a AstType<'a>,
        msb: &'a AstExpr<'a>,
        lsb: &'a AstExpr<'a>,
        span: Span,
    },
    UnpackedArray {
        elem_ty: &'a AstType<'a>,
        ranges: &'a [AstArrayRange<'a>],
        span: Span,
    },
    DynamicArray {
        elem_ty: &'a AstType<'a>,
        span: Span,
    },
    AssociativeArray {
        elem_ty: &'a AstType<'a>,
        index_ty: Option<&'a AstType<'a>>,
        span: Span,
    },
    Queue {
        elem_ty: &'a AstType<'a>,
        span: Span,
    },

    // ========================================================================
    // 复合类型
    // ========================================================================
    Struct {
        fields: &'a [AstStructField<'a>],
        packed: bool,
        span: Span,
    },
    Union {
        fields: &'a [AstUnionField<'a>],
        packed: bool,
        tagged: bool,
        span: Span,
    },
    Enum {
        base_ty: Option<&'a AstType<'a>>,
        values: &'a [AstEnumValue<'a>],
        packed: bool,
        span: Span,
    },

    // ========================================================================
    // virtual interface 类型，如 virtual my_if
    // ========================================================================
    VirtualInterface {
        name: SymbolId,
        span: Span,
    },

    // ========================================================================
    // 用户自定义类型引用
    // ========================================================================
    Named {
        name: SymbolId,
        span: Span,
    },

    // ========================================================================
    // 类型参数（泛型）
    // ========================================================================
    TypeParam {
        name: SymbolId,
        default: Option<&'a AstType<'a>>,
        span: Span,
    },

    // ========================================================================
    // 占位符（用于解析阶段）
    // ========================================================================
    Placeholder {
        span: Span,
    },
}

impl<'a> AstType<'a> {
    pub fn span(&self) -> Span {
        match self {
            AstType::Bit { span, .. } => *span,
            AstType::Byte { span, .. } => *span,
            AstType::ShortInt { span, .. } => *span,
            AstType::Int { span, .. } => *span,
            AstType::LongInt { span, .. } => *span,
            AstType::Logic { span, .. } => *span,
            AstType::Reg { span, .. } => *span,
            AstType::Wire { span, .. } => *span,
            AstType::Integer { span, .. } => *span,
            AstType::Time { span, .. } => *span,
            AstType::Real { span, .. } => *span,
            AstType::ShortReal { span, .. } => *span,
            AstType::String { span, .. } => *span,
            AstType::Void { span, .. } => *span,
            AstType::Chandle { span, .. } => *span,
            AstType::Event { span, .. } => *span,
            AstType::Mailbox { span, .. } => *span,
            AstType::Semaphore { span, .. } => *span,
            AstType::Genvar { span, .. } => *span,
            AstType::PackedArray { span, .. } => *span,
            AstType::UnpackedArray { span, .. } => *span,
            AstType::DynamicArray { span, .. } => *span,
            AstType::AssociativeArray { span, .. } => *span,
            AstType::Queue { span, .. } => *span,
            AstType::Struct { span, .. } => *span,
            AstType::Union { span, .. } => *span,
            AstType::Enum { span, .. } => *span,
            AstType::VirtualInterface { span, .. } => *span,
            AstType::Named { span, .. } => *span,
            AstType::TypeParam { span, .. } => *span,
            AstType::Placeholder { span, .. } => *span,
        }
    }
}

// ============================================================================
// 辅助结构体（也带生命周期）
// ============================================================================

#[derive(Debug, Clone)]
pub struct AstArrayRange<'a> {
    pub msb: &'a AstExpr<'a>,
    pub lsb: &'a AstExpr<'a>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct AstStructField<'a> {
    pub name: SymbolId,
    pub ty: &'a AstType<'a>,
    pub default: Option<&'a AstExpr<'a>>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct AstUnionField<'a> {
    pub name: SymbolId,
    pub ty: &'a AstType<'a>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct AstEnumValue<'a> {
    pub name: SymbolId,
    pub value: Option<&'a AstExpr<'a>>,
    pub span: Span,
}
