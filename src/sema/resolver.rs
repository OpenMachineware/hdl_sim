// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu & HDLSim Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later
//
// This file is part of hdl_sim.
//
// hdl_sim is free software: you can redistribute it and/or modify
// it under the terms of the GNU Affero General Public License as
// published by the Free Software Foundation, either version 3 of
// the License, or (at your option) any later version.
//
// hdl_sim is also available under a commercial license.
// See COMMERCIAL-LICENSE.md for details.
// For commercial licensing inquiries, please contact the author.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
// GNU Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! Type resolver.
//!
//! Resolves an AstType into a TypeId in the TypePool.

use crate::ast::{
    AstEnumValue, AstExpr, AstStructField, AstType, AstTypeKind, AstUnionField,
};
use crate::base::type_pool::{TypeId, TypePool, VectorSpec};
use crate::base::{Span, SymbolId, SyntaxId};
use crate::sema::error::{SemaError, SemaErrorCollector, SemaErrorKind};
use rustc_hash::FxHashMap;

/// Type resolver (a pure, functional utility).
///
/// Reads syntax_id from AstType for error reporting; maintains no state, so
/// it can be safely reused.
///
/// Lifetime:
/// - `'b`: the lifetime of the type_pool / errors / typedefs / const_values
///   tables borrowed by the caller.
///   typedefs: typedef/struct/enum/union name → TypeId, used by resolve_named.
///   const_values: localparam/parameter name → u64; eval_constant_expression
///     looks up the table in the Identifier branch to perform constant folding.
pub struct TypeResolver<'b> {
    type_pool: &'b mut TypePool,
    errors: &'b mut SemaErrorCollector,
    typedefs: &'b FxHashMap<SymbolId, TypeId>,
    const_values: &'b FxHashMap<SymbolId, u64>,
}

impl<'b> TypeResolver<'b> {
    pub fn new(
        type_pool: &'b mut TypePool,
        errors: &'b mut SemaErrorCollector,
        typedefs: &'b FxHashMap<SymbolId, TypeId>,
        const_values: &'b FxHashMap<SymbolId, u64>,
    ) -> Self {
        TypeResolver { type_pool, errors, typedefs, const_values }
    }

    // ========================================================================
    // Public interface
    // ========================================================================

