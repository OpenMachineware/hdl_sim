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

//! Sema Visitor: traverse the AST and populate semantic info.
//!
//! While traversing the AST the visitor:
//! 1. Resolves every type (via TypeResolver) and stores the resulting
//!    `type_id` in `SemaContext::syntax_to_type`.
//! 2. Maintains a scope stack to declare / look up symbols.
//! 3. Persists all semantic info into the SemaContext maps
//!    (`syntax_to_type` / `symbol_to_def_syntax` / `references`).
//!    After the traversal the HIR Builder queries these maps by
//!    `syntax_id`.
//!
//! Note on the refactored AST: `syntax_id` now lives inside each enum
//! variant of `AstDecl` / `AstStmt` / `AstExpr` instead of on a wrapper
//! node, so the visit methods take a single `&Ast*` argument and read
//! the node's own `syntax_id` from the matched variant.

use crate::ast::*;
use crate::base::{Span, SymbolId, SyntaxId, TypeId};
use crate::sema::context::SemaContext;
use crate::sema::error::{SemaError, SemaErrorKind};
use crate::sema::resolver::TypeResolver;
use rustc_hash::FxHashMap;

// Dual lifetime:
// - `'a`: the arena/pool borrow inside SemaContext, which is also the AST's
//   lifetime.
// - `'ctx`: the visitor's mutable borrow of SemaContext, independent of `'a`.
//
// Purpose of the split: after the visitor drops, `'ctx` ends immediately, so
// the driver can access `sema_ctx.errors` / re-borrow sema_ctx for the
// HIRBuilder; otherwise `'a` (held by `units: AstNode<'a>`) would lock the
// visitor's &mut until units is released.
pub struct SemaVisitor<'a, 'ctx> {
    ctx: &'ctx mut SemaContext<'a>,
    scopes: Vec<FxHashMap<SymbolId, (SyntaxId, TypeId)>>,
    /// Synthesis mode: checks non-synthesizable statements and reports errors
    synthesis_mode: bool,
}

impl<'a, 'ctx> SemaVisitor<'a, 'ctx> {
    pub fn new(ctx: &'ctx mut SemaContext<'a>) -> Self {
        let mut scopes = Vec::new();
        scopes.push(FxHashMap::default());
        SemaVisitor { ctx, scopes, synthesis_mode: false }
    }

    /// Enables synthesis mode (checks for non-synthesizable statements)
    pub fn with_synthesis_mode(mut self, mode: bool) -> Self {
        self.synthesis_mode = mode;
        self
    }

