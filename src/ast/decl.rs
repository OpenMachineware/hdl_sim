//! SystemVerilog 声明 AST

use crate::ast::expr::{AstEvent, AstExpr};
use crate::ast::stmt::{AstGenCaseItem, AstStmt};
use crate::ast::r#type::{
    AstEnumValue, AstStructField, AstType, AstUnionField,
};
use crate::base::{NodeId, Span, StringId, SymbolId};
use crate::lex::token::TimeValue;

/// 声明节点（带生命周期，在 Arena 中分配）
#[derive(Debug, Clone)]
pub enum AstDecl<'a> {
    // ========================================================================
    // 设计单元
    // ========================================================================
    Module {
        node_id: NodeId,
        name: SymbolId,
        params: &'a [(SymbolId, Option<&'a AstExpr<'a>>)],
        ports: &'a [AstPort<'a>],
        items: &'a [AstModuleItem<'a>],
        span: Span,
    },
    Interface {
        node_id: NodeId,
        name: SymbolId,
        params: &'a [(SymbolId, Option<&'a AstExpr<'a>>)],
        ports: &'a [AstPort<'a>],
        items: &'a [AstInterfaceItem<'a>],
        span: Span,
    },
    Program {
        node_id: NodeId,
        name: SymbolId,
        ports: &'a [AstPort<'a>],
        items: &'a [AstProgramItem<'a>],
        span: Span,
    },
    Package {
        node_id: NodeId,
        name: SymbolId,
        items: &'a [AstPackageItem<'a>],
        span: Span,
    },
    Primitive {
        node_id: NodeId,
        name: SymbolId,
        ports: &'a [AstPort<'a>],
        table: &'a [AstPrimitiveEntry<'a>],
        span: Span,
    },
    Config {
        node_id: NodeId,
        name: SymbolId,
        span: Span,
    },
    Instance {
        node_id: NodeId,
        module: SymbolId,                   // sub_module
        name: SymbolId,                     // inst
        params: &'a [AstInstanceParam<'a>], // 参数重载 #(.W(8))，这里暂时为空
        conns: &'a [AstPortConnection<'a>], // 端口连接
        span: Span,
    },
    Import {
        node_id: NodeId,
        pkg: SymbolId,
        target: ImportTarget<'a>,
        span: Span,
    },

    Bind {
        node_id: NodeId,
        target: SymbolId,   // 被绑定的模块/实例名
        module: SymbolId,   // 要绑进去的模块名
        instance: SymbolId, // 绑定实例名
        params: &'a [AstInstanceParam<'a>],
        conns: &'a [AstPortConnection<'a>],
        span: Span,
    },

    // ========================================================================
    // 类
    // ========================================================================
    Class {
        node_id: NodeId,
        name: SymbolId,
        virtual_: bool,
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
        node_id: NodeId,
        name: SymbolId,
        return_ty: &'a AstType<'a>,
        params: &'a [AstParam<'a>],
        stmts: &'a [AstStmt<'a>],
        automatic: bool,
        virtual_: bool,
        final_: bool,
        pure: bool,
        extern_: bool,
        span: Span,
    },
    Task {
        node_id: NodeId,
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
        node_id: NodeId,
        name: SymbolId,
        ty: &'a AstType<'a>,
        span: Span,
    },
    StructDef {
        node_id: NodeId,
        name: SymbolId,
        fields: &'a [AstStructField<'a>],
        packed: bool,
        span: Span,
    },
    UnionDef {
        node_id: NodeId,
        name: SymbolId,
        fields: &'a [AstUnionField<'a>],
        packed: bool,
        tagged: bool,
        span: Span,
    },
    EnumDef {
        node_id: NodeId,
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
        node_id: NodeId,
        names: &'a [(SymbolId, Option<&'a AstExpr<'a>>)],
        ty: &'a AstType<'a>,
        rand_modifier: RandModifier,
        span: Span,
    },
    Port {
        node_id: NodeId,
        name: SymbolId,
        direction: PortDirection,
        ty: &'a AstType<'a>,
        span: Span,
    },
    Param {
        node_id: NodeId,
        name: SymbolId,
        ty: Option<&'a AstType<'a>>,
        default: Option<&'a AstExpr<'a>>,
        span: Span,
    },
    LocalParam {
        node_id: NodeId,
        name: SymbolId,
        ty: Option<&'a AstType<'a>>,
        value: &'a AstExpr<'a>,
        span: Span,
    },
    Constraint {
        node_id: NodeId,
        name: SymbolId,
        body: &'a [&'a AstExpr<'a>], // 约束表达式列表，每个以分号结尾
        span: Span,
    },
    Let {
        node_id: NodeId,
        name: SymbolId,
        expr: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // 断言
    // ========================================================================
    Assert {
        node_id: NodeId,
        expr: &'a AstExpr<'a>,
        label: Option<SymbolId>,
        span: Span,
    },
    Assume {
        node_id: NodeId,
        expr: &'a AstExpr<'a>,
        label: Option<SymbolId>,
        span: Span,
    },
    Cover {
        node_id: NodeId,
        expr: &'a AstExpr<'a>,
        label: Option<SymbolId>,
        span: Span,
    },
    Restrict {
        node_id: NodeId,
        expr: &'a AstExpr<'a>,
        label: Option<SymbolId>,
        span: Span,
    },

    // ========================================================================
    // 并发断言 (property)
    // ========================================================================
    AssertProperty {
        node_id: NodeId,
        expr: &'a AstExpr<'a>,
        label: Option<SymbolId>,
        span: Span,
    },
    AssumeProperty {
        node_id: NodeId,
        expr: &'a AstExpr<'a>,
        label: Option<SymbolId>,
        span: Span,
    },
    CoverProperty {
        node_id: NodeId,
        expr: &'a AstExpr<'a>,
        label: Option<SymbolId>,
        span: Span,
    },

    // ========================================================================
    // 序列 / 属性定义
    // ========================================================================
    Sequence {
        node_id: NodeId,
        name: SymbolId,
        expr: Option<&'a AstExpr<'a>>,
        span: Span,
    },
    Property {
        node_id: NodeId,
        name: SymbolId,
        expr: Option<&'a AstExpr<'a>>,
        span: Span,
    },

    // ========================================================================
    // DPI (Direct Programming Interface)
    // ========================================================================
    DpiImport {
        node_id: NodeId,
        spec: StringId, // "DPI-C" 字符串字面量的 symbol
        context_: bool, // context 修饰符（暂时 false，以后加 KwContext 再开）
        pure: bool,     // pure 修饰符
        is_task: bool,  // true = task, false = function
        return_ty: Option<&'a AstType<'a>>, // task 为 None
        name: SymbolId,
        params: &'a [AstParam<'a>],
        span: Span,
    },
    DpiExport {
        node_id: NodeId,
        spec: StringId,          // "DPI-C"
        name: SymbolId,          // SV 侧名字
        alias: Option<SymbolId>, // C 侧别名（export "DPI-C" foo = bar;）
        span: Span,
    },

    // ========================================================================
    // 覆盖率
    // ========================================================================
    Covergroup {
        node_id: NodeId,
        name: SymbolId,
        items: &'a [AstCoverItem<'a>],
        span: Span,
    },

    // ========================================================================
    // 生成
    // ========================================================================
    Generate {
        node_id: NodeId,
        items: &'a [AstGenItem<'a>],
        span: Span,
    },
    GenerateIf {
        node_id: NodeId,
        cond: &'a AstExpr<'a>,
        items: &'a [AstGenItem<'a>],
        span: Span,
    },
    GenerateFor {
        node_id: NodeId,
        init: &'a AstDecl<'a>,
        cond: &'a AstExpr<'a>,
        step: &'a AstStmt<'a>,
        items: &'a [AstGenItem<'a>],
        span: Span,
    },
    GenerateCase {
        node_id: NodeId,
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
            AstDecl::Instance { span, .. } => *span,
            AstDecl::Import { span, .. } => *span,
            AstDecl::Bind { span, .. } => *span,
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
            AstDecl::Constraint { span, .. } => *span,
            AstDecl::Let { span, .. } => *span,
            AstDecl::Assert { span, .. } => *span,
            AstDecl::Assume { span, .. } => *span,
            AstDecl::Cover { span, .. } => *span,
            AstDecl::Restrict { span, .. } => *span,
            AstDecl::AssertProperty { span, .. } => *span,
            AstDecl::AssumeProperty { span, .. } => *span,
            AstDecl::CoverProperty { span, .. } => *span,
            AstDecl::Sequence { span, .. } => *span,
            AstDecl::Property { span, .. } => *span,
            AstDecl::DpiImport { span, .. } => *span,
            AstDecl::DpiExport { span, .. } => *span,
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
    Clocking,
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
    pub ty: Option<&'a AstType<'a>>,
    pub default: Option<&'a AstExpr<'a>>,
    pub direction: Option<PortDirection>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum AstModuleItem<'a> {
    Decl(NodeId, &'a AstDecl<'a>, Span),
    Stmt(NodeId, &'a AstStmt<'a>, Span),
    Generate(NodeId, &'a AstDecl<'a>, Span),
    /// `timeunit 1ns;`
    TimeUnit {
        node_id: NodeId,
        value: TimeValue,
        span: Span,
    },
    /// `timeprecision 1ps;`
    TimePrecision {
        node_id: NodeId,
        value: TimeValue,
        span: Span,
    },
    Clocking {
        node_id: NodeId,
        name: SymbolId,
        event: &'a AstEvent<'a>,
        items: &'a [AstClockingItem<'a>],
        span: Span,
    },
}