    pub fn resolve_type(&mut self, ast_type: &AstType) -> TypeId {
        let span = ast_type.span;
        let syntax_id = ast_type.syntax_id;
        match &ast_type.kind {
            AstTypeKind::Bit { signed, width } => {
                self.resolve_bit(syntax_id, *signed, width.as_deref(), span)
            }
            AstTypeKind::Byte { signed } => {
                self.resolve_byte(syntax_id, *signed, span)
            }
            AstTypeKind::ShortInt { signed } => {
                self.resolve_shortint(syntax_id, *signed, span)
            }
            AstTypeKind::Int { signed } => {
                self.resolve_int(syntax_id, *signed, span)
            }
            AstTypeKind::LongInt { signed } => {
                self.resolve_longint(syntax_id, *signed, span)
            }
            AstTypeKind::Logic { signed, width } => {
                self.resolve_logic(syntax_id, *signed, width.as_deref(), span)
            }
            AstTypeKind::Reg { signed, width } => {
                self.resolve_reg(syntax_id, *signed, width.as_deref(), span)
            }
            AstTypeKind::Wire { signed, width } => {
                self.resolve_wire(syntax_id, *signed, width.as_deref(), span)
            }
            AstTypeKind::Integer { signed } => {
                self.resolve_integer(syntax_id, *signed, span)
            }
            AstTypeKind::Time => self.resolve_time(syntax_id, span),
            AstTypeKind::Real => self.resolve_real(syntax_id, span),
            AstTypeKind::ShortReal => self.resolve_shortreal(syntax_id, span),
            AstTypeKind::String => self.resolve_string(syntax_id, span),
            AstTypeKind::Void => self.resolve_void(syntax_id, span),
            AstTypeKind::Chandle => self.resolve_chandle(syntax_id, span),
            AstTypeKind::Event => self.resolve_event(syntax_id, span),
            AstTypeKind::Mailbox => self.resolve_mailbox(syntax_id, span),
            AstTypeKind::Semaphore => self.resolve_semaphore(syntax_id, span),
            AstTypeKind::Genvar => self.resolve_genvar(syntax_id, span),
            AstTypeKind::PackedArray { elem_ty, msb, lsb } => {
                self.resolve_packed_array(syntax_id, elem_ty, msb, lsb, span)
            }
            AstTypeKind::UnpackedArray { elem_ty, ranges } => {
                self.resolve_unpacked_array(syntax_id, elem_ty, ranges, span)
            }
            AstTypeKind::DynamicArray { elem_ty } => {
                self.resolve_dynamic_array(syntax_id, elem_ty, span)
            }
            AstTypeKind::AssociativeArray { elem_ty, index_ty } => self
                .resolve_associative_array(
                    syntax_id,
                    elem_ty,
                    index_ty.as_deref(),
                    span,
                ),
            AstTypeKind::Queue { elem_ty } => {
                self.resolve_queue(syntax_id, elem_ty, span)
            }
            AstTypeKind::Struct { fields, packed } => {
                self.resolve_struct(syntax_id, fields, *packed, span)
            }
            AstTypeKind::Union { fields, packed, tagged } => {
                self.resolve_union(syntax_id, fields, *packed, *tagged, span)
            }
            AstTypeKind::Enum { base_ty, values, packed } => self.resolve_enum(
                syntax_id,
                base_ty.as_deref(),
                values,
                *packed,
                span,
            ),
            AstTypeKind::VirtualInterface { name } => {
                self.resolve_virtual_interface(syntax_id, *name, span)
            }
            AstTypeKind::Named { name } => {
                self.resolve_named(syntax_id, *name, span)
            }
            AstTypeKind::TypeParam { name, default } => self
                .resolve_type_param(syntax_id, *name, default.as_deref(), span),
            AstTypeKind::Placeholder => {
                self.resolve_placeholder(syntax_id, span)
            }
        }
    }

    // ========================================================================
    // Concrete type resolution
    // ========================================================================

    fn resolve_bit(
        &mut self,
        syntax_id: SyntaxId,
        signed: bool,
        width: Option<&AstExpr>,
        span: Span,
    ) -> TypeId {
        if let Some(w) = width {
            if let Some(width_val) = self.eval_width_expression(w) {
                let spec = VectorSpec::new(signed, width_val);
                self.type_pool
                    .intern_type(crate::base::type_pool::SvType::Bit(spec))
            } else {
                let err = SemaError::new(
                    syntax_id,
                    SemaErrorKind::ConstEvalError {
                        message: "Bit width must be a compile-time constant"
                            .to_string(),
                    },
                    span,
                );
                self.errors.push(err);
                self.type_pool.bit()
            }
        } else {
            self.type_pool.bit()
        }
    }

    fn resolve_byte(
        &mut self,
        syntax_id: SyntaxId,
        signed: bool,
        _span: Span,
    ) -> TypeId {
        let _ = syntax_id;
        let spec = VectorSpec::new(signed, 8);
        self.type_pool.intern_type(crate::base::type_pool::SvType::Byte(spec))
    }

    fn resolve_shortint(
        &mut self,
        syntax_id: SyntaxId,
        signed: bool,
        _span: Span,
    ) -> TypeId {
        let _ = syntax_id;
        let spec = VectorSpec::new(signed, 16);
        self.type_pool
            .intern_type(crate::base::type_pool::SvType::ShortInt(spec))
    }

    fn resolve_int(
        &mut self,
        syntax_id: SyntaxId,
        signed: bool,
        _span: Span,
    ) -> TypeId {
        let _ = syntax_id;
        let spec = VectorSpec::new(signed, 32);
        self.type_pool.intern_type(crate::base::type_pool::SvType::Int(spec))
    }

