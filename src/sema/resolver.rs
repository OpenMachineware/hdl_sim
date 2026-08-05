//! 类型解析器
//!
//! 将 AstType 解析为 TypePool 中的 TypeId

use crate::ast::{
    AstEnumValue, AstExpr, AstStructField, AstType, AstTypeKind, AstUnionField,
};
use crate::base::type_pool::{TypeId, TypePool, VectorSpec};
use crate::base::{Span, SymbolId};
use crate::sema::error::{SemaError, SemaErrorCollector, SemaErrorKind};

/// 类型解析器（纯函数式工具）
pub struct TypeResolver<'a> {
    type_pool: &'a mut TypePool<'a>,
    errors: &'a mut SemaErrorCollector,
}

impl<'a> TypeResolver<'a> {
    pub fn new(
        type_pool: &'a mut TypePool<'a>,
        errors: &'a mut SemaErrorCollector,
    ) -> Self {
        TypeResolver { type_pool, errors }
    }

    // ========================================================================
    // 公共接口
    // ========================================================================

    pub fn resolve_type(&mut self, ast_type: &AstType) -> TypeId {
        let span = ast_type.span;
        match &ast_type.kind {
            AstTypeKind::Bit { signed, width } => {
                self.resolve_bit(*signed, width.as_deref(), span)
            }
            AstTypeKind::Byte { signed } => self.resolve_byte(*signed, span),
            AstTypeKind::ShortInt { signed } => {
                self.resolve_shortint(*signed, span)
            }
            AstTypeKind::Int { signed } => self.resolve_int(*signed, span),
            AstTypeKind::LongInt { signed } => {
                self.resolve_longint(*signed, span)
            }
            AstTypeKind::Logic { signed, width } => {
                self.resolve_logic(*signed, width.as_deref(), span)
            }
            AstTypeKind::Reg { signed, width } => {
                self.resolve_reg(*signed, width.as_deref(), span)
            }
            AstTypeKind::Wire { signed, width } => {
                self.resolve_wire(*signed, width.as_deref(), span)
            }
            AstTypeKind::Integer { signed } => {
                self.resolve_integer(*signed, span)
            }
            AstTypeKind::Time => self.resolve_time(span),
            AstTypeKind::Real => self.resolve_real(span),
            AstTypeKind::ShortReal => self.resolve_shortreal(span),
            AstTypeKind::String => self.resolve_string(span),
            AstTypeKind::Void => self.resolve_void(span),
            AstTypeKind::Chandle => self.resolve_chandle(span),
            AstTypeKind::Event => self.resolve_event(span),
            AstTypeKind::Mailbox => self.resolve_mailbox(span),
            AstTypeKind::Semaphore => self.resolve_semaphore(span),
            AstTypeKind::Genvar => self.resolve_genvar(span),
            AstTypeKind::PackedArray { elem_ty, msb, lsb } => {
                self.resolve_packed_array(elem_ty, msb, lsb, span)
            }
            AstTypeKind::UnpackedArray { elem_ty, ranges } => {
                self.resolve_unpacked_array(elem_ty, ranges, span)
            }
            AstTypeKind::DynamicArray { elem_ty } => {
                self.resolve_dynamic_array(elem_ty, span)
            }
            AstTypeKind::AssociativeArray { elem_ty, index_ty } => self
                .resolve_associative_array(elem_ty, index_ty.as_deref(), span),
            AstTypeKind::Queue { elem_ty } => self.resolve_queue(elem_ty, span),
            AstTypeKind::Struct { fields, packed } => {
                self.resolve_struct(fields, *packed, span)
            }
            AstTypeKind::Union { fields, packed, tagged } => {
                self.resolve_union(fields, *packed, *tagged, span)
            }
            AstTypeKind::Enum { base_ty, values, packed } => {
                self.resolve_enum(base_ty.as_deref(), values, *packed, span)
            }
            AstTypeKind::VirtualInterface { name } => {
                self.resolve_virtual_interface(*name, span)
            }
            AstTypeKind::Named { name } => self.resolve_named(*name, span),
            AstTypeKind::TypeParam { name, default } => {
                self.resolve_type_param(*name, default.as_deref(), span)
            }
            AstTypeKind::Placeholder => self.resolve_placeholder(span),
        }
    }

    // ========================================================================
    // 具体类型解析
    // ========================================================================

