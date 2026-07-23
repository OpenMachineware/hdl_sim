//! SystemVerilog 声明 AST

use crate::ast::expr::AstExpr;
use crate::ast::stmt::{AstGenCaseItem, AstStmt};
use crate::ast::r#type::{
    AstEnumValue, AstStructField, AstType, AstUnionField,
};
use crate::base::{Span, SymbolId};

/// 声明节点（带生命周期，在 Arena 中分配）
#[derive(Debug, Clone)]
pub enum AstDecl<'a> {
    // ========================================================================
    // 设计单元
    // ========================================================================
    Module {
        name: SymbolId,
        ports: &'a [AstPort<'a>],
        items: &'a [AstModuleItem<'a>],
        span: Span,
    },
    Interface {
        name: SymbolId,
        ports: &'a [AstPort<'a>],
        items: &'a [AstModuleItem<'a>],
        span: Span,
    },
    Program {
        name: SymbolId,
        ports: &'a [AstPort<'a>],
        items: &'a [AstModuleItem<'a>],
        span: Span,
    },
    Package {
        name: SymbolId,
        items: &'a [AstPackageItem<'a>],
        span: Span,
    },
    Primitive {
        name: SymbolId,
        ports: &'a [AstPort<'a>],
        table: &'a [AstPrimitiveEntry<'a>],
        span: Span,
    },
    Config {
        name: SymbolId,
        span: Span,
    },

    // ========================================================================
    // 类
    // ========================================================================
    Class {
        name: SymbolId,
        extends: Option<SymbolId>,
        implements: &'a [SymbolId],
        params: &'a [AstParam<'a>],
        items: &'a [AstClassItem<'a>],
        span: Span,
    },

    // ========================================================================
    // 函数 / 任务
    // ========================================================================
    Function {
        name: SymbolId,
        return_ty: &'a AstType<'a>,
        params: &'a [AstParam<'a>],
        stmts: &'a [AstStmt<'a>],
        automatic: bool,
        span: Span,
    },
    Task {
        name: SymbolId,
        params: &'a [AstParam<'a>],
        stmts: &'a [AstStmt<'a>],
        automatic: bool,
        span: Span,
    },

    // ========================================================================
    // 数据类型定义
    // ========================================================================
    Typedef {
        name: SymbolId,
        ty: &'a AstType<'a>,
        span: Span,
    },
    StructDef {
        name: SymbolId,
        fields: &'a [AstStructField<'a>],
        packed: bool,
        span: Span,
    },
    UnionDef {
        name: SymbolId,
        fields: &'a [AstUnionField<'a>],
        packed: bool,
        tagged: bool,
        span: Span,
    },
    EnumDef {
        name: SymbolId,
        base_ty: Option<&'a AstType<'a>>,
        values: &'a [AstEnumValue<'a>],
        packed: bool,
        span: Span,
    },

    // ========================================================================
    // 变量 / 端口 / 参数
    // ========================================================================
    Var {
        name: SymbolId,
        ty: &'a AstType<'a>,
        init: Option<&'a AstExpr<'a>>,
        span: Span,
    },
    Port {
        name: SymbolId,
        direction: PortDirection,
        ty: &'a AstType<'a>,
        span: Span,
    },
    Param {
        name: SymbolId,
        ty: Option<&'a AstType<'a>>,
        default: Option<&'a AstExpr<'a>>,
        span: Span,
    },
    LocalParam {
        name: SymbolId,
        ty: Option<&'a AstType<'a>>,
        value: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // 断言
    // ========================================================================
    Assert {
        expr: &'a AstExpr<'a>,
        label: Option<SymbolId>,
        span: Span,
    },
    Assume {
        expr: &'a AstExpr<'a>,
        label: Option<SymbolId>,
        span: Span,
    },
    Cover {
        expr: &'a AstExpr<'a>,
        label: Option<SymbolId>,
        span: Span,
    },
    Restrict {
        expr: &'a AstExpr<'a>,
        label: Option<SymbolId>,
        span: Span,
    },

    // ========================================================================
    // 覆盖率
    // ========================================================================
    Covergroup {
        name: SymbolId,
        items: &'a [AstCoverItem<'a>],
        span: Span,
    },

    // ========================================================================
    // 生成
    // ========================================================================
    Generate {
        items: &'a [AstGenItem<'a>],
        span: Span,
    },
    GenerateIf {
        cond: &'a AstExpr<'a>,
        items: &'a [AstGenItem<'a>],
        span: Span,
    },
    GenerateFor {
        init: &'a AstDecl<'a>,
        cond: &'a AstExpr<'a>,
        step: &'a AstStmt<'a>,
        items: &'a [AstGenItem<'a>],
        span: Span,
    },
    GenerateCase {
        expr: &'a AstExpr<'a>,
        items: &'a [AstGenCaseItem<'a>],
        span: Span,
    },
}

