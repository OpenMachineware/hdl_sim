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

//! SystemVerilog declaration AST

use crate::ast::expr::{AstEvent, AstExpr};
use crate::ast::stmt::{AstGenCaseItem, AstStmt};
use crate::ast::r#type::{
    AstEnumValue, AstStructField, AstType, AstUnionField,
};
use crate::base::{Span, StringId, SymbolId, SyntaxId};
use crate::lex::token::TimeValue;

/// Declaration node (with a lifetime, allocated in the Arena)
#[derive(Debug, Clone)]
pub enum AstDecl<'a> {
    // ========================================================================
    // Design units
    // ========================================================================
    Module {
        syntax_id: SyntaxId,
        name: SymbolId,
        params: &'a [(SymbolId, Option<&'a AstExpr<'a>>)],
        ports: &'a [AstPort<'a>],
        items: &'a [AstModuleItem<'a>],
        span: Span,
    },
    Interface {
        syntax_id: SyntaxId,
        name: SymbolId,
        params: &'a [(SymbolId, Option<&'a AstExpr<'a>>)],
        ports: &'a [AstPort<'a>],
        items: &'a [AstInterfaceItem<'a>],
        span: Span,
    },
    Program {
        syntax_id: SyntaxId,
        name: SymbolId,
        ports: &'a [AstPort<'a>],
        items: &'a [AstProgramItem<'a>],
        span: Span,
    },
    Package {
        syntax_id: SyntaxId,
        name: SymbolId,
        items: &'a [AstPackageItem<'a>],
        span: Span,
    },
    Primitive {
        syntax_id: SyntaxId,
        name: SymbolId,
        ports: &'a [AstPort<'a>],
        table: &'a [AstPrimitiveEntry<'a>],
        span: Span,
    },
    Config {
        syntax_id: SyntaxId,
        name: SymbolId,
        span: Span,
    },
    Instance {
        syntax_id: SyntaxId,
        module: SymbolId,                   // sub_module
        name: SymbolId,                     // inst
        params: &'a [AstInstanceParam<'a>], // parameter overrides #(.W(8))
        conns: &'a [AstPortConnection<'a>], // port connections
        span: Span,
    },
    Import {
        syntax_id: SyntaxId,
        pkg: SymbolId,
        target: ImportTarget<'a>,
        span: Span,
    },

    Bind {
        syntax_id: SyntaxId,
        target: SymbolId, // the module/instance name to bind to
        module: SymbolId, // the module name to bind in
        instance: SymbolId, // the bound instance name
        params: &'a [AstInstanceParam<'a>],
        conns: &'a [AstPortConnection<'a>],
        span: Span,
    },

    // ========================================================================
    // Classes
    // ========================================================================
    Class {
        syntax_id: SyntaxId,
        name: SymbolId,
        virtual_: bool,
        extends: Option<SymbolId>,
        implements: &'a [SymbolId],
        params: &'a [AstParam<'a>],
        items: &'a [AstClassItem<'a>],
        span: Span,
    },

    // ========================================================================
    // Functions / tasks
    // ========================================================================
    Function {
        syntax_id: SyntaxId,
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
        syntax_id: SyntaxId,
        name: SymbolId,
        params: &'a [AstParam<'a>],
        stmts: &'a [AstStmt<'a>],
        automatic: bool,
        span: Span,
    },

    // ========================================================================
    // Data type definitions
    // ========================================================================
    Typedef {
        syntax_id: SyntaxId,
        name: SymbolId,
        ty: &'a AstType<'a>,
        span: Span,
    },
    StructDef {
        syntax_id: SyntaxId,
        name: SymbolId,
        fields: &'a [AstStructField<'a>],
        packed: bool,
        span: Span,
    },
    UnionDef {
        syntax_id: SyntaxId,
        name: SymbolId,
        fields: &'a [AstUnionField<'a>],
        packed: bool,
        tagged: bool,
        span: Span,
    },
    EnumDef {
        syntax_id: SyntaxId,
        name: SymbolId,
        base_ty: Option<&'a AstType<'a>>,
        values: &'a [AstEnumValue<'a>],
        packed: bool,
        span: Span,
    },

    // ========================================================================
    // Variables / ports / parameters
    // ========================================================================
    Var {
        syntax_id: SyntaxId,
        names: &'a [(SymbolId, Option<&'a AstExpr<'a>>)],
        ty: &'a AstType<'a>,
        rand_modifier: RandModifier,
        span: Span,
    },
    Port {
        syntax_id: SyntaxId,
        name: SymbolId,
        direction: PortDirection,
        ty: &'a AstType<'a>,
        span: Span,
    },
    Param {
        syntax_id: SyntaxId,
        name: SymbolId,
        ty: Option<&'a AstType<'a>>,
        default: Option<&'a AstExpr<'a>>,
        span: Span,
    },
    LocalParam {
        syntax_id: SyntaxId,
        name: SymbolId,
        ty: Option<&'a AstType<'a>>,
        value: &'a AstExpr<'a>,
        span: Span,
    },
    Constraint {
        syntax: SyntaxId,
        name: SymbolId,
        body: &'a [&'a AstExpr<'a>], // constraint exprs, each ending with ';'
        span: Span,
    },
    Let {
        syntax_id: SyntaxId,
        name: SymbolId,
        expr: &'a AstExpr<'a>,
        span: Span,
    },

    // ========================================================================
    // Assertions
    // ========================================================================
    Assert {
        syntax_id: SyntaxId,
        expr: &'a AstExpr<'a>,
        label: Option<SymbolId>,
        span: Span,
    },
    Assume {
        syntax_id: SyntaxId,
        expr: &'a AstExpr<'a>,
        label: Option<SymbolId>,
        span: Span,
    },
    Cover {
        syntax_id: SyntaxId,
        expr: &'a AstExpr<'a>,
        label: Option<SymbolId>,
        span: Span,
    },
    Restrict {
        syntax_id: SyntaxId,
        expr: &'a AstExpr<'a>,
        label: Option<SymbolId>,
        span: Span,
    },

    // ========================================================================
    // Concurrent assertions (property)
    // ========================================================================
    AssertProperty {
        syntax_id: SyntaxId,
        expr: &'a AstExpr<'a>,
        label: Option<SymbolId>,
        span: Span,
    },
    AssumeProperty {
        syntax_id: SyntaxId,
        expr: &'a AstExpr<'a>,
        label: Option<SymbolId>,
        span: Span,
    },
    CoverProperty {
        syntax_id: SyntaxId,
        expr: &'a AstExpr<'a>,
        label: Option<SymbolId>,
        span: Span,
    },

    // ========================================================================
    // Sequence / property definitions
    // ========================================================================
    Sequence {
        syntax_id: SyntaxId,
        name: SymbolId,
        expr: Option<&'a AstExpr<'a>>,
        span: Span,
    },
    Property {
        syntax_id: SyntaxId,
        name: SymbolId,
        expr: Option<&'a AstExpr<'a>>,
        span: Span,
    },

    // ========================================================================
    // DPI (Direct Programming Interface)
    // ========================================================================
    DpiImport {
        syntax_id: SyntaxId,
        spec: StringId, // symbol of the "DPI-C" string literal
        context_: bool, // context modifier (false; add with KwContext)
        pure: bool,     // pure modifier
        is_task: bool,  // true = task, false = function
        return_ty: Option<&'a AstType<'a>>, // None for tasks
        name: SymbolId,
        params: &'a [AstParam<'a>],
        span: Span,
    },
    DpiExport {
        syntax_id: SyntaxId,
        spec: StringId,          // "DPI-C"
        name: SymbolId,          // the SV-side name
        alias: Option<SymbolId>, // the C-side alias (export "DPI-C" foo = bar;)
        span: Span,
    },

    // ========================================================================
    // Coverage
    // ========================================================================
    Covergroup {
        syntax_id: SyntaxId,
        name: SymbolId,
        items: &'a [AstCoverItem<'a>],
        span: Span,
    },

    // ========================================================================
    // Generate
    // ========================================================================
    Generate {
        syntax_id: SyntaxId,
        items: &'a [AstGenItem<'a>],
        span: Span,
    },
    GenerateIf {
        syntax_id: SyntaxId,
        cond: &'a AstExpr<'a>,
        items: &'a [AstGenItem<'a>],
        span: Span,
    },
    GenerateFor {
        syntax_id: SyntaxId,
        init: &'a AstDecl<'a>,
        cond: &'a AstExpr<'a>,
        step: &'a AstStmt<'a>,
        items: &'a [AstGenItem<'a>],
        span: Span,
    },
    GenerateCase {
        syntax_id: SyntaxId,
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
// Helper structures (with a lifetime)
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
    Decl(SyntaxId, &'a AstDecl<'a>, Span),
    Stmt(SyntaxId, &'a AstStmt<'a>, Span),
    Generate(SyntaxId, &'a AstDecl<'a>, Span),
    /// `timeunit 1ns;`
    TimeUnit {
        syntax_id: SyntaxId,
        value: TimeValue,
        span: Span,
    },
    /// `timeprecision 1ps;`
    TimePrecision {
        syntax_id: SyntaxId,
        value: TimeValue,
        span: Span,
    },
    Clocking {
        syntax_id: SyntaxId,
        name: SymbolId,
        event: &'a AstEvent<'a>,
        items: &'a [AstClockingItem<'a>],
        span: Span,
    },
}