    fn resolve_bit(
        &mut self,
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

    fn resolve_byte(&mut self, signed: bool, _span: Span) -> TypeId {
        let spec = VectorSpec::new(signed, 8);
        self.type_pool.intern_type(crate::base::type_pool::SvType::Byte(spec))
    }

    fn resolve_shortint(&mut self, signed: bool, _span: Span) -> TypeId {
        let spec = VectorSpec::new(signed, 16);
        self.type_pool
            .intern_type(crate::base::type_pool::SvType::ShortInt(spec))
    }

    fn resolve_int(&mut self, signed: bool, _span: Span) -> TypeId {
        let spec = VectorSpec::new(signed, 32);
        self.type_pool.intern_type(crate::base::type_pool::SvType::Int(spec))
    }

    fn resolve_longint(&mut self, signed: bool, _span: Span) -> TypeId {
        let spec = VectorSpec::new(signed, 64);
        self.type_pool
            .intern_type(crate::base::type_pool::SvType::LongInt(spec))
    }

    fn resolve_logic(
        &mut self,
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

    fn resolve_integer(&mut self, signed: bool, _span: Span) -> TypeId {
        let spec = VectorSpec::new(signed, 32);
        self.type_pool
            .intern_type(crate::base::type_pool::SvType::Integer(spec))
    }

    fn resolve_time(&mut self, _span: Span) -> TypeId {
        self.type_pool.time()
    }

    fn resolve_real(&mut self, _span: Span) -> TypeId {
        self.type_pool.real()
    }

    fn resolve_shortreal(&mut self, _span: Span) -> TypeId {
        self.type_pool.shortreal()
    }

    fn resolve_string(&mut self, _span: Span) -> TypeId {
        self.type_pool.string()
    }

    fn resolve_void(&mut self, _span: Span) -> TypeId {
        self.type_pool.void()
    }

    fn resolve_chandle(&mut self, _span: Span) -> TypeId {
        self.type_pool.chandle()
    }

    fn resolve_event(&mut self, _span: Span) -> TypeId {
        self.type_pool.event()
    }

    fn resolve_mailbox(&mut self, _span: Span) -> TypeId {
        self.type_pool.mailbox()
    }

    fn resolve_semaphore(&mut self, _span: Span) -> TypeId {
        self.type_pool.semaphore()
    }

    fn resolve_genvar(&mut self, _span: Span) -> TypeId {
        self.type_pool.int()
    }

    fn resolve_packed_array(
        &mut self,
        elem_ty: &AstType,
        msb: &AstExpr,
        lsb: &AstExpr,
        span: Span,
    ) -> TypeId {
        let elem_type_id = self.resolve_type(elem_ty);
        let msb_val = self.eval_width_expression(msb);
        let lsb_val = self.eval_width_expression(lsb);

        if let (Some(m), Some(l)) = (msb_val, lsb_val) {
            self.type_pool.create_packed_array(elem_type_id, m as i64, l as i64)
        } else {
            let err = SemaError::new(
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
        elem_ty: &AstType,
        ranges: &[crate::ast::r#type::AstArrayRange],
        _span: Span,
    ) -> TypeId {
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
        self.type_pool.create_unpacked_array(elem_type_id, ranges_vec)
    }

    fn resolve_dynamic_array(
        &mut self,
        elem_ty: &AstType,
        _span: Span,
    ) -> TypeId {
        let elem_type_id = self.resolve_type(elem_ty);
        self.type_pool.create_dynamic_array(elem_type_id)
    }

    fn resolve_associative_array(
        &mut self,
        elem_ty: &AstType,
        index_ty: Option<&AstType>,
        _span: Span,
    ) -> TypeId {
        let elem_type_id = self.resolve_type(elem_ty);
        let index_type_id = index_ty.map(|ty| self.resolve_type(ty));
        self.type_pool.create_associative_array(elem_type_id, index_type_id)
    }

    fn resolve_queue(&mut self, elem_ty: &AstType, _span: Span) -> TypeId {
        let elem_type_id = self.resolve_type(elem_ty);
        self.type_pool.create_queue(elem_type_id)
    }

    fn resolve_struct(
        &mut self,
        fields: &[AstStructField],
        packed: bool,
        _span: Span,
    ) -> TypeId {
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
        fields: &[AstUnionField],
        packed: bool,
        _tagged: bool,
        _span: Span,
    ) -> TypeId {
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
        base_ty: Option<&AstType>,
        values: &[AstEnumValue],
        packed: bool,
        _span: Span,
    ) -> TypeId {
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
        _name: SymbolId,
        span: Span,
    ) -> TypeId {
        let err = SemaError::new(
            SemaErrorKind::NotImplemented {
                feature: "Virtual interface resolution".to_string(),
            },
            span,
        );
        self.errors.push(err);
        self.type_pool.int()
    }

    fn resolve_named(&mut self, _name: SymbolId, span: Span) -> TypeId {
        let err = SemaError::new(
            SemaErrorKind::NotImplemented {
                feature: "Named type resolution".to_string(),
            },
            span,
        );
        self.errors.push(err);
        self.type_pool.int()
    }

    fn resolve_type_param(
        &mut self,
        _name: SymbolId,
        default: Option<&AstType>,
        _span: Span,
    ) -> TypeId {
        if let Some(ty) = default {
            self.resolve_type(ty)
        } else {
            self.type_pool.int()
        }
    }

    fn resolve_placeholder(&mut self, _span: Span) -> TypeId {
        self.type_pool.int()
    }

    // ========================================================================
    // 辅助方法
    // ========================================================================

    fn eval_width_expression(&self, expr: &AstExpr) -> Option<u64> {
        self.eval_constant_expression(expr)
    }

    fn eval_constant_expression(&self, expr: &AstExpr) -> Option<u64> {
        match expr {
            AstExpr::LiteralInt { value, .. } => value.parse::<u64>().ok(),
            AstExpr::BinaryOp { op, left, right, .. } => {
                let l = self.eval_constant_expression(left)?;
                let r = self.eval_constant_expression(right)?;
                match op {
                    crate::ast::expr::BinaryOp::Add => Some(l + r),
                    crate::ast::expr::BinaryOp::Sub => Some(l - r),
                    crate::ast::expr::BinaryOp::Mul => Some(l * r),
                    crate::ast::expr::BinaryOp::Div => Some(l / r),
                    crate::ast::expr::BinaryOp::Mod => Some(l % r),
                    _ => None,
                }
            }
            _ => None,
        }
    }
}