    fn resolve_longint(
        &mut self,
        syntax_id: SyntaxId,
        signed: bool,
        _span: Span,
    ) -> TypeId {
        let _ = syntax_id;
        let spec = VectorSpec::new(signed, 64);
        self.type_pool
            .intern_type(crate::base::type_pool::SvType::LongInt(spec))
    }

    fn resolve_logic(
        &mut self,
        syntax_id: SyntaxId,
        signed: bool,
        width: Option<&AstExpr>,
        span: Span,
    ) -> TypeId {
        if let Some(w) = width {
            if let Some(width_val) = self.eval_width_expression(w) {
                let spec = VectorSpec::new(signed, width_val);
                self.type_pool
                    .intern_type(crate::base::type_pool::SvType::Logic(spec))
            } else {
                let err = SemaError::new(
                    syntax_id,
                    SemaErrorKind::ConstEvalError {
                        message: "Logic width must be a compile-time constant"
                            .to_string(),
                    },
                    span,
                );
                self.errors.push(err);
                self.type_pool.logic()
            }
        } else {
            self.type_pool.logic()
        }
    }

    fn resolve_reg(
        &mut self,
        syntax_id: SyntaxId,
        signed: bool,
        width: Option<&AstExpr>,
        span: Span,
    ) -> TypeId {
        if let Some(w) = width {
            if let Some(width_val) = self.eval_width_expression(w) {
                let spec = VectorSpec::new(signed, width_val);
                self.type_pool
                    .intern_type(crate::base::type_pool::SvType::Reg(spec))
            } else {
                let err = SemaError::new(
                    syntax_id,
                    SemaErrorKind::ConstEvalError {
                        message: "Reg width must be a compile-time constant"
                            .to_string(),
                    },
                    span,
                );
                self.errors.push(err);
                self.type_pool.reg()
            }
        } else {
            self.type_pool.reg()
        }
    }

    fn resolve_wire(
        &mut self,
        syntax_id: SyntaxId,
        signed: bool,
        width: Option<&AstExpr>,
        span: Span,
    ) -> TypeId {
        if let Some(w) = width {
            if let Some(width_val) = self.eval_width_expression(w) {
                let spec = VectorSpec::new(signed, width_val);
                self.type_pool
                    .intern_type(crate::base::type_pool::SvType::Wire(spec))
            } else {
                let err = SemaError::new(
                    syntax_id,
                    SemaErrorKind::ConstEvalError {
                        message: "Wire width must be a compile-time constant"
                            .to_string(),
                    },
                    span,
                );
                self.errors.push(err);
                self.type_pool.wire()
            }
        } else {
            self.type_pool.wire()
        }
    }

    fn resolve_integer(
        &mut self,
        syntax_id: SyntaxId,
        signed: bool,
        _span: Span,
    ) -> TypeId {
        let _ = syntax_id;
        let spec = VectorSpec::new(signed, 32);
        self.type_pool
            .intern_type(crate::base::type_pool::SvType::Integer(spec))
    }

    fn resolve_time(&mut self, syntax_id: SyntaxId, _span: Span) -> TypeId {
        let _ = syntax_id;
        self.type_pool.time()
    }

    fn resolve_real(&mut self, syntax_id: SyntaxId, _span: Span) -> TypeId {
        let _ = syntax_id;
        self.type_pool.real()
    }

    fn resolve_shortreal(
        &mut self,
        syntax_id: SyntaxId,
        _span: Span,
    ) -> TypeId {
        let _ = syntax_id;
        self.type_pool.shortreal()
    }

    fn resolve_string(&mut self, syntax_id: SyntaxId, _span: Span) -> TypeId {
        let _ = syntax_id;
        self.type_pool.string()
    }

    fn resolve_void(&mut self, syntax_id: SyntaxId, _span: Span) -> TypeId {
        let _ = syntax_id;
        self.type_pool.void()
    }

    fn resolve_chandle(&mut self, syntax_id: SyntaxId, _span: Span) -> TypeId {
        let _ = syntax_id;
        self.type_pool.chandle()
    }

