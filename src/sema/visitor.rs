//! Sema Visitor：遍历 AST，填充类型信息

use crate::ast::*;
use crate::base::type_pool::TypePool;
use crate::sema::error::SemaErrorCollector;
use crate::sema::resolver::TypeResolver;
use std::collections::HashMap;

/// Sema Visitor — 遍历 AST 并填充所有类型节点的 type_id
pub struct SemaVisitor<'a> {
    type_pool: &'a mut TypePool<'a>,
    errors: &'a mut SemaErrorCollector,
    scopes: Vec<HashMap<SymbolId, TypeId>>,
}

impl<'a> SemaVisitor<'a> {
    pub fn new(
        type_pool: &'a mut TypePool<'a>,
        errors: &'a mut SemaErrorCollector,
    ) -> Self {
        let mut scopes = Vec::new();
        scopes.push(HashMap::new());
        SemaVisitor { type_pool, errors, scopes }
    }

    // ========================================================================
    // 作用域管理
    // ========================================================================

    fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    fn declare(&mut self, name: SymbolId, ty: TypeId) {
        if let Some(current) = self.scopes.last_mut() {
            current.insert(name, ty);
        }
    }

    fn lookup(&mut self, name: SymbolId, span: Span) -> TypeId {
        // 从内到外逐层查找
        for scope in self.scopes.iter().rev() {
            if let Some(&ty) = scope.get(&name) {
                return ty;
            }
        }
        // 找不到，报错
        self.errors.emit(SemaError::new(
            SemaErrorKind::UndeclaredIdent { name },
            span,
        ));
        self.type_pool.error()
    }

    // ========================================================================
    // 入口
    // ========================================================================