#[derive(Debug, Clone)]
pub enum AstPackageItem<'a> {
    Decl(SyntaxId, &'a AstDecl<'a>, Span),
    Import(SyntaxId, SymbolId, Span),
    Export(SyntaxId, SymbolId, Span),
}

#[derive(Debug, Clone)]
pub enum AstClassItem<'a> {
    Decl(SyntaxId, &'a AstDecl<'a>, Span),
    Method(SyntaxId, &'a AstDecl<'a>, Span),
    Constraint(SyntaxId, &'a AstDecl<'a>, Span),
}

#[derive(Debug, Clone)]
pub enum AstCoverItem<'a> {
    Coverpoint {
        syntax_id: SyntaxId,
        name: SymbolId,
        expr: &'a AstExpr<'a>,
        bins: &'a [AstCoverBin<'a>],
        span: Span,
    },
    Cross {
        syntax_id: SyntaxId,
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
    Decl(SyntaxId, &'a AstDecl<'a>, Span),
    Stmt(SyntaxId, &'a AstStmt<'a>, Span),
    If {
        syntax_id: SyntaxId,
        cond: &'a AstExpr<'a>,
        then_items: &'a [AstGenItem<'a>],
        else_items: Option<&'a [AstGenItem<'a>]>,
        span: Span,
    },
    Generate(SyntaxId, &'a AstDecl<'a>, Span),
    For {
        syntax_id: SyntaxId,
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
// Modport / clocking related structures
// ============================================================================

/// A single port declaration inside a modport
#[derive(Debug, Clone)]
pub struct AstModportPort<'a> {
    pub direction: PortDirection,
    pub name: SymbolId,
    /// `.port_name(inner_expr)` form, e.g. `.clk(clock)`;
    /// `None` for the simple form
    pub expr: Option<&'a AstExpr<'a>>,
    pub span: Span,
}