    fn resolve_event(&mut self, syntax_id: SyntaxId, _span: Span) -> TypeId {
        let _ = syntax_id;
        self.type_pool.event()
    }

    fn resolve_mailbox(&mut self, syntax_id: SyntaxId, _span: Span) -> TypeId {
        let _ = syntax_id;
        self.type_pool.mailbox()
    }

    fn resolve_semaphore(
        &mut self,
        syntax_id: SyntaxId,
        _span: Span,
    ) -> TypeId {
        let _ = syntax_id;
        self.type_pool.semaphore()
    }

    fn resolve_genvar(&mut self, syntax_id: SyntaxId, _span: Span) -> TypeId {
        let _ = syntax_id;
        self.type_pool.int()
    }

    fn resolve_packed_array(
        &mut self,
        syntax_id: SyntaxId,
        elem_ty: &AstType,
        msb: &AstExpr,
        lsb: &AstExpr,
        span: Span,
    ) -> TypeId {
        let _ = syntax_id;
        let elem_type_id = self.resolve_type(elem_ty);
        let msb_val = self.eval_width_expression(msb);
        let lsb_val = self.eval_width_expression(lsb);

        if let (Some(m), Some(l)) = (msb_val, lsb_val) {
            self.type_pool.create_packed_array(elem_type_id, m as i64, l as i64)
        } else {
            let err = SemaError::new(
                syntax_id,
                SemaErrorKind::ConstEvalError {
                    message: "Array bounds must be compile-time constants"
                        .to_string(),
                },
                span,
            );
            self.errors.push(err);
            elem_type_id
        }
    }