    pub fn visit_ast(&mut self, nodes: &mut [AstNode<'a>]) {
        for node in nodes {
            self.visit_node(node);
        }
    }

    pub fn visit_node(&mut self, node: &mut AstNode<'a>) {
        match node {
            AstNode::Decl(decl, _) => self.visit_decl(decl),
            AstNode::Stmt(stmt, _) => self.visit_stmt(stmt),
            AstNode::Expr(expr, _) => self.visit_expr(expr),
        }
    }

    // ========================================================================
    // 声明
    // ========================================================================

    pub fn visit_decl(&mut self, decl: &mut AstDecl<'a>) {
        match decl {
            AstDecl::Module { ports, items, .. } => {
                self.push_scope();
                for port in ports.iter_mut() {
                    // visit_port 里会 declare
                    self.visit_port(port);
                }
                for item in items.iter_mut() {
                    self.visit_module_item(item);
                }
                self.pop_scope();
            }
            AstDecl::Interface { ports, items, .. } => {
                for port in ports.iter_mut() {
                    self.visit_port(port);
                }
                for item in items.iter_mut() {
                    self.visit_interface_item(item);
                }
            }
            AstDecl::Program { ports, items, .. } => {
                for port in ports.iter_mut() {
                    self.visit_port(port);
                }
                for item in items.iter_mut() {
                    self.visit_program_item(item);
                }
            }
            AstDecl::Package { items, .. } => {
                for item in items.iter_mut() {
                    self.visit_package_item(item);
                }
            }
            AstDecl::Class { params, items, .. } => {
                self.push_scope();
                for param in params.iter_mut() {
                    self.visit_param(param);
                }
                for item in items.iter_mut() {
                    self.visit_class_item(item);
                }
                self.pop_scope();
            }
            AstDecl::Function { return_ty, params, stmts, .. } => {
                self.push_scope();
                self.resolve_type_mut(return_ty);
                for param in params.iter_mut() {
                    // visit_param 里会 declare
                    self.visit_param(param);
                }
                for stmt in stmts.iter_mut() {
                    self.visit_stmt(stmt);
                }
                self.pop_scope();
            }
            AstDecl::Task { params, stmts, .. } => {
                self.push_scope();
                for param in params.iter_mut() {
                    self.visit_param(param);
                }
                for stmt in stmts.iter_mut() {
                    self.visit_stmt(stmt);
                }
                self.pop_scope();
            }
            AstDecl::Typedef { ty, .. } => {
                self.resolve_type_mut(ty);
            }
            AstDecl::StructDef { fields, .. } => {
                for field in fields.iter_mut() {
                    self.resolve_type_mut(field.ty);
                }
            }
            AstDecl::UnionDef { fields, .. } => {
                for field in fields.iter_mut() {
                    self.resolve_type_mut(field.ty);
                }
            }
            AstDecl::EnumDef { base_ty, values, .. } => {
                if let Some(ty) = base_ty {
                    self.resolve_type_mut(ty);
                }
                for value in values.iter_mut() {
                    if let Some(expr) = &mut value.value {
                        self.visit_expr(expr);
                    }
                }
            }
            AstDecl::Var { names, ty, .. } => {
                self.resolve_type_mut(ty);
                let ty_id = ty.type_id.expect("Type should be resolved");
                for (name, init) in names.iter_mut() {
                    self.declare(*name, ty_id);
                    if let Some(expr) = init {
                        self.visit_expr(expr);
                    }
                }
            }
            AstDecl::Port { ty, .. } => {
                self.resolve_type_mut(ty);
            }
            AstDecl::Param { ty, default, .. } => {
                if let Some(ty) = ty {
                    self.resolve_type_mut(ty);
                }
                if let Some(expr) = default {
                    self.visit_expr(expr);
                }
            }
            AstDecl::LocalParam { ty, value, .. } => {
                if let Some(ty) = ty {
                    self.resolve_type_mut(ty);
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
                for expr in body.iter_mut() {
                    self.visit_expr(expr);
                }
            }
            AstDecl::Let { expr, .. } => self.visit_expr(expr),
            AstDecl::Covergroup { items, .. } => {
                for item in items.iter_mut() {
                    self.visit_cover_item(item);
                }
            }
            AstDecl::GenerateFor { init, cond, step, items, .. } => {
                self.push_scope();
                self.visit_decl(init);
                self.visit_expr(cond);
                self.visit_stmt(step);
                for item in items.iter_mut() {
                    self.visit_gen_item(item);
                }
                self.pop_scope();
            }
            AstDecl::GenerateIf { cond, items, .. } => {
                self.visit_expr(cond);
                for item in items.iter_mut() {
                    self.visit_gen_item(item);
                }
            }
            AstDecl::GenerateFor { init, cond, step, items, .. } => {
                self.visit_decl(init);
                self.visit_expr(cond);
                self.visit_stmt(step);
                for item in items.iter_mut() {
                    self.visit_gen_item(item);
                }
            }
            AstDecl::GenerateCase { expr, items, .. } => {
                self.visit_expr(expr);
                for item in items.iter_mut() {
                    self.visit_gen_case_item(item);
                }
            }
            _ => {} // 其他声明暂不处理
        }
    }

    // ========================================================================
    // 端口 / 参数
    // ========================================================================

    fn visit_port(&mut self, port: &mut AstPort<'a>) {
        self.resolve_type_mut(port.ty);
        if let Some(ty_id) = port.ty.type_id {
            self.declare(port.name, ty_id);
        }
    }

    fn visit_param(&mut self, param: &mut AstParam<'a>) {
        if let Some(ty) = &mut param.ty {
            self.resolve_type_mut(ty);
            if let Some(ty_id) = ty.type_id {
                self.declare(param.name, ty_id);
            }
        }
        if let Some(expr) = &mut param.default {
            self.visit_expr(expr);
        }
    }

    // ========================================================================
    // 语句
    // ========================================================================

    pub fn visit_stmt(&mut self, stmt: &mut AstStmt<'a>) {
        match stmt {
            AstStmt::Begin { items, .. } => {
                for item in items.iter_mut() {
                    self.visit_stmt(item);
                }
            }
            AstStmt::Fork { items, .. } => {
                for item in items.iter_mut() {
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
            AstStmt::Case { expr, items, .. } => {
                self.visit_expr(expr);
                for item in items.iter_mut() {
                    for pat in item.patterns.iter_mut() {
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
                for event in events.iter_mut() {
                    self.visit_expr(event);
                }
            }
            AstStmt::Decl { decl, .. } => self.visit_decl(decl),
            AstStmt::ExprStmt { expr, .. } => self.visit_expr(expr),
            _ => {} // 空语句等
        }
    }

    // ========================================================================
    // 表达式
    // ========================================================================

    pub fn visit_expr(&mut self, expr: &mut AstExpr<'a>) {
        match expr {
            AstExpr::Cast { ty, expr, .. } => {
                self.resolve_type_mut(ty);
                self.visit_expr(expr);
            }
            AstExpr::UnaryOp { operand, .. } => self.visit_expr(operand),
            AstExpr::PostIncrement { operand, .. } => self.visit_expr(operand),
            AstExpr::BinaryOp { left, right, .. } => {
                self.visit_expr(left);
                self.visit_expr(right);
            }
            AstExpr::SeqDelay { left, delay, right, .. } => {
                self.visit_expr(left);
                self.visit_expr(delay);
                self.visit_expr(right);
            }
            AstExpr::Conditional { cond, then_expr, else_expr, .. } => {
                self.visit_expr(cond);
                self.visit_expr(then_expr);
                self.visit_expr(else_expr);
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
                for arg in args.iter_mut() {
                    self.visit_expr(arg);
                }
            }
            AstExpr::SystemCall { args, .. } => {
                for arg in args.iter_mut() {
                    self.visit_expr(arg);
                }
            }
            AstExpr::Concatenate { elems, .. } => {
                for elem in elems.iter_mut() {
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
                for item in set.iter_mut() {
                    self.visit_expr(item);
                }
            }
            AstExpr::Dist { expr, dist_list, .. } => {
                self.visit_expr(expr);
                for item in dist_list.iter_mut() {
                    self.visit_expr(item.expr);
                    if let Some(w) = &mut item.weight {
                        self.visit_expr(w);
                    }
                }
            }
            AstExpr::Matches { expr, pattern, .. } => {
                self.visit_expr(expr);
                self.visit_expr(pattern);
            }
            AstExpr::EventExpr { expr, .. } => self.visit_expr(expr),
            AstExpr::ArrayLiteral { elems, .. } => {
                for elem in elems.iter_mut() {
                    self.visit_expr(elem);
                }
            }
            AstExpr::StructLiteral { fields, .. } => {
                for field in fields.iter_mut() {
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
            AstExpr::Identifier { name, span } => {
                let ty = self.lookup(*name, *span);
                // 如果需要把 type_id 填回 AstExpr 的某个字段，可以在这里做
                // 目前 AstExpr::Identifier 没有 type_id 字段，所以只做名称解析+报错即可
                let _ = ty; // 暂时不消费，后续 VHIR builder 会从作用域查
            }
            _ => {} // LiteralInt, LiteralReal, LiteralString 等，无需处理
        }
    }

    // ========================================================================
    // 事件
    // ========================================================================

    fn visit_event(&mut self, event: &mut AstEvent<'a>) {
        self.visit_expr(event.expr);
    }

    // ========================================================================
    // 模块/接口/程序项
    // ========================================================================

    fn visit_module_item(&mut self, item: &mut AstModuleItem<'a>) {
        match item {
            AstModuleItem::Decl(decl, _) => self.visit_decl(decl),
            AstModuleItem::Stmt(stmt, _) => self.visit_stmt(stmt),
            AstModuleItem::Generate(r#gen, _) => self.visit_decl(r#gen),
            AstModuleItem::Clocking { items, .. } => {
                for item in items.iter_mut() {
                    self.visit_clocking_item(item);
                }
            }
            _ => {}
        }
    }

    fn visit_interface_item(&mut self, item: &mut AstInterfaceItem<'a>) {
        match item {
            AstInterfaceItem::Decl(decl, _) => self.visit_decl(decl),
            AstInterfaceItem::Stmt(stmt, _) => self.visit_stmt(stmt),
            AstInterfaceItem::Modport { ports, .. } => {
                for port in ports.iter_mut() {
                    if let Some(expr) = &mut port.expr {
                        self.visit_expr(expr);
                    }
                }
            }
            AstInterfaceItem::Clocking { items, .. } => {
                for item in items.iter_mut() {
                    self.visit_clocking_item(item);
                }
            }
        }
    }

    fn visit_program_item(&mut self, item: &mut AstProgramItem<'a>) {
        match item {
            AstProgramItem::Decl(decl, _) => self.visit_decl(decl),
            AstProgramItem::Stmt(stmt, _) => self.visit_stmt(stmt),
            _ => {}
        }
    }

    fn visit_package_item(&mut self, item: &mut AstPackageItem<'a>) {
        match item {
            AstPackageItem::Decl(decl, _) => self.visit_decl(decl),
            _ => {}
        }
    }

    fn visit_class_item(&mut self, item: &mut AstClassItem<'a>) {
        match item {
            AstClassItem::Decl(decl, _) => self.visit_decl(decl),
            AstClassItem::Method(decl, _) => self.visit_decl(decl),
            AstClassItem::Constraint(decl, _) => self.visit_decl(decl),
        }
    }

    // ========================================================================
    // Clocking 项
    // ========================================================================

    fn visit_clocking_item(&mut self, item: &mut AstClockingItem<'a>) {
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
    // 覆盖率项
    // ========================================================================

    fn visit_cover_item(&mut self, item: &mut AstCoverItem<'a>) {
        match item {
            AstCoverItem::Coverpoint { expr, .. } => self.visit_expr(expr),
            AstCoverItem::Cross { .. } => {}
        }
    }

    // ========================================================================
    // Generate 项
    // ========================================================================

    fn visit_gen_item(&mut self, item: &mut AstGenItem<'a>) {
        match item {
            AstGenItem::Decl(decl, _) => self.visit_decl(decl),
            AstGenItem::Stmt(stmt, _) => self.visit_stmt(stmt),
            AstGenItem::Generate(r#gen, _) => self.visit_decl(r#gen),
            AstGenItem::If { cond, then_items, else_items, .. } => {
                self.visit_expr(cond);
                for item in then_items.iter_mut() {
                    self.visit_gen_item(item);
                }
                if let Some(items) = else_items {
                    for item in items.iter_mut() {
                        self.visit_gen_item(item);
                    }
                }
            }
            AstGenItem::For { init, cond, step, body, .. } => {
                // init 是 AstGenForInit
                self.resolve_type_mut(init.var_type);
                self.visit_expr(init.init);
                self.visit_expr(cond);
                self.visit_stmt(step);
                for item in body.iter_mut() {
                    self.visit_gen_item(item);
                }
            }
        }
    }

    fn visit_gen_case_item(&mut self, item: &mut AstGenCaseItem<'a>) {
        for pat in item.patterns.iter_mut() {
            self.visit_expr(pat);
        }
        for item in item.items.iter_mut() {
            self.visit_gen_item(item);
        }
    }

    // ========================================================================
    // 类型解析核心
    // ========================================================================

    /// 解析类型并填充 type_id（对 &mut AstType）
    fn resolve_type_mut(&mut self, ty: &mut AstType<'a>) {
        let id = TypeResolver::resolve(self.type_pool, self.errors, ty);
        ty.type_id = Some(id);
    }
}