/// An item inside a clocking block
#[derive(Debug, Clone)]
pub enum AstClockingItem<'a> {
    /// `default input #skew output #skew;`
    Default {
        syntax_id: SyntaxId,
        input_skew: Option<&'a AstExpr<'a>>,
        output_skew: Option<&'a AstExpr<'a>>,
        span: Span,
    },
    /// `input name = default_value;`
    Input {
        syntax_id: SyntaxId,
        name: SymbolId,
        skew: Option<&'a AstExpr<'a>>,
        default_value: Option<&'a AstExpr<'a>>,
        span: Span,
    },
    /// `output name = default_value;`
    Output {
        syntax_id: SyntaxId,
        name: SymbolId,
        skew: Option<&'a AstExpr<'a>>,
        default_value: Option<&'a AstExpr<'a>>,
        span: Span,
    },
    /// `inout name;`
    Inout { syntax_id: SyntaxId, name: SymbolId, span: Span },
}

// ============================================================================
// AstInterfaceItem
// ============================================================================

#[derive(Debug, Clone)]
pub enum AstInterfaceItem<'a> {
    Decl(SyntaxId, &'a AstDecl<'a>, Span),
    Stmt(SyntaxId, &'a AstStmt<'a>, Span),
    Modport {
        syntax_id: SyntaxId,
        name: SymbolId,
        ports: &'a [AstModportPort<'a>],
        span: Span,
    },
    Clocking {
        syntax_id: SyntaxId,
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
    Decl(SyntaxId, &'a AstDecl<'a>, Span),
    Stmt(SyntaxId, &'a AstStmt<'a>, Span),
    /// `timeunit 1ns;`
    TimeUnit {
        syntax_id: SyntaxId,
        value: TimeValue,
        span: Span,
    },
    /// `timeprecision 1ps;`
    TimePrecision {
        syntax_id: SyntaxId,
        value: TimeValue,
        span: Span,
    },
}

#[derive(Debug, Clone)]
pub struct AstPortConnection<'a> {
    pub syntax_id: SyntaxId,
    pub port: SymbolId,        // the a in .a
    pub expr: &'a AstExpr<'a>, // the w in (w)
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
    List(&'a [(SymbolId, Option<SymbolId>)]), // pkg::{a, b as c} (later)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RandModifier {
    None,
    Rand,
    Randc,
}
