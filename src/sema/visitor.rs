//! Sema Visitor: traverse the AST and populate semantic info.
//!
//! While traversing the AST the visitor:
//! 1. Resolves every type (via TypeResolver) and stores the resulting
//!    `type_id` in `SemaContext::syntax_to_type`.
//! 2. Maintains a scope stack to declare / look up symbols.
//! 3. Persists all semantic info into the SemaContext maps
//!    (`syntax_to_type` / `symbol_to_def_syntax` / `references`).
//!    After the traversal the VHIR Builder queries these maps by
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
use std::collections::HashMap;

// 双生命周期：
// - `'a`：SemaContext 内部的 arena / pool 借用，也是 AST 的生命周期。
// - `'ctx`：visitor 对 SemaContext 的可变借用，独立于 `'a`。
//
// 拆分目的：visitor drop 后 `'ctx` 立即结束，driver 即可访问
// `sema_ctx.errors` / 重新借用 sema_ctx 给 VHIRBuilder；否则 `'a`（被
// `units: AstNode<'a>` 持有）会把 visitor 的 &mut 锁住到 units 释放。
pub struct SemaVisitor<'a, 'ctx> {
    ctx: &'ctx mut SemaContext<'a>,
    scopes: Vec<HashMap<SymbolId, (SyntaxId, TypeId)>>,
}

impl<'a, 'ctx> SemaVisitor<'a, 'ctx> {
    pub fn new(ctx: &'ctx mut SemaContext<'a>) -> Self {
        let mut scopes = Vec::new();
        scopes.push(HashMap::new());
        SemaVisitor { ctx, scopes }
    }