    fn resolve_unpacked_array(
        &mut self,
        syntax_id: SyntaxId,
        elem_ty: &AstType,
        ranges: &[crate::ast::r#type::AstArrayRange],
        span: Span,
    ) -> TypeId {
        let _ = syntax_id;
        let elem_type_id = self.resolve_type(elem_ty);
        let mut ranges_vec = Vec::new();
        for r in ranges {
            if let (Some(msb), Some(lsb)) = (
                self.eval_width_expression(&r.msb),
                self.eval_width_expression(&r.lsb),
            ) {
                ranges_vec.push(crate::base::type_pool::ArrayRange {
                    msb: msb as i64,
                    lsb: lsb as i64,
                });
            }
        }
        // If ranges is empty but there is a syntax_id, still record the error
        if ranges_vec.is_empty() && !ranges.is_empty() {
            let err = SemaError::new(
                syntax_id,
                SemaErrorKind::ConstEvalError {
                    message: "Array bounds must be compile-time constants"
                        .to_string(),
                },
                span,
            );
            self.errors.push(err);
        }
        self.type_pool.create_unpacked_array(elem_type_id, ranges_vec)
    }

    fn resolve_dynamic_array(
        &mut self,
        syntax_id: SyntaxId,
        elem_ty: &AstType,
        _span: Span,
    ) -> TypeId {
        let _ = syntax_id;
        let elem_type_id = self.resolve_type(elem_ty);
        self.type_pool.create_dynamic_array(elem_type_id)
    }

    fn resolve_associative_array(
        &mut self,
        syntax_id: SyntaxId,
        elem_ty: &AstType,
        index_ty: Option<&AstType>,
        _span: Span,
    ) -> TypeId {
        let _ = syntax_id;
        let elem_type_id = self.resolve_type(elem_ty);
        let index_type_id = index_ty.map(|ty| self.resolve_type(ty));
        self.type_pool.create_associative_array(elem_type_id, index_type_id)
    }

    fn resolve_queue(
        &mut self,
        syntax_id: SyntaxId,
        elem_ty: &AstType,
        _span: Span,
    ) -> TypeId {
        let _ = syntax_id;
        let elem_type_id = self.resolve_type(elem_ty);
        self.type_pool.create_queue(elem_type_id)
    }

    fn resolve_struct(
        &mut self,
        syntax_id: SyntaxId,
        fields: &[AstStructField],
        packed: bool,
        _span: Span,
    ) -> TypeId {
        let _ = syntax_id;
        let mut resolved_fields = Vec::new();
        for f in fields {
            let ty = self.resolve_type(f.ty);
            resolved_fields
                .push(crate::base::type_pool::StructField { name: f.name, ty });
        }
        self.type_pool.create_struct(resolved_fields, packed)
    }

    fn resolve_union(
        &mut self,
        syntax_id: SyntaxId,
        fields: &[AstUnionField],
        packed: bool,
        #[allow(unused_variables)] tagged: bool,
        _span: Span,
    ) -> TypeId {
        let _ = syntax_id;
        let mut resolved_fields = Vec::new();
        for f in fields {
            let ty = self.resolve_type(f.ty);
            resolved_fields
                .push(crate::base::type_pool::StructField { name: f.name, ty });
        }
        self.type_pool.create_union(resolved_fields, packed)
    }

    fn resolve_enum(
        &mut self,
        syntax_id: SyntaxId,
        base_ty: Option<&AstType>,
        values: &[AstEnumValue],
        packed: bool,
        _span: Span,
    ) -> TypeId {
        let _ = syntax_id;
        let base_type_id = if let Some(ty) = base_ty {
            self.resolve_type(ty)
        } else {
            self.type_pool.int()
        };
        let mut resolved_values = Vec::new();
        for v in values {
            let value = if let Some(expr) = &v.value {
                self.eval_constant_expression(expr).map(|v| v as i64)
            } else {
                None
            };
            resolved_values.push(crate::base::type_pool::EnumValue {
                name: v.name,
                value,
            });
        }
        self.type_pool.create_enum(base_type_id, resolved_values, packed)
    }

    fn resolve_virtual_interface(
        &mut self,
        syntax_id: SyntaxId,
        _name: SymbolId,
        span: Span,
    ) -> TypeId {
        let err = SemaError::new(
            syntax_id,
            SemaErrorKind::NotImplemented {
                feature: "Virtual interface resolution".to_string(),
            },
            span,
        );
        self.errors.push(err);
        self.type_pool.int()
    }

    fn resolve_named(
        &mut self,
        syntax_id: SyntaxId,
        name: SymbolId,
        span: Span,
    ) -> TypeId {
        if let Some(ty) = self.typedefs.get(&name).copied() {
            return ty;
        }
        // Undefined named type — report an error and fall back to logic(32)
        // so parsing can continue
        let err = SemaError::new(
            syntax_id,
            SemaErrorKind::UndeclaredIdent { name },
            span,
        );
        self.errors.push(err);
        self.type_pool.logic()
    }

    fn resolve_type_param(
        &mut self,
        syntax_id: SyntaxId,
        _name: SymbolId,
        default: Option<&AstType>,
        _span: Span,
    ) -> TypeId {
        let _ = syntax_id;
        if let Some(ty) = default {
            self.resolve_type(ty)
        } else {
            self.type_pool.int()
        }
    }

    fn resolve_placeholder(
        &mut self,
        syntax_id: SyntaxId,
        _span: Span,
    ) -> TypeId {
        let _ = syntax_id;
        self.type_pool.int()
    }

    // ========================================================================
    // Helper methods
    // ========================================================================

    fn eval_width_expression(&self, expr: &AstExpr) -> Option<u64> {
        self.eval_constant_expression(expr)
    }

    fn eval_constant_expression(&self, expr: &AstExpr) -> Option<u64> {
        match expr {
            AstExpr::LiteralInt { value, .. } => value.parse::<u64>().ok(),
            AstExpr::Identifier { name, .. } => {
                // Constant folding: look up Identifier in const_values
                // (localparam/parameter)
                self.const_values.get(name).copied()
            }
            AstExpr::UnaryOp { op, operand, .. } => {
                let v = self.eval_constant_expression(operand)?;
                match op {
                    crate::ast::expr::UnaryOp::Plus => Some(v),
                    crate::ast::expr::UnaryOp::Minus => Some(v.wrapping_neg()),
                    crate::ast::expr::UnaryOp::LogicalNot => {
                        Some(if v == 0 { 1 } else { 0 })
                    }
                    crate::ast::expr::UnaryOp::BitNot => Some(!v),
                    crate::ast::expr::UnaryOp::ReductionAnd
                    | crate::ast::expr::UnaryOp::BitAnd => {
                        if v == u64::MAX {
                            Some(1)
                        } else {
                            Some(0)
                        }
                    }
                    crate::ast::expr::UnaryOp::ReductionOr
                    | crate::ast::expr::UnaryOp::BitOr => {
                        if v == 0 {
                            Some(0)
                        } else {
                            Some(1)
                        }
                    }
                    crate::ast::expr::UnaryOp::ReductionXor
                    | crate::ast::expr::UnaryOp::BitXor => {
                        Some(v.count_ones() as u64 & 1)
                    }
                    crate::ast::expr::UnaryOp::BitNand => {
                        if v == u64::MAX {
                            Some(0)
                        } else {
                            Some(1)
                        }
                    }
                    crate::ast::expr::UnaryOp::BitNor => {
                        if v == 0 {
                            Some(1)
                        } else {
                            Some(0)
                        }
                    }
                    crate::ast::expr::UnaryOp::BitXnor => {
                        Some(if (v.count_ones() & 1) == 0 { 1 } else { 0 })
                    }
                }
            }
            AstExpr::BinaryOp { op, left, right, .. } => {
                let l = self.eval_constant_expression(left)?;
                let r = self.eval_constant_expression(right)?;
                match op {
                    crate::ast::expr::BinaryOp::Add => Some(l.wrapping_add(r)),
                    crate::ast::expr::BinaryOp::Sub => Some(l.wrapping_sub(r)),
                    crate::ast::expr::BinaryOp::Mul => Some(l.wrapping_mul(r)),
                    crate::ast::expr::BinaryOp::Div => {
                        if r == 0 {
                            None
                        } else {
                            Some(l / r)
                        }
                    }
                    crate::ast::expr::BinaryOp::Mod => {
                        if r == 0 {
                            None
                        } else {
                            Some(l % r)
                        }
                    }
                    crate::ast::expr::BinaryOp::BitAnd => Some(l & r),
                    crate::ast::expr::BinaryOp::BitOr => Some(l | r),
                    crate::ast::expr::BinaryOp::BitXor => Some(l ^ r),
                    crate::ast::expr::BinaryOp::LShift => {
                        if r >= 64 {
                            Some(0)
                        } else {
                            Some(l << r)
                        }
                    }
                    crate::ast::expr::BinaryOp::RShift => {
                        if r >= 64 {
                            Some(0)
                        } else {
                            Some(l >> r)
                        }
                    }
                    crate::ast::expr::BinaryOp::Lt => {
                        Some(if l < r { 1 } else { 0 })
                    }
                    crate::ast::expr::BinaryOp::Le => {
                        Some(if l <= r { 1 } else { 0 })
                    }
                    crate::ast::expr::BinaryOp::Gt => {
                        Some(if l > r { 1 } else { 0 })
                    }
                    crate::ast::expr::BinaryOp::Ge => {
                        Some(if l >= r { 1 } else { 0 })
                    }
                    crate::ast::expr::BinaryOp::Eq => {
                        Some(if l == r { 1 } else { 0 })
                    }
                    crate::ast::expr::BinaryOp::Neq => {
                        Some(if l != r { 1 } else { 0 })
                    }
                    crate::ast::expr::BinaryOp::LogicalAnd => {
                        Some(if l != 0 && r != 0 { 1 } else { 0 })
                    }
                    crate::ast::expr::BinaryOp::LogicalOr => {
                        Some(if l != 0 || r != 0 { 1 } else { 0 })
                    }
                    _ => None,
                }
            }
            AstExpr::Conditional { cond, then_expr, else_expr, .. } => {
                let c = self.eval_constant_expression(cond)?;
                if c != 0 {
                    self.eval_constant_expression(then_expr)
                } else {
                    self.eval_constant_expression(else_expr)
                }
            }
            _ => None,
        }
    }
}
