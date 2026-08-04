//! SystemVerilog 类型系统 AST
//!
//! 所有类型节点在 Arena 中分配，生命周期绑定到 'a
//! Sema 阶段填充 type_id

use crate::ast::expr::AstExpr;
use crate::base::{Span, SymbolId, TypeId};

// ============================================================================
// AstType — 类型节点（带 type_id 槽位）
// ============================================================================

/// 类型节点（在 Arena 中分配）
#[derive(Debug, Clone)]
pub struct AstType<'a> {
    pub kind: AstTypeKind<'a>,
    pub span: Span,
    /// Sema 阶段填充：解析后的 TypeId
    pub type_id: Option<TypeId>,
}

impl<'a> AstType<'a> {
    pub fn new(kind: AstTypeKind<'a>, span: Span) -> Self {
        AstType { kind, span, type_id: None }
    }

    pub fn span(&self) -> Span {
        self.span
    }

    /// 获取 type_id，如果尚未解析则 panic
    pub fn type_id(&self) -> TypeId {
        self.type_id.expect("Type not resolved")
    }

    /// 设置 type_id（Sema 阶段使用）
    pub fn set_type_id(&mut self, id: TypeId) {
        self.type_id = Some(id);
    }
}

// ============================================================================
// AstTypeKind — 类型种类
// ============================================================================

#[derive(Debug, Clone)]
pub enum AstTypeKind<'a> {
    // ========================================================================
    // 二值类型 (2-state)
    // ========================================================================
    Bit {
        signed: bool,
        width: Option<&'a AstExpr<'a>>,
    },
    Byte {
        signed: bool,
    },
    ShortInt {
        signed: bool,
    },
    Int {
        signed: bool,
    },
    LongInt {
        signed: bool,
    },

    // ========================================================================
    // 四值类型 (4-state)
    // ========================================================================
    Logic {
        signed: bool,
        width: Option<&'a AstExpr<'a>>,
    },
    Reg {
        signed: bool,
        width: Option<&'a AstExpr<'a>>,
    },
    Wire {
        signed: bool,
        width: Option<&'a AstExpr<'a>>,
    },
    Integer {
        signed: bool,
    },
    Time,

    // ========================================================================
    // 浮点类型
    // ========================================================================
    Real,
    ShortReal,

    // ========================================================================
    // 特殊类型
    // ========================================================================
    String,
    Void,
    Chandle,
    Event,
    Mailbox,
    Semaphore,
    Genvar,

    // ========================================================================
    // 数组类型
    // ========================================================================
    PackedArray {
        elem_ty: &'a AstType<'a>,
        msb: &'a AstExpr<'a>,
        lsb: &'a AstExpr<'a>,
    },
    UnpackedArray {
        elem_ty: &'a AstType<'a>,
        ranges: &'a [AstArrayRange<'a>],
    },
    DynamicArray {
        elem_ty: &'a AstType<'a>,
    },
    AssociativeArray {
        elem_ty: &'a AstType<'a>,
        index_ty: Option<&'a AstType<'a>>,
    },
    Queue {
        elem_ty: &'a AstType<'a>,
    },

    // ========================================================================
    // 复合类型
    // ========================================================================
    Struct {
        fields: &'a [AstStructField<'a>],
        packed: bool,
    },
    Union {
        fields: &'a [AstUnionField<'a>],
        packed: bool,
        tagged: bool,
    },
    Enum {
        base_ty: Option<&'a AstType<'a>>,
        values: &'a [AstEnumValue<'a>],
        packed: bool,
    },

    // ========================================================================
    // virtual interface 类型
    // ========================================================================
    VirtualInterface {
        name: SymbolId,
    },

    // ========================================================================
    // 用户自定义类型引用
    // ========================================================================
    Named {
        name: SymbolId,
    },

    // ========================================================================
    // 类型参数（泛型）
    // ========================================================================
    TypeParam {
        name: SymbolId,
        default: Option<&'a AstType<'a>>,
    },

    // ========================================================================
    // 占位符（用于解析阶段）
    // ========================================================================
    Placeholder,
}

impl<'a> AstTypeKind<'a> {
    pub fn span(&self) -> Span {
        // 这个方法是辅助的，实际 span 在 AstType 中
        // 这里的实现仅供部分代码过渡使用
        unimplemented!("Use AstType::span() instead")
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