    // ========================================================================
    // Scope management
    // ========================================================================
    fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    fn declare(&mut self, name: SymbolId, def_syntax_id: SyntaxId, ty: TypeId) {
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
            AstDecl::Module { ports, items, .. } => {
                self.push_scope();
                for port in *ports {
                    self.visit_port(port);
                }
                for item in *items {
                    self.visit_module_item(item);
                }
                self.pop_scope();
            }
            AstDecl::Interface { ports, items, .. } => {
                for port in *ports {
                    self.visit_port(port);
                }
                for item in *items {
                    self.visit_interface_item(item);
                }
            }
            AstDecl::Program { ports, items, .. } => {
                for port in *ports {
                    self.visit_port(port);
                }
                for item in *items {
                    self.visit_program_item(item);
                }
            }
            AstDecl::Package { items, .. } => {
                for item in *items {
                    self.visit_package_item(item);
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
                syntax_id, return_ty, params, stmts, ..
            } => {
                self.push_scope();
                self.resolve_type(return_ty.syntax_id, return_ty);
                if let Some(ret_ty_id) =
                    self.ctx.syntax_to_type.get(&return_ty.syntax_id)
                {
                    self.ctx.syntax_to_type.insert(*syntax_id, *ret_ty_id);
                }
                for param in *params {
                    self.visit_param(param);
                }
                for stmt in *stmts {
                    self.visit_stmt(stmt);
                }
                self.pop_scope();
            }
            AstDecl::Task { params, stmts, .. } => {
                self.push_scope();
                for param in *params {
                    self.visit_param(param);
                }
                for stmt in *stmts {
                    self.visit_stmt(stmt);
                }
                self.pop_scope();
            }
            AstDecl::Typedef { syntax_id, ty, .. } => {
                self.resolve_type(ty.syntax_id, ty);
                if let Some(ty_id) = self.ctx.syntax_to_type.get(&ty.syntax_id)
                {
                    self.ctx.syntax_to_type.insert(*syntax_id, *ty_id);
                }
            }
            AstDecl::StructDef { fields, .. } => {
                for field in *fields {
                    self.resolve_type(field.ty.syntax_id, field.ty);
                }
            }
            AstDecl::UnionDef { fields, .. } => {
                for field in *fields {
                    self.resolve_type(field.ty.syntax_id, field.ty);
                }
            }
            AstDecl::EnumDef { base_ty, values, .. } => {
                if let Some(ty) = base_ty {
                    self.resolve_type(ty.syntax_id, ty);
                }
                for value in *values {
                    if let Some(expr) = &value.value {
                        self.visit_expr(expr);
                    }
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
                }
            }
            AstDecl::LocalParam { ty, value, .. } => {
                if let Some(ty) = ty {
                    self.resolve_type(ty.syntax_id, ty);
                }
                self.visit_expr(value);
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
                // 无类型参数：用 int 作为默认类型
                // TODO: SV 规范要求继承前一个参数的类型，本批简化为 int
                (Some(self.ctx.type_pool.int()), None)
            };
        if let Some(ty_id) = ty_id {
            // declare 到作用域栈（lookup 用）
            if let Some(current) = self.scopes.last_mut() {
                let sid = def_syntax_id.unwrap_or(SyntaxId(0));
                current.insert(param.name, (sid, ty_id));
            }
            // 仅在有有效 syntax_id 时登记 def 映射（无类型参数无定义点）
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
    pub fn visit_stmt(&mut self, stmt: &AstStmt<'a>) {
        match stmt {
            AstStmt::Begin { items, .. } => {
                for item in *items {
                    self.visit_stmt(item);
                }
            }
            AstStmt::Fork { items, .. } => {
                for item in *items {
                    self.visit_stmt(item);
                }
            }
            AstStmt::Always { event, body, .. } => {
                self.visit_event(event);
                self.visit_stmt(body);
            }
            AstStmt::Initial { body, .. } => self.visit_stmt(body),
            AstStmt::Final { body, .. } => self.visit_stmt(body),
            AstStmt::AlwaysComb { body, .. } => self.visit_stmt(body),
            AstStmt::AlwaysFf { event, body, .. } => {
                self.visit_event(event);
                self.visit_stmt(body);
            }
            AstStmt::AlwaysLatch { body, .. } => self.visit_stmt(body),
            AstStmt::DelayControl { delay, body, .. } => {
                self.visit_expr(delay);
                self.visit_stmt(body);
            }
            AstStmt::ImmediateAssert {
                cond, then_branch, else_branch, ..
            } => {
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
            AstStmt::Forever { body, .. } => self.visit_stmt(body),
            AstStmt::Foreach { array, body, .. } => {
                self.visit_expr(array);
                self.visit_stmt(body);
            }
            AstStmt::Return { expr, .. } => {
                if let Some(e) = expr {
                    self.visit_expr(e);
                }
            }
            AstStmt::Disable { target, .. } => {
                if let DisableTarget::Expr(expr) = target {
                    self.visit_expr(expr);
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
            AstStmt::Deassign { lhs, .. } => self.visit_expr(lhs),
            AstStmt::Force { lhs, rhs, .. } => {
                self.visit_expr(lhs);
                self.visit_expr(rhs);
            }
            AstStmt::Release { lhs, .. } => self.visit_expr(lhs),
            AstStmt::BlockingAssign { lhs, rhs, .. } => {
                self.visit_expr(lhs);
                self.visit_expr(rhs);
            }
            AstStmt::NonblockingAssign { lhs, rhs, .. } => {
                self.visit_expr(lhs);
                self.visit_expr(rhs);
            }
            AstStmt::EventControl { event, stmt, .. } => {
                self.visit_expr(event);
                self.visit_stmt(stmt);
            }
            AstStmt::Wait { cond, stmt, .. } => {
                self.visit_expr(cond);
                if let Some(s) = stmt {
                    self.visit_stmt(s);
                }
            }
            AstStmt::WaitOrder { events, .. } => {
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
                // 整数字面量：登记为 int 类型，使 BinaryOp/Conditional
                // 等靠 expr_syntax_id(child) 传播类型的逻辑对含字面量
                // 表达式生效（之前落入 `_ => {}` 导致类型传播失效）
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
                // TODO: hierarchical path resolution — 本批不实现，记缺口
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
        let mut resolver =
            TypeResolver::new(self.ctx.type_pool, &mut self.ctx.errors);
        let id = resolver.resolve_type(ty);
        self.ctx.syntax_to_type.insert(syntax_id, id);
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
            | AstExpr::ArrayLiteral { syntax_id, .. }
            | AstExpr::StructLiteral { syntax_id, .. }
            | AstExpr::Range { syntax_id, .. }
            | AstExpr::DistItem { syntax_id, .. } => *syntax_id,
        }
    }
}
