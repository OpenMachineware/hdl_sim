// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! SystemVerilog type system AST
//!
//! All type nodes are allocated in the Arena, with a lifetime bound to 'a

use crate::ast::expr::AstExpr;
use crate::base::{Span, SymbolId, SyntaxId};

// ============================================================================
// AstType — the type node (with a type_id slot)
// ============================================================================

/// Type node (allocated in the Arena)
#[derive(Debug, Clone)]
pub struct AstType<'a> {
    /// Unique global node ID, assigned by the Parser when creating the node;
    /// never modified.
    pub syntax_id: SyntaxId,
    pub kind: AstTypeKind<'a>,
    pub span: Span,
}

impl<'a> AstType<'a> {
    /// The NodeId must be assigned by the Parser when creating an AST node;
    /// the AST itself does not generate IDs.
    pub fn new(syntax_id: SyntaxId, kind: AstTypeKind<'a>, span: Span) -> Self {
        AstType { syntax_id, kind, span }
    }

    pub fn span(&self) -> Span {
        self.span
    }
}

// ============================================================================
// AstTypeKind — type kinds
// ============================================================================

#[derive(Debug, Clone)]
pub enum AstTypeKind<'a> {
    // ========================================================================
    // Two-state types (2-state)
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
    // Four-state types (4-state)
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
    // Floating-point types
    // ========================================================================
    Real,
    ShortReal,

    // ========================================================================
    // Special types
    // ========================================================================
    String,
    Void,
    Chandle,
    Event,
    Mailbox,
    Semaphore,
    Genvar,

    // ========================================================================
    // Array types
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
    // Composite types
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
    // virtual interface type
    // ========================================================================
    VirtualInterface {
        name: SymbolId,
    },

    // ========================================================================
    // User-defined type references
    // ========================================================================
    Named {
        name: SymbolId,
    },

    // ========================================================================
    // Type parameters (generics)
    // ========================================================================
    TypeParam {
        name: SymbolId,
        default: Option<&'a AstType<'a>>,
    },

    // ========================================================================
    // Placeholder (for the parse stage)
    // ========================================================================
    Placeholder,
}

impl<'a> AstTypeKind<'a> {
    pub fn span(&self) -> Span {
        // This method is a helper; the actual span lives in AstType.
        // The implementation here is only for transitional use by some code.
        unimplemented!("Use AstType::span() instead")
    }
}

// ============================================================================
// Helper structures (also with a lifetime)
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