#[derive(Debug, Clone)]
pub enum AstPackageItem<'a> {
    Decl(NodeId, &'a AstDecl<'a>, Span),
    Import(NodeId, SymbolId, Span),
    Export(NodeId, SymbolId, Span),
}

#[derive(Debug, Clone)]
pub enum AstClassItem<'a> {
    Decl(NodeId, &'a AstDecl<'a>, Span),
    Method(NodeId, &'a AstDecl<'a>, Span),
    Constraint(NodeId, &'a AstDecl<'a>, Span),
}

#[derive(Debug, Clone)]
pub enum AstCoverItem<'a> {
    Coverpoint {
        node_id: NodeId,
        name: SymbolId,
        expr: &'a AstExpr<'a>,
        bins: &'a [AstCoverBin<'a>],
        span: Span,
    },
    Cross {
        node_id: NodeId,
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
pub struct AstGenForInit<'a> {
    pub var_type: &'a AstType<'a>,
    pub name: SymbolId,
    pub init: &'a AstExpr<'a>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum AstGenItem<'a> {
    Decl(NodeId, &'a AstDecl<'a>, Span),
    Stmt(NodeId, &'a AstStmt<'a>, Span),
    If {
        node_id: NodeId,
        cond: &'a AstExpr<'a>,
        then_items: &'a [AstGenItem<'a>],
        else_items: Option<&'a [AstGenItem<'a>]>,
        span: Span,
    },
    Generate(NodeId, &'a AstDecl<'a>, Span),
    For {
        node_id: NodeId,
        init: AstGenForInit<'a>,
        cond: &'a AstExpr<'a>,
        step: &'a AstStmt<'a>,
        body: &'a [AstGenItem<'a>],
        span: Span,
    },
}