    // ========================================================================
    // Scope management
    // ========================================================================
    fn push_scope(&mut self) {
        self.scopes.push(FxHashMap::default());
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    fn declare(&mut self, name: SymbolId, def_syntax_id: SyntaxId, ty: TypeId) {
        // Duplicate-declaration check: if the current scope already declares
        // the same name → SymbolAlreadyDefined
        if let Some(current) = self.scopes.last() {
            if current.contains_key(&name) {
                let span =
                    Span::new(crate::base::source_db::FileId::INVALID, 0, 0);
                let err = SemaError::new(
                    def_syntax_id,
                    SemaErrorKind::SymbolAlreadyDefined {
                        name: format!("sym_{}", name.0),
                    },
                    span,
                );
                self.ctx.errors.push(err);
                return;
            }
        }
        if let Some(current) = self.scopes.last_mut() {
            current.insert(name, (def_syntax_id, ty));
        }
        self.ctx.symbol_to_def_syntax.insert(name, def_syntax_id);
        self.ctx.syntax_to_def_symbol.insert(def_syntax_id, name);
    }

    fn lookup(
        &mut self,
        name: SymbolId,
        use_syntax_id: SyntaxId,
        span: Span,
    ) -> TypeId {
        for scope in self.scopes.iter().rev() {
            if let Some(&(def_syntax_id, ty)) = scope.get(&name) {
                self.ctx
                    .references
                    .entry(use_syntax_id)
                    .or_default()
                    .push(def_syntax_id);
                return ty;
            }
        }
        let err = SemaError::new(
            use_syntax_id,
            SemaErrorKind::UndeclaredIdent { name },
            span,
        );
        self.ctx.errors.push(err);
        self.ctx.type_pool.int()
    }

    // ========================================================================
    // Entry points
    // ========================================================================
    pub fn visit_ast(&mut self, nodes: &[AstNode<'a>]) {
        for node in nodes {
            self.visit_node(node);
        }
    }

    pub fn visit_node(&mut self, node: &AstNode<'a>) {
        match node.kind {
            AstNodeKind::Decl(decl) => self.visit_decl(decl),
            AstNodeKind::Stmt(stmt) => self.visit_stmt(stmt),
            AstNodeKind::Expr(expr) => self.visit_expr(expr),
        }
    }

    // ========================================================================
    // Declarations
    // ========================================================================
    pub fn visit_decl(&mut self, decl: &AstDecl<'a>) {
        match decl {
            AstDecl::Module {
                syntax_id,
                name,
                params: _,
                ports,
                items,
                span,
            } => match self.ctx.try_register_design_unit(*name, *syntax_id) {
                Ok(()) => {
                    // Register the module port list (for validation at
                    // instantiation)
                    let port_names: Vec<SymbolId> =
                        ports.iter().map(|p| p.name).collect();
                    self.ctx.module_ports.insert(*name, port_names);
                    self.push_scope();
                    for port in *ports {
                        self.visit_port(port);
                    }
                    for item in *items {
                        self.visit_module_item(item);
                    }
                    self.pop_scope();
                }
                Err(_prev_syntax) => {
                    let err = SemaError::new(
                        *syntax_id,
                        SemaErrorKind::ModuleAlreadyDefined {
                            name: format!("sym_{}", name.0),
                        },
                        *span,
                    );
                    self.ctx.errors.push(err);
                }
            },
            AstDecl::Interface {
                syntax_id,
                name,
                params: _,
                ports,
                items,
                span,
            } => match self.ctx.try_register_design_unit(*name, *syntax_id) {
                Ok(()) => {
                    self.push_scope();
                    for port in *ports {
                        self.visit_port(port);
                    }
                    for item in *items {
                        self.visit_interface_item(item);
                    }
                    self.pop_scope();
                }
                Err(_) => {
                    let err = SemaError::new(
                        *syntax_id,
                        SemaErrorKind::ModuleAlreadyDefined {
                            name: format!("sym_{}", name.0),
                        },
                        *span,
                    );
                    self.ctx.errors.push(err);
                }
            },
            AstDecl::Program { syntax_id, name, ports, items, span } => {
                match self.ctx.try_register_design_unit(*name, *syntax_id) {
                    Ok(()) => {
                        self.push_scope();
                        for port in *ports {
                            self.visit_port(port);
                        }
                        for item in *items {
                            self.visit_program_item(item);
                        }
                        self.pop_scope();
                    }
                    Err(_) => {
                        let err = SemaError::new(
                            *syntax_id,
                            SemaErrorKind::ModuleAlreadyDefined {
                                name: format!("sym_{}", name.0),
                            },
                            *span,
                        );
                        self.ctx.errors.push(err);
                    }
                }
            }
            AstDecl::Package { syntax_id, name, items, span } => {
                match self.ctx.try_register_design_unit(*name, *syntax_id) {
                    Ok(()) => {
                        self.push_scope();
                        for item in *items {
                            self.visit_package_item(item);
                        }
                        self.pop_scope();
                    }
                    Err(_) => {
                        let err = SemaError::new(
                            *syntax_id,
                            SemaErrorKind::ModuleAlreadyDefined {
                                name: format!("sym_{}", name.0),
                            },
                            *span,
                        );
                        self.ctx.errors.push(err);
                    }
                }
            }
            AstDecl::Class { params, items, .. } => {
                self.push_scope();
                for param in *params {
                    self.visit_param(param);
                }
                for item in *items {
                    self.visit_class_item(item);
                }
                self.pop_scope();
            }
            AstDecl::Function {
                syntax_id,
                name,
                return_ty,
                params,
                stmts,
                ..
            } => {
                // First resolve the return type and register the function name
                // in the outer scope, then push a function scope and walk the
                // params/statements.
                self.resolve_type(return_ty.syntax_id, return_ty);
                if let Some(ret_ty_id) =
                    self.ctx.syntax_to_type.get(&return_ty.syntax_id).copied()
                {
                    self.ctx.syntax_to_type.insert(*syntax_id, ret_ty_id);
                    self.declare(*name, *syntax_id, ret_ty_id);
                }
                self.push_scope();
                for param in *params {
                    self.visit_param(param);
                }
                for stmt in *stmts {
                    self.visit_stmt(stmt);
                }
                self.pop_scope();
            }
            AstDecl::Task { syntax_id, name, params, stmts, .. } => {
                let void_ty = self.ctx.type_pool.void();
                self.ctx.syntax_to_type.insert(*syntax_id, void_ty);
                self.declare(*name, *syntax_id, void_ty);
                self.push_scope();
                for param in *params {
                    self.visit_param(param);
                }
                for stmt in *stmts {
                    self.visit_stmt(stmt);
                }
                self.pop_scope();
            }
            AstDecl::Typedef { syntax_id, name, ty, .. } => {
                let inner_sid = ty.syntax_id;
                self.resolve_type(inner_sid, ty);
                let maybe_ty = self.ctx.syntax_to_type.get(&inner_sid).copied();
                if let Some(ty_id) = maybe_ty {
                    self.ctx.syntax_to_type.insert(*syntax_id, ty_id);
                    self.ctx.register_typedef_name(*name, ty_id);
                    self.declare(*name, *syntax_id, ty_id);
                }
            }
            AstDecl::StructDef { syntax_id, name, fields, packed, .. } => {
                // First resolve the field types (populating syntax_to_type)
                for field in *fields {
                    self.resolve_type(field.ty.syntax_id, field.ty);
                }
                // Create the struct type itself
                let ty_id = {
                    #[allow(unused_variables)]
                    let resolver = TypeResolver::new(
                        self.ctx.type_pool,
                        &mut self.ctx.errors,
                        &self.ctx.typedefs,
                        &self.ctx.const_values,
                    );
                    let mut resolved_fields = Vec::new();
                    for f in *fields {
                        let field_ty = self
                            .ctx
                            .syntax_to_type
                            .get(&f.ty.syntax_id)
                            .copied()
                            .unwrap_or_else(|| self.ctx.type_pool.logic());
                        resolved_fields.push(
                            crate::base::type_pool::StructField {
                                name: f.name,
                                ty: field_ty,
                            },
                        );
                    }
                    self.ctx.type_pool.create_struct(resolved_fields, *packed)
                };
                self.ctx.syntax_to_type.insert(*syntax_id, ty_id);
                self.ctx.register_typedef_name(*name, ty_id);
                self.declare(*name, *syntax_id, ty_id);
            }
            AstDecl::UnionDef { syntax_id, name, fields, packed, .. } => {
                for field in *fields {
                    self.resolve_type(field.ty.syntax_id, field.ty);
                }
                let ty_id = {
                    let mut resolved_fields = Vec::new();
                    for f in *fields {
                        let field_ty = self
                            .ctx
                            .syntax_to_type
                            .get(&f.ty.syntax_id)
                            .copied()
                            .unwrap_or_else(|| self.ctx.type_pool.logic());
                        resolved_fields.push(
                            crate::base::type_pool::StructField {
                                name: f.name,
                                ty: field_ty,
                            },
                        );
                    }
                    self.ctx.type_pool.create_union(resolved_fields, *packed)
                };
                self.ctx.syntax_to_type.insert(*syntax_id, ty_id);
                self.ctx.register_typedef_name(*name, ty_id);
                self.declare(*name, *syntax_id, ty_id);
            }
            AstDecl::EnumDef { syntax_id, name, base_ty, values, .. } => {
                if let Some(ty) = base_ty {
                    self.resolve_type(ty.syntax_id, ty);
                }
                for value in *values {
                    if let Some(expr) = &value.value {
                        self.visit_expr(expr);
                    }
                }
                let maybe_ty = self.ctx.syntax_to_type.get(syntax_id).copied();
                if let Some(ty_id) = maybe_ty {
                    self.ctx.register_typedef_name(*name, ty_id);
                    self.declare(*name, *syntax_id, ty_id);
                }
            }
            AstDecl::Var { syntax_id, names, ty, .. } => {
                self.resolve_type(ty.syntax_id, ty);
                let ty_id = self
                    .ctx
                    .syntax_to_type
                    .get(&ty.syntax_id)
                    .copied()
                    .expect("type should be resolved before use");
                self.ctx.syntax_to_type.insert(*syntax_id, ty_id);
                for &(name, init) in *names {
                    self.declare(name, *syntax_id, ty_id);
                    if let Some(expr) = init {
                        self.visit_expr(expr);
                    }
                }
            }
            AstDecl::Port { syntax_id, name, ty, .. } => {
                self.resolve_type(ty.syntax_id, ty);
                if let Some(ty_id) = self.ctx.syntax_to_type.get(&ty.syntax_id)
                {
                    self.declare(*name, *syntax_id, *ty_id);
                }
            }
            AstDecl::Param { syntax_id, name, ty, default, .. } => {
                if let Some(ty) = ty {
                    self.resolve_type(ty.syntax_id, ty);
                    if let Some(ty_id) =
                        self.ctx.syntax_to_type.get(&ty.syntax_id)
                    {
                        self.declare(*name, *syntax_id, *ty_id);
                    }
                }
                if let Some(expr) = default {
                    self.visit_expr(expr);
                    // Constant folding: evaluate the default expression and,
                    // on success, register const_values
                    if let Some(v) = self.eval_constant_expr(expr) {
                        let _ = self.ctx.try_register_const_value(*name, v);
                    }
                }
            }
            AstDecl::LocalParam { syntax_id, name, ty, value, .. } => {
                if let Some(ty) = ty {
                    self.resolve_type(ty.syntax_id, ty);
                }
                self.visit_expr(value);
                if let Some(v) = self.eval_constant_expr(value) {
                    let _ = self.ctx.try_register_const_value(*name, v);
                }
                // LocalParam should also be registered as a symbol on the scope
                // (so later const folding can look it up). Use logic as a
                // placeholder type: localparam is most often int, and a type
                // mismatch does not affect const folding (which reads the
                // const_values table).
                let fallback_ty = self.ctx.type_pool.logic();
                self.declare(*name, *syntax_id, fallback_ty);
            }
            AstDecl::Assert { expr, .. } => self.visit_expr(expr),
            AstDecl::Assume { expr, .. } => self.visit_expr(expr),
            AstDecl::Cover { expr, .. } => self.visit_expr(expr),
            AstDecl::Restrict { expr, .. } => self.visit_expr(expr),
            AstDecl::AssertProperty { expr, .. } => self.visit_expr(expr),
            AstDecl::AssumeProperty { expr, .. } => self.visit_expr(expr),
            AstDecl::CoverProperty { expr, .. } => self.visit_expr(expr),
            AstDecl::Sequence { expr, .. } => {
                if let Some(e) = expr {
                    self.visit_expr(e);
                }
            }
            AstDecl::Property { expr, .. } => {
                if let Some(e) = expr {
                    self.visit_expr(e);
                }
            }
            AstDecl::Constraint { body, .. } => {
                for expr in *body {
                    self.visit_expr(expr);
                }
            }
            AstDecl::Let { expr, .. } => self.visit_expr(expr),
            AstDecl::Covergroup { items, .. } => {
                for item in *items {
                    self.visit_cover_item(item);
                }
            }
            AstDecl::GenerateFor { init, cond, step, items, .. } => {
                self.push_scope();
                self.visit_decl(init);
                self.visit_expr(cond);
                self.visit_stmt(step);
                for item in *items {
                    self.visit_gen_item(item);
                }
                self.pop_scope();
            }
            AstDecl::GenerateIf { cond, items, .. } => {
                self.visit_expr(cond);
                for item in *items {
                    self.visit_gen_item(item);
                }
            }
            AstDecl::GenerateCase { expr, items, .. } => {
                self.visit_expr(expr);
                for item in *items {
                    self.visit_gen_case_item(item);
                }
            }
            AstDecl::Instance {
                module,
                params,
                conns,
                syntax_id,
                span,
                ..
            } => {
                // Validate that the module name is among registered design units
                if !self.ctx.defined_design_units.contains_key(module) {
                    let err = SemaError::new(
                        *syntax_id,
                        SemaErrorKind::ModuleNotFound { name: *module },
                        *span,
                    );
                    self.ctx.errors.push(err);
                }
                // Validate that the number of port connections matches the
                // definition
                if let Some(module_ports) = self.ctx.module_ports.get(module) {
                    if conns.len() != module_ports.len() {
                        let err = SemaError::new(
                            *syntax_id,
                            SemaErrorKind::PortCountMismatch {
                                module: *module,
                                expected: module_ports.len(),
                                got: conns.len(),
                            },
                            *span,
                        );
                        self.ctx.errors.push(err);
                    }
                }
                // Instantiation: both parameter-override expressions and port
                // connection expressions need symbol lookup
                for param in *params {
                    self.visit_expr(param.expr);
                }
                for conn in *conns {
                    self.visit_expr(conn.expr);
                }
            }
            AstDecl::Bind { params, conns, .. } => {
                for param in *params {
                    self.visit_expr(param.expr);
                }
                for conn in *conns {
                    self.visit_expr(conn.expr);
                }
            }
            AstDecl::Import { syntax_id, pkg, target: _, span } => {
                // Validate that the imported package exists
                if !self.ctx.defined_design_units.contains_key(pkg) {
                    let err = SemaError::new(
                        *syntax_id,
                        SemaErrorKind::ModuleNotFound { name: *pkg },
                        *span,
                    );
                    self.ctx.errors.push(err);
                }
                // TODO: resolve the imported types and register them in the
                // current scope
            }
            _ => {}
        }
    }

    // ========================================================================
    // Ports / params
    // ========================================================================
    fn visit_port(&mut self, port: &AstPort<'a>) {
        self.resolve_type(port.ty.syntax_id, port.ty);
        if let Some(ty_id) = self.ctx.syntax_to_type.get(&port.ty.syntax_id) {
            self.declare(port.name, port.ty.syntax_id, *ty_id);
        }
    }

    fn visit_param(&mut self, param: &AstParam<'a>) {
        let (ty_id, def_syntax_id): (Option<TypeId>, Option<SyntaxId>) =
            if let Some(ty) = param.ty {
                self.resolve_type(ty.syntax_id, ty);
                (
                    self.ctx.syntax_to_type.get(&ty.syntax_id).copied(),
                    Some(ty.syntax_id),
                )
            } else {
                // No type parameter: use int as the default type
                // TODO: the SV spec requires inheriting the previous parameter's
                // type; this batch simplifies it to int
                (Some(self.ctx.type_pool.int()), None)
            };
        if let Some(ty_id) = ty_id {
            // declare on the scope stack (for lookup)
            if let Some(current) = self.scopes.last_mut() {
                let sid = def_syntax_id.unwrap_or(SyntaxId(0));
                current.insert(param.name, (sid, ty_id));
            }
            // Register the def mapping only when there is a valid syntax_id
            // (a param without a type has no definition site)
            if let Some(sid) = def_syntax_id {
                self.ctx.symbol_to_def_syntax.insert(param.name, sid);
                self.ctx.syntax_to_def_symbol.insert(sid, param.name);
            }
        }
        if let Some(expr) = &param.default {
            self.visit_expr(expr);
        }
    }

    // ========================================================================
    // Statements
    // ========================================================================

    /// Synthesis-mode check: if synthesis mode is active, report a
    /// NotSynthesizable error.
    fn check_synthesis(
        &mut self,
        syntax_id: SyntaxId,
        span: Span,
        construct: &str,
        note: &str,
    ) {
        if self.synthesis_mode {
            self.ctx.emit_error(
                syntax_id,
                span,
                SemaErrorKind::NotSynthesizable {
                    construct: construct.to_string(),
                    note: note.to_string(),
                },
            );
        }
    }

    pub fn visit_stmt(&mut self, stmt: &AstStmt<'a>) {
        match stmt {
            AstStmt::Begin { syntax_id, label, items, .. } => {
                // The block label is declared on the outer scope (visible
                // throughout the outer scope), then a new scope is pushed for
                // variables inside the block, etc.
                if let Some(lbl) = label {
                    let lbl_ty = self.ctx.type_pool.event();
                    self.declare(*lbl, *syntax_id, lbl_ty);
                }
                self.push_scope();
                for item in *items {
                    self.visit_stmt(item);
                }
                self.pop_scope();
            }
            AstStmt::Fork { syntax_id, label, items, span, join_type: _ } => {
                self.check_synthesis(
                    *syntax_id,
                    *span,
                    "fork",
                    "fork...join is not synthesizable; use combinational or sequential always blocks instead",
                );
                if let Some(lbl) = label {
                    let lbl_ty = self.ctx.type_pool.event();
                    self.declare(*lbl, *syntax_id, lbl_ty);
                }
                self.push_scope();
                for item in *items {
                    self.visit_stmt(item);
                }
                self.pop_scope();
            }
            AstStmt::Always { syntax_id, event, body, span } => {
                self.check_synthesis(
                    *syntax_id,
                    *span,
                    "always",
                    "plain `always` is not synthesizable; use `always_comb`, `always_ff`, or `always_latch` instead",
                );
                if let Some(event) = event {
                    self.visit_event(event);
                }
                self.visit_stmt(body);
            }
            AstStmt::Initial { syntax_id, body, span } => {
                self.check_synthesis(
                    *syntax_id,
                    *span,
                    "initial",
                    "initial blocks are simulation-only and cannot be synthesized to hardware",
                );
                self.visit_stmt(body);
            }
            AstStmt::Final { syntax_id, body, span } => {
                self.check_synthesis(
                    *syntax_id,
                    *span,
                    "final",
                    "final blocks are simulation-only and cannot be synthesized to hardware",
                );
                self.visit_stmt(body);
            }
            AstStmt::AlwaysComb { body, .. } => self.visit_stmt(body),
            AstStmt::AlwaysFf { event, body, .. } => {
                self.visit_event(event);
                self.visit_stmt(body);
            }
            AstStmt::AlwaysLatch { event, body, .. } => {
                if let Some(ev) = event {
                    self.visit_event(ev);
                }
                self.visit_stmt(body);
            }
            AstStmt::DelayControl { syntax_id, delay, body, span } => {
                self.check_synthesis(
                    *syntax_id,
                    *span,
                    "#delay",
                    "timing delays (#N) are simulation-only; remove delay controls for synthesis",
                );
                self.visit_expr(delay);
                self.visit_stmt(body);
            }
            AstStmt::ImmediateAssert {
                syntax_id,
                cond,
                then_branch,
                else_branch,
                span,
                ..
            } => {
                self.check_synthesis(
                    *syntax_id,
                    *span,
                    "assert",
                    "assertions are not synthesizable to hardware gates",
                );
                self.visit_expr(cond);
                if let Some(stmt) = then_branch {
                    self.visit_stmt(stmt);
                }
                if let Some(stmt) = else_branch {
                    self.visit_stmt(stmt);
                }
            }
            AstStmt::If { cond, then_block, else_block, .. } => {
                self.visit_expr(cond);
                self.visit_stmt(then_block);
                if let Some(stmt) = else_block {
                    self.visit_stmt(stmt);
                }
            }
            AstStmt::Case { syntax_id, expr, items, .. } => {
                self.visit_expr(expr);
                if let Some(expr_ty) =
                    self.ctx.syntax_to_type.get(&Self::expr_syntax_id(expr))
                {
                    self.ctx.syntax_to_type.insert(*syntax_id, *expr_ty);
                }
                for item in *items {
                    for pat in item.patterns {
                        self.visit_expr(pat);
                    }
                    self.visit_stmt(item.stmt);
                }
            }
            AstStmt::For { init, cond, step, body, .. } => {
                if let Some(stmt) = init {
                    self.visit_stmt(stmt);
                }
                if let Some(expr) = cond {
                    self.visit_expr(expr);
                }
                if let Some(stmt) = step {
                    self.visit_stmt(stmt);
                }
                self.visit_stmt(body);
            }
            AstStmt::While { cond, body, .. } => {
                self.visit_expr(cond);
                self.visit_stmt(body);
            }
            AstStmt::DoWhile { body, cond, .. } => {
                self.visit_stmt(body);
                self.visit_expr(cond);
            }
            AstStmt::Repeat { count, body, .. } => {
                self.visit_expr(count);
                self.visit_stmt(body);
            }
            AstStmt::Forever { syntax_id, body, span } => {
                self.check_synthesis(
                    *syntax_id,
                    *span,
                    "forever",
                    "`forever` loop without timing control is not synthesizable; use bounded loops with explicit termination",
                );
                self.visit_stmt(body);
            }
            AstStmt::Foreach { array, body, .. } => {
                self.visit_expr(array);
                self.visit_stmt(body);
            }
            AstStmt::Return { expr, .. } => {
                if let Some(e) = expr {
                    self.visit_expr(e);
                }
            }
            AstStmt::Disable { target, syntax_id, span } => {
                match target {
                    DisableTarget::Fork => {
                        self.check_synthesis(
                            *syntax_id,
                            *span,
                            "disable fork",
                            "`disable fork` is simulation-only and cannot be synthesized",
                        );
                    }
                    DisableTarget::Label(lbl) => {
                        // block label: same lookup path (not found → undeclared)
                        self.lookup(*lbl, *syntax_id, *span);
                    }
                    DisableTarget::Expr(expr) => {
                        self.visit_expr(expr);
                    }
                }
            }
            AstStmt::Assign { lhs, rhs, .. } => {
                self.visit_expr(lhs);
                self.visit_expr(rhs);
            }
            AstStmt::AssignOp { lhs, rhs, .. } => {
                self.visit_expr(lhs);
                self.visit_expr(rhs);
            }
            AstStmt::Deassign { lhs, syntax_id, span } => {
                self.check_synthesis(
                    *syntax_id,
                    *span,
                    "deassign",
                    "procedural `deassign` is not synthesizable",
                );
                self.visit_expr(lhs);
            }
            AstStmt::Force { lhs, rhs, syntax_id, span } => {
                self.check_synthesis(
                    *syntax_id,
                    *span,
                    "force",
                    "`force` statement is not synthesizable",
                );
                self.visit_expr(lhs);
                self.visit_expr(rhs);
            }
            AstStmt::Release { lhs, syntax_id, span } => {
                self.check_synthesis(
                    *syntax_id,
                    *span,
                    "release",
                    "`release` statement is not synthesizable",
                );
                self.visit_expr(lhs);
            }
            AstStmt::BlockingAssign { lhs, rhs, .. } => {
                self.visit_expr(lhs);
                self.visit_expr(rhs);
            }
            AstStmt::NonblockingAssign { lhs, rhs, .. } => {
                self.visit_expr(lhs);
                self.visit_expr(rhs);
            }
            AstStmt::EventControl { syntax_id, event, stmt, span } => {
                self.check_synthesis(
                    *syntax_id,
                    *span,
                    "@(event)",
                    "standalone event control `@(...)` is not synthesizable; use sensitivity lists in `always_ff`/`always_latch` instead",
                );
                self.visit_expr(event);
                self.visit_stmt(stmt);
            }
            AstStmt::Wait { syntax_id, cond, stmt, span } => {
                self.check_synthesis(
                    *syntax_id,
                    *span,
                    "wait",
                    "`wait` statement is not synthesizable; use level-sensitive always blocks instead",
                );
                self.visit_expr(cond);
                if let Some(s) = stmt {
                    self.visit_stmt(s);
                }
            }
            AstStmt::WaitOrder { syntax_id, events, span } => {
                self.check_synthesis(
                    *syntax_id,
                    *span,
                    "wait_order",
                    "`wait_order` is not synthesizable",
                );
                for event in *events {
                    self.visit_expr(event);
                }
            }
            AstStmt::Decl { decl, .. } => self.visit_decl(decl),
            AstStmt::ExprStmt { expr, .. } => self.visit_expr(expr),
            _ => {}
        }
    }

    // ========================================================================
    // Expressions
    // ========================================================================
    pub fn visit_expr(&mut self, expr: &AstExpr<'a>) {
        match expr {
            AstExpr::Cast { ty, expr, .. } => {
                self.resolve_type(ty.syntax_id, ty);
                self.visit_expr(expr);
            }
            AstExpr::UnaryOp { operand, .. } => self.visit_expr(operand),
            AstExpr::PostIncrement { operand, .. } => self.visit_expr(operand),
            AstExpr::BinaryOp { syntax_id, left, right, .. } => {
                self.visit_expr(left);
                self.visit_expr(right);
                if let Some(left_ty) =
                    self.ctx.syntax_to_type.get(&Self::expr_syntax_id(left))
                {
                    self.ctx.syntax_to_type.insert(*syntax_id, *left_ty);
                }
            }
            AstExpr::SeqDelay { left, delay, right, .. } => {
                self.visit_expr(left);
                self.visit_expr(delay);
                self.visit_expr(right);
            }
            AstExpr::Conditional {
                syntax_id,
                cond,
                then_expr,
                else_expr,
                ..
            } => {
                self.visit_expr(cond);
                self.visit_expr(then_expr);
                self.visit_expr(else_expr);
                if let Some(then_ty) = self
                    .ctx
                    .syntax_to_type
                    .get(&Self::expr_syntax_id(then_expr))
                {
                    self.ctx.syntax_to_type.insert(*syntax_id, *then_ty);
                }
            }
            AstExpr::MemberAccess { object, .. } => self.visit_expr(object),
            AstExpr::Index { array, index, .. } => {
                self.visit_expr(array);
                self.visit_expr(index);
            }
            AstExpr::Slice { array, left, right, .. } => {
                self.visit_expr(array);
                self.visit_expr(left);
                self.visit_expr(right);
            }
            AstExpr::PartSelect { array, msb, lsb, .. } => {
                self.visit_expr(array);
                self.visit_expr(msb);
                self.visit_expr(lsb);
            }
            AstExpr::Call { func, args, .. } => {
                self.visit_expr(func);
                for arg in *args {
                    self.visit_expr(arg);
                }
            }
            AstExpr::SystemCall { args, .. } => {
                for arg in *args {
                    self.visit_expr(arg);
                }
            }
            AstExpr::Concatenate { elems, .. } => {
                for elem in *elems {
                    self.visit_expr(elem);
                }
            }
            AstExpr::Replicate { count, expr, .. } => {
                self.visit_expr(count);
                self.visit_expr(expr);
            }
            AstExpr::Stream { slice, .. } => self.visit_expr(slice),
            AstExpr::Inside { expr, set, .. } => {
                self.visit_expr(expr);
                for item in *set {
                    self.visit_expr(item);
                }
            }
            AstExpr::Dist { expr, dist_list, .. } => {
                self.visit_expr(expr);
                for item in *dist_list {
                    self.visit_expr(item.expr);
                    self.visit_expr(item.weight);
                }
            }
            AstExpr::Matches { expr, pattern, .. } => {
                self.visit_expr(expr);
                self.visit_expr(pattern);
            }
            AstExpr::EventExpr { expr, .. } => self.visit_expr(expr),
            AstExpr::EventList { events, .. } => {
                for ev in *events {
                    self.visit_expr(ev.expr);
                }
            }
            AstExpr::EventWildcard { .. } => {
                // `@(*)` wildcard: no explicit event expression, leave empty
            }
            AstExpr::ArrayLiteral { elems, .. } => {
                for elem in *elems {
                    self.visit_expr(elem);
                }
            }
            AstExpr::StructLiteral { fields, .. } => {
                for field in *fields {
                    self.visit_expr(field.value);
                }
            }
            AstExpr::Range { range, .. } => {
                self.visit_expr(range.msb);
                self.visit_expr(range.lsb);
            }
            AstExpr::DistItem { value, weight, .. } => {
                self.visit_expr(value);
                if let Some(w) = weight {
                    self.visit_expr(w);
                }
            }
            AstExpr::LiteralInt { syntax_id, .. } => {
                // integer literal: register as int type so that
                // BinaryOp/Conditional etc. propagation via
                // expr_syntax_id(child) works for expressions
                // containing literals (previously `_ => {}` broke
                // type propagation)
                self.ctx
                    .syntax_to_type
                    .insert(*syntax_id, self.ctx.type_pool.int());
            }
            AstExpr::LiteralReal { syntax_id, .. } => {
                self.ctx
                    .syntax_to_type
                    .insert(*syntax_id, self.ctx.type_pool.real());
            }
            AstExpr::LiteralString { syntax_id, .. } => {
                self.ctx
                    .syntax_to_type
                    .insert(*syntax_id, self.ctx.type_pool.string());
            }
            AstExpr::LiteralTime { syntax_id, .. } => {
                self.ctx
                    .syntax_to_type
                    .insert(*syntax_id, self.ctx.type_pool.time());
            }
            AstExpr::HierarchicalPath { .. } => {
                // TODO: hierarchical path resolution — deferred, noted
            }
            AstExpr::Identifier { syntax_id: ident_sid, name, span } => {
                let ty = self.lookup(*name, *ident_sid, *span);
                self.ctx.syntax_to_type.insert(*ident_sid, ty);
            }
        }
    }

    // ========================================================================
    // Events
    // ========================================================================
    fn visit_event(&mut self, event: &AstEvent<'a>) {
        self.visit_expr(event.expr);
    }

    // ========================================================================
    // Module / interface / program items
    // ========================================================================
    fn visit_module_item(&mut self, item: &AstModuleItem<'a>) {
        match item {
            AstModuleItem::Decl(_, decl, _) => self.visit_decl(decl),
            AstModuleItem::Stmt(_, stmt, _) => self.visit_stmt(stmt),
            AstModuleItem::Generate(_, r#gen, _) => self.visit_decl(r#gen),
            AstModuleItem::Clocking { items, .. } => {
                for item in *items {
                    self.visit_clocking_item(item);
                }
            }
            _ => {}
        }
    }

    fn visit_interface_item(&mut self, item: &AstInterfaceItem<'a>) {
        match item {
            AstInterfaceItem::Decl(_, decl, _) => self.visit_decl(decl),
            AstInterfaceItem::Stmt(_, stmt, _) => self.visit_stmt(stmt),
            AstInterfaceItem::Modport { ports, .. } => {
                for port in *ports {
                    if let Some(expr) = &port.expr {
                        self.visit_expr(expr);
                    }
                }
            }
            AstInterfaceItem::Clocking { items, .. } => {
                for item in *items {
                    self.visit_clocking_item(item);
                }
            }
        }
    }

    fn visit_program_item(&mut self, item: &AstProgramItem<'a>) {
        match item {
            AstProgramItem::Decl(_, decl, _) => self.visit_decl(decl),
            AstProgramItem::Stmt(_, stmt, _) => self.visit_stmt(stmt),
            _ => {}
        }
    }

    fn visit_package_item(&mut self, item: &AstPackageItem<'a>) {
        match item {
            AstPackageItem::Decl(_, decl, _) => self.visit_decl(decl),
            _ => {}
        }
    }

    fn visit_class_item(&mut self, item: &AstClassItem<'a>) {
        match item {
            AstClassItem::Decl(_, decl, _) => self.visit_decl(decl),
            AstClassItem::Method(_, decl, _) => self.visit_decl(decl),
            AstClassItem::Constraint(_, decl, _) => self.visit_decl(decl),
        }
    }

    // ========================================================================
    // Clocking items
    // ========================================================================
    fn visit_clocking_item(&mut self, item: &AstClockingItem<'a>) {
        match item {
            AstClockingItem::Default { input_skew, output_skew, .. } => {
                if let Some(e) = input_skew {
                    self.visit_expr(e);
                }
                if let Some(e) = output_skew {
                    self.visit_expr(e);
                }
            }
            AstClockingItem::Input { skew, default_value, .. } => {
                if let Some(e) = skew {
                    self.visit_expr(e);
                }
                if let Some(e) = default_value {
                    self.visit_expr(e);
                }
            }
            AstClockingItem::Output { skew, default_value, .. } => {
                if let Some(e) = skew {
                    self.visit_expr(e);
                }
                if let Some(e) = default_value {
                    self.visit_expr(e);
                }
            }
            _ => {}
        }
    }

    // ========================================================================
    // Coverage items
    // ========================================================================
    fn visit_cover_item(&mut self, item: &AstCoverItem<'a>) {
        match item {
            AstCoverItem::Coverpoint { expr, .. } => self.visit_expr(expr),
            AstCoverItem::Cross { .. } => {}
        }
    }

    // ========================================================================
    // Generate items
    // ========================================================================
    fn visit_gen_item(&mut self, item: &AstGenItem<'a>) {
        match item {
            AstGenItem::Decl(_, decl, _) => self.visit_decl(decl),
            AstGenItem::Stmt(_, stmt, _) => self.visit_stmt(stmt),
            AstGenItem::Generate(_, r#gen, _) => self.visit_decl(r#gen),
            AstGenItem::If { cond, then_items, else_items, .. } => {
                self.visit_expr(cond);
                for item in *then_items {
                    self.visit_gen_item(item);
                }
                if let Some(items) = else_items {
                    for item in *items {
                        self.visit_gen_item(item);
                    }
                }
            }
            AstGenItem::For { init, cond, step, body, .. } => {
                self.visit_gen_for_init(init);
                self.visit_expr(cond);
                self.visit_stmt(step);
                for item in *body {
                    self.visit_gen_item(item);
                }
            }
        }
    }

    fn visit_gen_case_item(&mut self, item: &AstGenCaseItem<'a>) {
        for pat in item.patterns {
            self.visit_expr(pat);
        }
        for it in item.items {
            self.visit_gen_item(it);
        }
    }

    /// `genvar i = init;` style loop initializer. The refactored AST stores
    /// this as a dedicated `AstGenForInit` (type + name + init expr) rather
    /// than a full `AstDecl`, so resolve the type, declare the loop variable
    /// and visit the initializer here.
    fn visit_gen_for_init(&mut self, init: &AstGenForInit<'a>) {
        self.resolve_type(init.var_type.syntax_id, init.var_type);
        if let Some(ty_id) =
            self.ctx.syntax_to_type.get(&init.var_type.syntax_id)
        {
            self.declare(init.name, init.var_type.syntax_id, *ty_id);
        }
        self.visit_expr(init.init);
    }

    // ========================================================================
    // Type resolution
    // ========================================================================
    fn resolve_type(&mut self, syntax_id: SyntaxId, ty: &AstType<'a>) {
        let mut resolver = TypeResolver::new(
            self.ctx.type_pool,
            &mut self.ctx.errors,
            &self.ctx.typedefs,
            &self.ctx.const_values,
        );
        let id = resolver.resolve_type(ty);
        self.ctx.syntax_to_type.insert(syntax_id, id);
    }

    /// Evaluate constant expressions (for localparam/parameter folding).
    /// Internally constructs a temporary TypeResolver to reuse the
    /// eval_constant_expression logic, but TypeResolver's type_pool and
    /// errors are mut-borrowed — here we pass dummy references
    /// (eval_constant_expression only reads const_values; no other
    /// fields are needed). To avoid borrow conflicts, uses a static
    /// method.
    fn eval_constant_expr(&self, expr: &AstExpr<'a>) -> Option<u64> {
        // directly reuse the resolver's eval logic: TypeResolver's
        // eval_constant_expression only accesses &self.const_values,
        // type_pool/errors are unused. To avoid conflicting mut
        // borrows on ctx, use the standalone fn eval_const_expr_fallback.
        eval_constant_fallback(expr, &self.ctx.const_values)
    }

    /// Best-effort extraction of the `syntax_id` carried by an `AstExpr`
    /// variant. The refactored AST stores `syntax_id` inside each enum
    /// variant (there is no wrapper field), so a child expression no longer
    /// exposes `syntax_id` directly. This is used only to look up a child
    /// expression's resolved type after visiting it (e.g. propagating the
    /// left operand's type to a `BinaryOp`).
    fn expr_syntax_id(expr: &AstExpr) -> SyntaxId {
        match expr {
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

/// Constant expression evaluation (localparam/parameter folding).
/// Semantically consistent with TypeResolver::eval_constant_expression
/// in resolver.rs. This is a standalone entry point on the visitor side,
/// avoiding borrow conflicts on ctx.type_pool / ctx.errors.
fn eval_constant_fallback(
    expr: &AstExpr<'_>,
    values: &FxHashMap<SymbolId, u64>,
) -> Option<u64> {
    match expr {
        AstExpr::LiteralInt { value, .. } => value.parse::<u64>().ok(),
        AstExpr::Identifier { name, .. } => values.get(name).copied(),
        AstExpr::UnaryOp { op, operand, .. } => {
            let v = eval_constant_fallback(operand, values)?;
            match op {
                crate::ast::expr::UnaryOp::Minus => Some(v.wrapping_neg()),
                crate::ast::expr::UnaryOp::Plus => Some(v),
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
            let l = eval_constant_fallback(left, values)?;
            let r = eval_constant_fallback(right, values)?;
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
            let c = eval_constant_fallback(cond, values)?;
            if c != 0 {
                eval_constant_fallback(then_expr, values)
            } else {
                eval_constant_fallback(else_expr, values)
            }
        }
        _ => None,
    }
}