impl<'a> AstDecl<'a> {
    pub fn span(&self) -> Span {
        match self {
            AstDecl::Module { span, .. } => *span,
            AstDecl::Interface { span, .. } => *span,
            AstDecl::Program { span, .. } => *span,
            AstDecl::Package { span, .. } => *span,
            AstDecl::Primitive { span, .. } => *span,
            AstDecl::Config { span, .. } => *span,
            AstDecl::Class { span, .. } => *span,
            AstDecl::Function { span, .. } => *span,
            AstDecl::Task { span, .. } => *span,
            AstDecl::Typedef { span, .. } => *span,
            AstDecl::StructDef { span, .. } => *span,
            AstDecl::UnionDef { span, .. } => *span,
            AstDecl::EnumDef { span, .. } => *span,
            AstDecl::Var { span, .. } => *span,
            AstDecl::Port { span, .. } => *span,
            AstDecl::Param { span, .. } => *span,
            AstDecl::LocalParam { span, .. } => *span,
            AstDecl::Assert { span, .. } => *span,
            AstDecl::Assume { span, .. } => *span,
            AstDecl::Cover { span, .. } => *span,
            AstDecl::Restrict { span, .. } => *span,
            AstDecl::Covergroup { span, .. } => *span,
            AstDecl::Generate { span, .. } => *span,
            AstDecl::GenerateIf { span, .. } => *span,
            AstDecl::GenerateFor { span, .. } => *span,
            AstDecl::GenerateCase { span, .. } => *span,
        }
    }
}

// ============================================================================
// 辅助结构体（带生命周期）
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortDirection {
    Input,
    Output,
    Inout,
    Ref,
}

#[derive(Debug, Clone)]
pub struct AstPort<'a> {
    pub direction: PortDirection,
    pub name: SymbolId,
    pub ty: &'a AstType<'a>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct AstParam<'a> {
    pub name: SymbolId,
    pub ty: &'a AstType<'a>,
    pub default: Option<&'a AstExpr<'a>>,
    pub direction: Option<PortDirection>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum AstModuleItem<'a> {
    Decl(&'a AstDecl<'a>, Span),
    Stmt(&'a AstStmt<'a>, Span),
    Generate(&'a AstDecl<'a>, Span),
}

#[derive(Debug, Clone)]
pub enum AstPackageItem<'a> {
    Decl(&'a AstDecl<'a>, Span),
    Import(SymbolId, Span),
    Export(SymbolId, Span),
}

#[derive(Debug, Clone)]
pub enum AstClassItem<'a> {
    Decl(&'a AstDecl<'a>, Span),
    Method(&'a AstDecl<'a>, Span),
    Constraint(&'a AstDecl<'a>, Span),
}

#[derive(Debug, Clone)]
pub enum AstCoverItem<'a> {
    Coverpoint {
        name: SymbolId,
        expr: &'a AstExpr<'a>,
        bins: &'a [AstCoverBin<'a>],
        span: Span,
    },
    Cross {
        name: SymbolId,
        points: &'a [SymbolId],
        bins: &'a [AstCoverBin<'a>],
        span: Span,
    },
}

#[derive(Debug, Clone)]
pub struct AstCoverBin<'a> {
    pub name: SymbolId,
    pub values: &'a [&'a AstExpr<'a>],
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum AstGenItem<'a> {
    Decl(&'a AstDecl<'a>, Span),
    Stmt(&'a AstStmt<'a>, Span),
    Generate(&'a AstDecl<'a>, Span),
}

#[derive(Debug, Clone)]
pub struct AstPrimitiveEntry<'a> {
    pub inputs: &'a [&'a AstExpr<'a>],
    pub output: &'a AstExpr<'a>,
    pub span: Span,
}