#[derive(Debug, Clone)]
pub struct AstPrimitiveEntry<'a> {
    pub inputs: &'a [&'a AstExpr<'a>],
    pub output: &'a AstExpr<'a>,
    pub span: Span,
}

// ============================================================================
// Modport / Clocking 相关结构体
// ============================================================================

/// modport 里的单个端口声明
#[derive(Debug, Clone)]
pub struct AstModportPort<'a> {
    pub direction: PortDirection,
    pub name: SymbolId,
    /// `.port_name(inner_expr)` 形式，如 `.clk(clock)`；简单形式时为 `None`
    pub expr: Option<&'a AstExpr<'a>>,
    pub span: Span,
}

/// clocking 块内部的 item
#[derive(Debug, Clone)]
pub enum AstClockingItem<'a> {
    /// `default input #skew output #skew;`
    Default {
        node_id: NodeId,
        input_skew: Option<&'a AstExpr<'a>>,
        output_skew: Option<&'a AstExpr<'a>>,
        span: Span,
    },
    /// `input name = default_value;`
    Input {
        node_id: NodeId,
        name: SymbolId,
        skew: Option<&'a AstExpr<'a>>,
        default_value: Option<&'a AstExpr<'a>>,
        span: Span,
    },
    /// `output name = default_value;`
    Output {
        node_id: NodeId,
        name: SymbolId,
        skew: Option<&'a AstExpr<'a>>,
        default_value: Option<&'a AstExpr<'a>>,
        span: Span,
    },
    /// `inout name;`
    Inout { node_id: NodeId, name: SymbolId, span: Span },
}

// ============================================================================
// AstInterfaceItem
// ============================================================================

#[derive(Debug, Clone)]
pub enum AstInterfaceItem<'a> {
    Decl(NodeId, &'a AstDecl<'a>, Span),
    Stmt(NodeId, &'a AstStmt<'a>, Span),
    Modport {
        node_id: NodeId,
        name: SymbolId,
        ports: &'a [AstModportPort<'a>],
        span: Span,
    },
    Clocking {
        node_id: NodeId,
        name: SymbolId,
        event: &'a AstEvent<'a>,
        items: &'a [AstClockingItem<'a>],
        span: Span,
    },
}

// ============================================================================
// AstProgramItem
// ============================================================================

#[derive(Debug, Clone)]
pub enum AstProgramItem<'a> {
    Decl(NodeId, &'a AstDecl<'a>, Span),
    Stmt(NodeId, &'a AstStmt<'a>, Span),
    /// `timeunit 1ns;`
    TimeUnit {
        node_id: NodeId,
        value: TimeValue,
        span: Span,
    },
    /// `timeprecision 1ps;`
    TimePrecision {
        node_id: NodeId,
        value: TimeValue,
        span: Span,
    },
}

#[derive(Debug, Clone)]
pub struct AstPortConnection<'a> {
    pub node_id: NodeId,
    pub port: SymbolId,        // .a 里的 a
    pub expr: &'a AstExpr<'a>, // (w) 里的 w
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct AstInstanceParam<'a> {
    pub name: SymbolId,
    pub expr: &'a AstExpr<'a>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum ImportTarget<'a> {
    All,                                      // pkg::*
    Named(SymbolId),                          // pkg::symbol
    List(&'a [(SymbolId, Option<SymbolId>)]), // pkg::{a, b as c}（以后扩展）
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RandModifier {
    None,
    Rand,
    Randc,
}
