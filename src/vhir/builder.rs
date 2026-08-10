//! VHIR 构建器
//!
//! 从 AST + SemaContext 注解池构建 Sea of Nodes 风格的 VHIR。
//!
//! 设计要点：
//! - 类型不再从 `AstType::type_id`（已删除）读取，而是通过
//!   `SemaContext::type_of(syntax_id)` 查语义注解池；未覆盖的节点
//!   fallback 到 `type_pool.int()`，不阻塞通路（后续 sema 增强 TODO）。
//! - 节点无 NodeId 字段，所有结构/控制关系走 IRPool 的全局边池：
//!   `data_in` 放操作数与结构子节点，`control_in` 放控制流后继
//!   （过程体、Block 子语句、Fork 分支等）。
//! - 时间节点：Process / Delay / EventControl / Wait / Fork / Join 一等公民，
//!   保留 event-driven 语义，为后续 MIR JIT 与 LIR C++ 翻译打基础。
//! - VHIR 不做优化（gcc generic 角色），仅做 1:1 语义落地 + 必要去糖
//!   （如 `a += b` → `a = a + b`）。

use crate::ast::{
    AstType, IntegerBase,
    decl::{
        AstCoverItem, AstDecl, AstModuleItem, AstPort, AstPortConnection,
        PortDirection as AstPortDirection,
    },
    expr::{AstEvent, AstExpr, EdgeKind as AstEdgeKind, EventKind},
    node::{AstNode, AstNodeKind},
    stmt::{AstStmt, JoinType},
};
use crate::base::{SymbolId, TypeId};
use crate::sema::SemaContext;
use crate::vhir::node::*;
use crate::vhir::pool::IRPool;

pub struct VHIRBuilder<'b, 'a> {
    pool: &'b mut IRPool,
    ctx: &'b SemaContext<'a>,
}

impl<'b, 'a> VHIRBuilder<'b, 'a> {
    pub fn new(pool: &'b mut IRPool, ctx: &'b SemaContext<'a>) -> Self {
        VHIRBuilder { pool, ctx }
    }

    // ========================================================================
    // 类型查询（吃注解池，替代失效的 ty.type_id）
    // ========================================================================

    /// 从 AstType 查 TypeId（必须已由 sema 解析）。
    /// 未命中时 fallback 到 int，并记录 TODO（sema 覆盖率问题）。
    fn ty_of(&self, ty: &AstType) -> TypeId {
        self.ctx
            .type_of(ty.syntax_id)
            .unwrap_or_else(|| self.ctx.type_pool.int())
    }

    /// 从 AstExpr 查 TypeId。
    fn expr_ty(&self, expr: &AstExpr) -> TypeId {
        self.ctx
            .type_of(expr.syntax_id())
            .unwrap_or_else(|| self.ctx.type_pool.int())
    }

    /// 判断类型是否 reg-like（procedurally assigned）。
    /// v1 用 Reg/Logic 近似；精确分类留待 sema 增强。
    fn is_reg_type(&self, ty: TypeId) -> bool {
        matches!(
            self.ctx.type_pool.get_type(ty),
            crate::base::type_pool::SvType::Reg(_)
                | crate::base::type_pool::SvType::Logic(_)
        )
    }

    // ========================================================================
    // 公共入口
    // ========================================================================

    /// 构建一个顶层声明（Module/Interface/...）。返回其 NodeId。
    pub fn build_unit(&mut self, decl: &AstDecl) -> Option<NodeId> {
        match decl {
            AstDecl::Module { name, ports, items, .. } => {
                Some(self.build_module(*name, ports, items))
            }
            _ => None, // 其它设计单元 v1 暂不处理
        }
    }

    /// 遍历顶层 AstNode 列表，构建所有 Module 节点。
    pub fn build_all(&mut self, ast_nodes: &[AstNode]) -> Vec<NodeId> {
        let mut unit_ids = Vec::new();
        for node in ast_nodes {
            if let AstNodeKind::Decl(decl) = &node.kind {
                if let Some(id) = self.build_unit(decl) {
                    unit_ids.push(id);
                }
            }
        }
        unit_ids
    }

    // ========================================================================
    // Module 构建
    // ========================================================================

    fn build_module(
        &mut self,
        name: SymbolId,
        ports: &[AstPort],
        items: &[AstModuleItem],
    ) -> NodeId {
        let mut port_nodes: Vec<NodeId> = Vec::new();
        let mut signal_nodes: Vec<NodeId> = Vec::new();
        let mut logic_nodes: Vec<NodeId> = Vec::new();

        for port in ports {
            port_nodes.push(self.build_port(port));
        }

        for item in items {
            match item {
                AstModuleItem::Decl(_, decl, _) => {
                    let sigs = self.build_signal_decl(decl);
                    if !sigs.is_empty() {
                        signal_nodes.extend(sigs);
                    } else if let Some(n) = self.build_decl(decl) {
                        logic_nodes.push(n);
                    }
                }
                AstModuleItem::Stmt(_, stmt, _) => {
                    logic_nodes.push(self.build_statement(stmt));
                }
                AstModuleItem::Generate(_, gen_decl, _) => {
                    if let Some(ns) = self.build_generate(gen_decl) {
                        logic_nodes.extend(ns);
                    }
                }
                _ => {} // TimeUnit/TimePrecision/Clocking v1 暂忽略
            }
        }

        let port_cnt = port_nodes.len() as u16;
        let signal_cnt = signal_nodes.len() as u16;

        // data_in 约定: [ports..., signals..., logic...]
        let mut data_in = Vec::with_capacity(
            port_nodes.len() + signal_nodes.len() + logic_nodes.len(),
        );
        data_in.extend(&port_nodes);
        data_in.extend(&signal_nodes);
        data_in.extend(&logic_nodes);

        self.pool.alloc_node(
            IRKind::Module {
                name,
                lang: LangTag::SystemVerilog,
                port_cnt,
                signal_cnt,
            },
            &[],
            &data_in,
        )
    }

    // ========================================================================
    // Port
    // ========================================================================

    fn build_port(&mut self, port: &AstPort) -> NodeId {
        let ty = self.ty_of(port.ty);
        let dir = map_port_dir(port.direction);
        self.pool.alloc_node(
            IRKind::Port { name: port.name, direction: dir, ty },
            &[],
            &[],
        )
    }

    // ========================================================================
    // Signal 声明（AstDecl::Var → 每个 name 一个 Signal 节点）
    // ========================================================================

    fn build_signal_decl(&mut self, decl: &AstDecl) -> Vec<NodeId> {
        match decl {
            AstDecl::Var { names, ty, rand_modifier, .. } => {
                let ty_id = self.ty_of(ty);
                let is_reg = self.is_reg_type(ty_id);
                let _ = rand_modifier; // rand/randc 语义留待后续
                let mut nodes = Vec::with_capacity(names.len());
                for (name, _init) in *names {
                    nodes.push(self.pool.alloc_node(
                        IRKind::Signal { name: *name, ty: ty_id, is_reg },
                        &[],
                        &[],
                    ));
                }
                nodes
            }
            _ => Vec::new(),
        }
    }

    // ========================================================================
    // 其它声明（Port / Instance / ...）
    // ========================================================================

    fn build_decl(&mut self, decl: &AstDecl) -> Option<NodeId> {
        match decl {
            AstDecl::Port { name, direction, ty, .. } => {
                let ty_id = self.ty_of(ty);
                let dir = map_port_dir(*direction);
                Some(self.pool.alloc_node(
                    IRKind::Port { name: *name, direction: dir, ty: ty_id },
                    &[],
                    &[],
                ))
            }
            AstDecl::Instance { module, name, conns, .. } => {
                let mut conn_nodes = Vec::with_capacity(conns.len());
                for c in *conns {
                    conn_nodes.push(self.build_connection(c));
                }
                Some(self.pool.alloc_node(
                    IRKind::Instance {
                        module_name: *module,
                        instance_name: *name,
                    },
                    &[],
                    &conn_nodes,
                ))
            }
            AstDecl::Assert { expr, label, span: _, syntax_id: _ } => {
                let expr_node = self.build_expression(expr);
                Some(self.pool.alloc_node(
                    IRKind::ImmediateAssert { label: *label },
                    &[],
                    &[expr_node],
                ))
            }
            AstDecl::Assume { expr, label, span: _, syntax_id: _ } => {
                let expr_node = self.build_expression(expr);
                Some(self.pool.alloc_node(
                    IRKind::Assume { label: *label },
                    &[],
                    &[expr_node],
                ))
            }
            AstDecl::Cover { expr, label, span: _, syntax_id: _ } => {
                let expr_node = self.build_expression(expr);
                Some(self.pool.alloc_node(
                    IRKind::Cover { label: *label },
                    &[],
                    &[expr_node],
                ))
            }
            AstDecl::AssertProperty { expr, label, span: _, syntax_id: _ } => {
                let expr_node = self.build_expression(expr);
                Some(self.pool.alloc_node(
                    IRKind::ConcurrentAssert { label: *label },
                    &[],
                    &[expr_node],
                ))
            }
            AstDecl::AssumeProperty { expr, label, span: _, syntax_id: _ } => {
                let expr_node = self.build_expression(expr);
                Some(self.pool.alloc_node(
                    IRKind::Assume { label: *label },
                    &[],
                    &[expr_node],
                ))
            }
            AstDecl::CoverProperty { expr, label, span: _, syntax_id: _ } => {
                let expr_node = self.build_expression(expr);
                Some(self.pool.alloc_node(
                    IRKind::Cover { label: *label },
                    &[],
                    &[expr_node],
                ))
            }
            #[allow(unused_variables)]
            AstDecl::Covergroup { name, items, span, syntax_id: _ } => {
                let mut item_nodes = Vec::new();
                for item in *items {
                    match item {
                        #[allow(unused_variables)]
                        AstCoverItem::Coverpoint {
                            name,
                            expr,
                            bins,
                            span,
                            syntax_id: _,
                        } => {
                            let expr_node = self.build_expression(expr);
                            let cp_node = self.pool.alloc_node(
                                IRKind::Coverpoint { name: *name },
                                &[],
                                &[expr_node],
                            );
                            item_nodes.push(cp_node);
                            // TODO: 处理 bins
                        }
                        #[allow(unused_variables)]
                        AstCoverItem::Cross {
                            name,
                            points: _,
                            bins: _,
                            span: _,
                            syntax_id: _,
                        } => {
                            // VHIR 保留交叉覆盖点，HIR 阶段展开
                            let cross_node = self.pool.alloc_node(
                                IRKind::CoverCross { name: *name },
                                &[],
                                &[],
                            );
                            item_nodes.push(cross_node);
                        }
                    }
                }
                Some(self.pool.alloc_node(
                    IRKind::Covergroup { name: *name },
                    &[],
                    &item_nodes,
                ))
            }

            // ---- 函数 / 任务 ----
            AstDecl::Function {
                name,
                return_ty,
                params,
                stmts,
                automatic,
                ..
            } => {
                let ret_ty = self.ty_of(return_ty);
                let param_cnt = params.len() as u16;
                let mut data_in =
                    Vec::with_capacity(params.len() + stmts.len());
                for p in *params {
                    let p_ty = match p.ty {
                        Some(t) => self.ty_of(t),
                        None => self.ctx.type_pool.int(),
                    };
                    let dir = match p.direction {
                        Some(d) => map_port_dir(d),
                        None => PortDirection::Input,
                    };
                    data_in.push(self.pool.alloc_node(
                        IRKind::Param {
                            name: p.name,
                            direction: dir,
                            ty: p_ty,
                        },
                        &[],
                        &[],
                    ));
                }
                for s in *stmts {
                    data_in.push(self.build_statement(s));
                }
                Some(self.pool.alloc_node(
                    IRKind::Function {
                        name: *name,
                        return_ty: ret_ty,
                        param_cnt,
                        automatic: *automatic,
                    },
                    &[],
                    &data_in,
                ))
            }
            AstDecl::Task { name, params, stmts, automatic, .. } => {
                let param_cnt = params.len() as u16;
                let mut data_in =
                    Vec::with_capacity(params.len() + stmts.len());
                for p in *params {
                    let p_ty = match p.ty {
                        Some(t) => self.ty_of(t),
                        None => self.ctx.type_pool.int(),
                    };
                    let dir = match p.direction {
                        Some(d) => map_port_dir(d),
                        None => PortDirection::Input,
                    };
                    data_in.push(self.pool.alloc_node(
                        IRKind::Param {
                            name: p.name,
                            direction: dir,
                            ty: p_ty,
                        },
                        &[],
                        &[],
                    ));
                }
                for s in *stmts {
                    data_in.push(self.build_statement(s));
                }
                Some(self.pool.alloc_node(
                    IRKind::Function {
                        name: *name,
                        return_ty: TypeId::INVALID,
                        param_cnt,
                        automatic: *automatic,
                    },
                    &[],
                    &data_in,
                ))
            }

            // Var 已在 build_module 里通过 build_signal_decl 处理
            _ => None,
        }
    }

    fn build_connection(&mut self, conn: &AstPortConnection) -> NodeId {
        let expr_node = self.build_expression(conn.expr);
        self.pool.alloc_node(
            IRKind::Connection { port: conn.port },
            &[],
            &[expr_node],
        )
    }

    // ========================================================================
    // 语句构建
    // ========================================================================

    fn build_statement(&mut self, stmt: &AstStmt) -> NodeId {
        match stmt {
            // ---- 过程块（控制流入口）----
            AstStmt::Always { event, body, .. } => {
                let ev_nodes: Vec<_> = if let Some(event) = event {
                    self.build_event(event)
                } else {
                    Vec::new()
                };
                let body_n = self.build_statement(body);
                self.pool.alloc_node(
                    IRKind::Process { kind: ProcessKind::Always },
                    &[body_n],
                    &ev_nodes,
                )
            }
            AstStmt::AlwaysFf { event, body, .. } => {
                let ev_nodes = self.build_event(event);
                let body_n = self.build_statement(body);
                self.pool.alloc_node(
                    IRKind::Process { kind: ProcessKind::AlwaysFF },
                    &[body_n],
                    &ev_nodes,
                )
            }
            AstStmt::AlwaysComb { body, .. } => {
                let body_n = self.build_statement(body);
                self.pool.alloc_node(
                    IRKind::Process { kind: ProcessKind::AlwaysComb },
                    &[body_n],
                    &[],
                )
            }
            AstStmt::AlwaysLatch { event, body, .. } => {
                // When `@(...)` is omitted from `always_latch`, the
                // sensitivity list is derived from the body during HIR
                // elaboration, so `data_in` is left empty here.
                // With explicit `@(a or b)`, build_event returns all nodes.
                let data_in = match event {
                    Some(e) => self.build_event(e),
                    None => Vec::new(),
                };
                let body_n = self.build_statement(body);
                self.pool.alloc_node(
                    IRKind::Process { kind: ProcessKind::AlwaysLatch },
                    &[body_n],
                    &data_in,
                )
            }
            AstStmt::Initial { body, .. } => {
                let body_n = self.build_statement(body);
                self.pool.alloc_node(
                    IRKind::Process { kind: ProcessKind::Initial },
                    &[body_n],
                    &[],
                )
            }
            AstStmt::Final { body, .. } => {
                let body_n = self.build_statement(body);
                self.pool.alloc_node(
                    IRKind::Process { kind: ProcessKind::Final },
                    &[body_n],
                    &[],
                )
            }

            // ---- 时间 / 事件控制 ----
            AstStmt::DelayControl { delay, body, .. } => {
                // 尝试把 delay 折叠为常量；非常量则挂到 data_in 保留信息。
                let amount = self.eval_const(delay);
                let body_n = self.build_statement(body);
                let data_in = match amount {
                    Some(_) => Vec::new(),
                    None => vec![self.build_expression(delay)],
                };
                self.pool.alloc_node(
                    IRKind::Delay {
                        amount: amount.unwrap_or(ConstValue::Undefined),
                    },
                    &[body_n],
                    &data_in,
                )
            }
            AstStmt::EventControl { event, stmt, .. } => {
                let ev = self.build_event_from_expr(event);
                let body_n = self.build_statement(stmt);
                // EventControl 的 edge 由内部 expr 决定；这里用 ev 节点承载。
                // 简化：直接生成 EventControl{edge:None} + data_in=[ev, body]，
                //   control_in=[]。HIR 再建精确 CFG。
                self.pool.alloc_node(
                    IRKind::EventControl { edge: None },
                    &[body_n],
                    &[ev],
                )
            }
            AstStmt::Wait { cond, stmt, .. } => {
                let cond_n = self.build_expression(cond);
                let mut ctrl = Vec::new();
                if let Some(s) = stmt {
                    ctrl.push(self.build_statement(s));
                }
                self.pool.alloc_node(IRKind::Wait, &ctrl, &[cond_n])
            }
            AstStmt::Fork { items, join_type, .. } => {
                let mut branches = Vec::with_capacity(items.len());
                for it in *items {
                    branches.push(self.build_statement(it));
                }
                let fork_n = self.pool.alloc_node(IRKind::Fork, &branches, &[]);
                let join_kind = match join_type {
                    JoinType::Join => JoinKind::All,
                    JoinType::JoinAny => JoinKind::Any,
                    JoinType::JoinNone => JoinKind::None,
                };
                // Join 作为 Fork 的合并点；后续语句接在 Join 之后。
                self.pool.alloc_node(
                    IRKind::Join { kind: join_kind },
                    &[fork_n],
                    &[],
                )
            }

            // ---- 赋值 ----
            AstStmt::BlockingAssign { lhs, rhs, .. } => {
                let l = self.build_expression(lhs);
                let r = self.build_expression(rhs);
                self.pool.alloc_node(
                    IRKind::Assign { kind: AssignKind::Blocking },
                    &[],
                    &[l, r],
                )
            }
            AstStmt::NonblockingAssign { lhs, rhs, .. } => {
                let l = self.build_expression(lhs);
                let r = self.build_expression(rhs);
                self.pool.alloc_node(
                    IRKind::Assign { kind: AssignKind::NonBlocking },
                    &[],
                    &[l, r],
                )
            }
            AstStmt::Assign { lhs, rhs, .. } => {
                let l = self.build_expression(lhs);
                let r = self.build_expression(rhs);
                self.pool.alloc_node(
                    IRKind::Assign { kind: AssignKind::Continuous },
                    &[],
                    &[l, r],
                )
            }
            AstStmt::AssignOp { op, lhs, rhs, .. } => {
                // 去糖: a op= b  →  a = a op b (blocking)
                let l = self.build_expression(lhs);
                let r = self.build_expression(rhs);
                let bin_ty = self.expr_ty(lhs);
                let bin_n = self.pool.alloc_node(
                    IRKind::BinaryOp {
                        op: map_assignop_to_binop(*op),
                        ty: bin_ty,
                    },
                    &[],
                    &[l, r],
                );
                self.pool.alloc_node(
                    IRKind::Assign { kind: AssignKind::Blocking },
                    &[],
                    &[l, bin_n],
                )
            }

            // ---- 控制流 ----
            AstStmt::Begin { items, .. } => {
                let mut child = Vec::with_capacity(items.len());
                for it in *items {
                    child.push(self.build_statement(it));
                }
                self.pool.alloc_node(IRKind::Block, &child, &[])
            }
            AstStmt::If { cond, then_block, else_block, .. } => {
                let c = self.build_expression(cond);
                let t = self.build_statement(then_block);
                let mut data = vec![c, t];
                if let Some(e) = else_block {
                    data.push(self.build_statement(e));
                }
                self.pool.alloc_node(IRKind::If, &[], &data)
            }
            AstStmt::Case { expr, items, .. } => {
                let e = self.build_expression(expr);
                let mut data = vec![e];
                let mut has_default = false;
                for it in *items {
                    if it.patterns.is_empty() {
                        has_default = true;
                        data.push(self.build_statement(it.stmt));
                    } else {
                        // 每个模式项: 把 patterns + stmt 平铺进 data_in
                        // （v1 不单独建 CaseItem 节点；HIR 再结构化）
                        for p in it.patterns {
                            data.push(self.build_expression(p));
                        }
                        data.push(self.build_statement(it.stmt));
                    }
                }
                self.pool.alloc_node(
                    IRKind::Case { style: CaseStyle::Case, has_default },
                    &[],
                    &data,
                )
            }
            AstStmt::For { init, cond, step, body, .. } => {
                let init_n = self.build_opt_stmt(*init);
                let cond_n = self.build_opt_expr_cond(*cond);
                let step_n = self.build_opt_stmt(*step);
                let body_n = self.build_statement(body);
                self.pool.alloc_node(
                    IRKind::Loop { kind: LoopKind::For },
                    &[],
                    &[init_n, cond_n, step_n, body_n],
                )
            }
            AstStmt::While { cond, body, .. } => {
                let c = self.build_expression(cond);
                let b = self.build_statement(body);
                self.pool.alloc_node(
                    IRKind::Loop { kind: LoopKind::While },
                    &[],
                    &[c, b],
                )
            }
            AstStmt::DoWhile { body, cond, .. } => {
                let b = self.build_statement(body);
                let c = self.build_expression(cond);
                self.pool.alloc_node(
                    IRKind::Loop { kind: LoopKind::DoWhile },
                    &[],
                    &[b, c],
                )
            }
            AstStmt::Repeat { count, body, .. } => {
                let c = self.build_expression(count);
                let b = self.build_statement(body);
                self.pool.alloc_node(
                    IRKind::Loop { kind: LoopKind::Repeat },
                    &[],
                    &[c, b],
                )
            }
            AstStmt::Forever { body, .. } => {
                let b = self.build_statement(body);
                self.pool.alloc_node(
                    IRKind::Loop { kind: LoopKind::Forever },
                    &[],
                    &[b],
                )
            }
            AstStmt::Foreach { array, vars, body, .. } => {
                let a = self.build_expression(array);
                let b = self.build_statement(body);
                let _ = vars; // 迭代变量绑定留待 sema/HIR
                self.pool.alloc_node(
                    IRKind::Loop { kind: LoopKind::Foreach },
                    &[],
                    &[a, b],
                )
            }

            // ---- 跳转 / 过程控制 ----
            // VHIR 阶段保留跳转语义；HIR 建 CFG 时据此产生终结指令。
            AstStmt::Return { expr, .. } => {
                let data: Vec<NodeId> = expr
                    .map(|e| vec![self.build_expression(e)])
                    .unwrap_or_default();
                self.pool.alloc_node(
                    IRKind::Jump { kind: JumpKind::Return },
                    &[],
                    &data,
                )
            }
            AstStmt::Break { .. } => self.pool.alloc_node(
                IRKind::Jump { kind: JumpKind::Break },
                &[],
                &[],
            ),
            AstStmt::Continue { .. } => self.pool.alloc_node(
                IRKind::Jump { kind: JumpKind::Continue },
                &[],
                &[],
            ),
            AstStmt::Disable { .. } => self.pool.alloc_node(
                IRKind::Jump { kind: JumpKind::Disable },
                &[],
                &[],
            ),
            AstStmt::DisableFork { .. } => self.pool.alloc_node(
                IRKind::Jump { kind: JumpKind::DisableFork },
                &[],
                &[],
            ),
            AstStmt::WaitFork { .. } => {
                // wait fork; — 阻塞直到所有 fork 子进程结束，无 data_in
                self.pool.alloc_node(IRKind::WaitFork, &[], &[])
            }
            AstStmt::WaitOrder { events, .. } => {
                // wait_order(e1, e2, ...); — 按序等待事件
                // 每个事件生成 EventControl 节点，按序挂在 WaitOrder 的 data_in
                let ev_nodes: Vec<NodeId> = events
                    .iter()
                    .map(|e| self.build_event_from_expr(e))
                    .collect();
                self.pool.alloc_node(IRKind::WaitOrder, &[], &ev_nodes)
            }

            // ---- 过程赋值变体 ----
            AstStmt::Force { lhs, rhs, .. } => {
                let l = self.build_expression(lhs);
                let r = self.build_expression(rhs);
                self.pool.alloc_node(
                    IRKind::Assign { kind: AssignKind::Force },
                    &[],
                    &[l, r],
                )
            }
            AstStmt::Release { lhs, .. } => {
                let l = self.build_expression(lhs);
                self.pool.alloc_node(
                    IRKind::Assign { kind: AssignKind::Release },
                    &[],
                    &[l],
                )
            }
            AstStmt::Deassign { lhs, .. } => {
                let l = self.build_expression(lhs);
                self.pool.alloc_node(
                    IRKind::Assign { kind: AssignKind::Deassign },
                    &[],
                    &[l],
                )
            }

            // ---- 声明语句 / 表达式语句 / 空 ----
            AstStmt::Decl { decl, .. } => {
                let sigs = self.build_signal_decl(decl);
                if sigs.len() == 1 {
                    sigs[0]
                } else {
                    // 多个或零个：包一个 Block
                    self.pool.alloc_node(IRKind::Block, &sigs, &[])
                }
            }
            AstStmt::ExprStmt { expr, .. } => {
                let e = self.build_expression(expr);
                self.pool.alloc_node(IRKind::Block, &[], &[e])
            }
            AstStmt::Empty { .. } => {
                self.pool.alloc_node(IRKind::Block, &[], &[])
            }

            // ---- 即时断言 ----
            AstStmt::ImmediateAssert {
                cond, then_branch, else_branch, ..
            } => {
                let cond_n = self.build_expression(cond);
                let mut control = Vec::new();
                if let Some(t) = then_branch {
                    control.push(self.build_statement(t));
                }
                if let Some(e) = else_branch {
                    control.push(self.build_statement(e));
                }
                // data_in: [cond]; control_in: [then_branch, else_branch]
                self.pool.alloc_node(
                    IRKind::ImmediateAssert { label: None },
                    &control,
                    &[cond_n],
                )
            }
        }
    }

    fn build_opt_stmt(&mut self, s: Option<&AstStmt>) -> NodeId {
        match s {
            Some(stmt) => self.build_statement(stmt),
            None => self.pool.alloc_node(IRKind::Block, &[], &[]),
        }
    }

    fn build_opt_expr_cond(&mut self, e: Option<&AstExpr>) -> NodeId {
        match e {
            Some(expr) => self.build_expression(expr),
            None => {
                // 默认 true
                self.pool.alloc_node(
                    IRKind::Const {
                        value: ConstValue::Int(1),
                        ty: self.ctx.type_pool.int(),
                    },
                    &[],
                    &[],
                )
            }
        }
    }

    // ========================================================================
    // 表达式构建
    // ========================================================================

    fn build_expression(&mut self, expr: &AstExpr) -> NodeId {
        let ty = self.expr_ty(expr);
        match expr {
            AstExpr::LiteralInt { value, base, .. } => {
                let v = parse_int_literal(value, *base);
                self.pool.alloc_node(
                    IRKind::Const { value: ConstValue::Int(v), ty },
                    &[],
                    &[],
                )
            }
            AstExpr::LiteralReal { value, .. } => self.pool.alloc_node(
                IRKind::Const { value: ConstValue::Real(*value), ty },
                &[],
                &[],
            ),
            AstExpr::LiteralString { value, .. } => self.pool.alloc_node(
                IRKind::Const { value: ConstValue::String(*value), ty },
                &[],
                &[],
            ),
            AstExpr::LiteralTime { value, .. } => self.pool.alloc_node(
                IRKind::Const { value: ConstValue::Time(*value), ty },
                &[],
                &[],
            ),
            AstExpr::Identifier { name, .. } => self.pool.alloc_node(
                IRKind::Ref { symbol: *name, ty },
                &[],
                &[],
            ),
            AstExpr::HierarchicalPath { segments, .. } => {
                // 每个 segment 创建 HierPathSegment 节点，通过 data_in 连接
                let seg_ids: Vec<NodeId> = segments
                    .iter()
                    .map(|&sym| {
                        self.pool.alloc_node(
                            IRKind::HierPathSegment { symbol: sym },
                            &[],
                            &[],
                        )
                    })
                    .collect();
                self.pool.alloc_node(IRKind::HierPath { ty }, &[], &seg_ids)
            }
            AstExpr::UnaryOp { op, operand, .. } => {
                let o = self.build_expression(operand);
                self.pool.alloc_node(
                    IRKind::UnaryOp { op: map_unary_op(*op), ty },
                    &[],
                    &[o],
                )
            }
            AstExpr::PostIncrement { operand, .. } => {
                // i++ → UnaryOp(Plus) 近似（HIR 精确化）
                let o = self.build_expression(operand);
                self.pool.alloc_node(
                    IRKind::UnaryOp { op: UnaryOpKind::Plus, ty },
                    &[],
                    &[o],
                )
            }
            AstExpr::BinaryOp { op, left, right, .. } => {
                let l = self.build_expression(left);
                let r = self.build_expression(right);
                self.pool.alloc_node(
                    IRKind::BinaryOp { op: map_binary_op(*op), ty },
                    &[],
                    &[l, r],
                )
            }
            AstExpr::SeqDelay { left, delay, right, .. } => {
                let l = self.build_expression(left);
                let d = self.build_expression(delay);
                let r = self.build_expression(right);
                self.pool.alloc_node(IRKind::SeqDelay, &[], &[l, d, r])
            }
            AstExpr::Conditional { cond, then_expr, else_expr, .. } => {
                let c = self.build_expression(cond);
                let t = self.build_expression(then_expr);
                let e = self.build_expression(else_expr);
                self.pool.alloc_node(
                    IRKind::Conditional { ty },
                    &[],
                    &[c, t, e],
                )
            }
            AstExpr::MemberAccess { object, field, .. } => {
                let object_node = self.build_expression(object);
                self.pool.alloc_node(
                    IRKind::StructFieldAccess { field: *field, ty },
                    &[],
                    &[object_node],
                )
            }
            AstExpr::Index { array, index, .. } => {
                let array_node = self.build_expression(array);
                let index_node = self.build_expression(index);
                self.pool.alloc_node(
                    IRKind::ArrayAccess { ty },
                    &[],
                    &[array_node, index_node],
                )
            }
            AstExpr::Slice { array, left, right, .. } => {
                let a = self.build_expression(array);
                let l = self.build_expression(left);
                let r = self.build_expression(right);
                self.pool.alloc_node(IRKind::Slice { ty }, &[], &[a, l, r])
            }
            AstExpr::PartSelect { array, msb, lsb, .. } => {
                // PartSelect 当作 Slice 复用（v1）
                let a = self.build_expression(array);
                let m = self.build_expression(msb);
                let l = self.build_expression(lsb);
                self.pool.alloc_node(IRKind::Slice { ty }, &[], &[a, m, l])
            }
            AstExpr::Call { func, args, .. } => {
                let f = self.build_expression(func);
                let mut data = Vec::with_capacity(args.len() + 1);
                data.push(f);
                for a in *args {
                    data.push(self.build_expression(a));
                }
                // target 用 func 的 symbol（若是 Identifier）；否则 INVALID
                let target = match func {
                    AstExpr::Identifier { name, .. } => *name,
                    _ => SymbolId::INVALID,
                };
                self.pool.alloc_node(IRKind::Call { target, ty }, &[], &data)
            }
            AstExpr::SystemCall { name, args, .. } => {
                let mut data = Vec::with_capacity(args.len());
                for a in *args {
                    data.push(self.build_expression(a));
                }
                self.pool.alloc_node(
                    IRKind::SystemCall { name: *name, ty },
                    &[],
                    &data,
                )
            }
            AstExpr::Cast { expr, .. } => {
                let e = self.build_expression(expr);
                self.pool.alloc_node(IRKind::Cast { ty }, &[], &[e])
            }
            AstExpr::Concatenate { elems, .. } => {
                let mut data = Vec::with_capacity(elems.len());
                for e in *elems {
                    data.push(self.build_expression(e));
                }
                self.pool.alloc_node(IRKind::Concatenate { ty }, &[], &data)
            }
            AstExpr::Replicate { count, expr, .. } => {
                let c = self.build_expression(count);
                let e = self.build_expression(expr);
                self.pool.alloc_node(IRKind::Replicate { ty }, &[], &[c, e])
            }
            AstExpr::Stream { slice, .. } => {
                // v1: 流操作按 Concatenate 近似
                let s = self.build_expression(slice);
                self.pool.alloc_node(IRKind::Concatenate { ty }, &[], &[s])
            }
            AstExpr::Inside { expr, set, .. } => {
                let e = self.build_expression(expr);
                let mut data = vec![e];
                for s in *set {
                    data.push(self.build_expression(s));
                }
                self.pool.alloc_node(IRKind::Inside, &[], &data)
            }
            AstExpr::Dist { expr, dist_list, .. } => {
                let e = self.build_expression(expr);
                let mut data = vec![e];
                for item in *dist_list {
                    let v = self.build_expression(item.expr);
                    let w = self.build_expression(item.weight);
                    let item_n =
                        self.pool.alloc_node(IRKind::DistItem, &[], &[v, w]);
                    data.push(item_n);
                }
                self.pool.alloc_node(IRKind::Dist, &[], &data)
            }
            AstExpr::Matches { expr, pattern, .. } => {
                let e = self.build_expression(expr);
                let p = self.build_expression(pattern);
                // v1: 用 Inside 近似 matches
                self.pool.alloc_node(IRKind::Inside, &[], &[e, p])
            }
            AstExpr::EventExpr { kind, expr, .. } => {
                // 作为事件表达式，直接生成 EventControl 节点
                let inner = self.build_expression(expr);
                let edge = map_event_kind(*kind);
                self.pool.alloc_node(
                    IRKind::EventControl { edge },
                    &[],
                    &[inner],
                )
            }
            AstExpr::ArrayLiteral { elems, .. } => {
                let mut data = Vec::with_capacity(elems.len());
                for e in *elems {
                    data.push(self.build_expression(e));
                }
                self.pool.alloc_node(IRKind::Concatenate { ty }, &[], &data)
            }
            AstExpr::StructLiteral { fields, .. } => {
                // v1: 把各 field value 平铺为 Concatenate
                let mut data = Vec::with_capacity(fields.len());
                for f in *fields {
                    data.push(self.build_expression(f.value));
                }
                self.pool.alloc_node(IRKind::Concatenate { ty }, &[], &data)
            }
            AstExpr::Range { range: _, .. } => {
                // Range 节点 v1 用 Const(Undefined) 占位
                self.pool.alloc_node(
                    IRKind::Const { value: ConstValue::Undefined, ty },
                    &[],
                    &[],
                )
            }
            AstExpr::DistItem { value, weight, .. } => {
                let v = self.build_expression(value);
                let mut data = vec![v];
                if let Some(w) = weight {
                    data.push(self.build_expression(w));
                }
                self.pool.alloc_node(IRKind::DistItem, &[], &data)
            }
            AstExpr::EventList { events, .. } => {
                // EventList 不应直接作为表达式出现（应在 build_event 中展开），
                // 兜底：拼接所有子事件的表达式用 Concatenate 聚合
                let mut data = Vec::with_capacity(events.len());
                for ev in *events {
                    data.push(self.build_expression(ev.expr));
                }
                self.pool.alloc_node(IRKind::Concatenate { ty }, &[], &data)
            }
            AstExpr::EventWildcard { .. } => {
                // EventWildcard 不应作为表达式出现；返回 Const Undefined 占位
                self.pool.alloc_node(
                    IRKind::Const { value: ConstValue::Undefined, ty },
                    &[],
                    &[],
                )
            }
        }
    }

    // ========================================================================
    // 事件构建
    // ========================================================================

    /// 从 AstEvent 构建 EventControl 节点列表。
    ///
    /// 返回 Vec 是因为 `@(a or posedge rst)` 会生成多个 EventControl 节点；
    /// `@(*)` 通配返回空 Vec（敏感列表后续 HIR 推导）。
    fn build_event(&mut self, event: &AstEvent) -> Vec<NodeId> {
        // 先看 AstEvent.expr 是否是 EventList 包装（多事件）
        if let AstExpr::EventList { events, .. } = event.expr {
            let mut result = Vec::with_capacity(events.len());
            for ev in *events {
                result.extend(self.build_event(ev));
            }
            return result;
        }
        // EventWildcard：保留为特殊节点，HIR 推导敏感列表
        if let AstExpr::EventWildcard { .. } = event.expr {
            return vec![self.pool.alloc_node(IRKind::EventWildcard, &[], &[])];
        }
        // 单事件：正常构建 1 个 EventControl 节点
        let expr_n = self.build_expression(event.expr);
        let edge = event.edge.map(map_edge_kind);
        vec![self.pool.alloc_node(
            IRKind::EventControl { edge },
            &[],
            &[expr_n],
        )]
    }

    /// 从 AstExpr（EventExpr 或普通表达式）构建事件节点。
    fn build_event_from_expr(&mut self, expr: &AstExpr) -> NodeId {
        if let AstExpr::EventExpr { kind, expr: inner, .. } = expr {
            let inner_n = self.build_expression(inner);
            let edge = map_event_kind(*kind);
            return self.pool.alloc_node(
                IRKind::EventControl { edge },
                &[],
                &[inner_n],
            );
        }
        // 非事件表达式：生成无 edge 的事件节点
        let e = self.build_expression(expr);
        self.pool.alloc_node(IRKind::EventControl { edge: None }, &[], &[e])
    }

    // ========================================================================
    // 常量折叠（仅字面量；非常量返回 None）
    // ========================================================================

    fn eval_const(&self, expr: &AstExpr) -> Option<ConstValue> {
        match expr {
            AstExpr::LiteralInt { value, base, .. } => {
                Some(ConstValue::Int(parse_int_literal(value, *base)))
            }
            AstExpr::LiteralReal { value, .. } => {
                Some(ConstValue::Real(*value))
            }
            AstExpr::LiteralTime { value, .. } => {
                Some(ConstValue::Time(*value))
            }
            _ => None,
        }
    }

    // ========================================================================
    // Generate 展开
    // ========================================================================

    fn build_generate(&mut self, gen_decl: &AstDecl) -> Option<Vec<NodeId>> {
        match gen_decl {
            AstDecl::Generate { items, .. } => {
                let mut out = Vec::new();
                for item in *items {
                    match item {
                        crate::ast::decl::AstGenItem::Decl(_, decl, _) => {
                            if let Some(n) = self.build_decl(decl) {
                                out.push(n);
                            }
                        }
                        crate::ast::decl::AstGenItem::Stmt(_, stmt, _) => {
                            out.push(self.build_statement(stmt));
                        }
                        crate::ast::decl::AstGenItem::Generate(_, g, _) => {
                            if let Some(ns) = self.build_generate(g) {
                                out.extend(ns);
                            }
                        }
                        // If / For generate v1 暂不展开（需 elaboration）
                        _ => {}
                    }
                }
                Some(out)
            }
            _ => None,
        }
    }
}

// ============================================================================
// AST → VHIR 枚举映射
// ============================================================================

fn map_port_dir(d: AstPortDirection) -> PortDirection {
    match d {
        AstPortDirection::Input => PortDirection::Input,
        AstPortDirection::Output => PortDirection::Output,
        AstPortDirection::Inout => PortDirection::Inout,
        AstPortDirection::Ref => PortDirection::Ref,
        AstPortDirection::Clocking => PortDirection::Clocking,
    }
}

/// 根据进制基数和数字字符串解析整数字面量值。
/// 支持二进制（b/B）、八进制（o/O）、十进制（d/D）、十六进制（h/H）。
/// 会自动去除字符串中的下划线（如 `32'hFFFF_FFFF`）。
fn parse_int_literal(digits: &str, base: IntegerBase) -> u64 {
    let cleaned: String = digits.chars().filter(|c| *c != '_').collect();
    if cleaned.is_empty() {
        return 0;
    }
    let radix = match base {
        IntegerBase::Binary => 2,
        IntegerBase::Octal => 8,
        IntegerBase::Decimal => 10,
        IntegerBase::Hex => 16,
        IntegerBase::Unbased => 10, // 默认当作十进制
    };
    // max_digits: 该进制下 64 位能表示的最大位数
    let max_digits = match radix {
        2 => 64,
        8 => 22,
        10 => 20,
        16 => 16,
        _ => 64,
    };
    // 对于超长字面量（超过 64 位），取低 64 位
    if cleaned.len() > max_digits {
        let tail = &cleaned[cleaned.len().saturating_sub(max_digits)..];
        u64::from_str_radix(tail, radix).unwrap_or(0)
    } else {
        u64::from_str_radix(&cleaned, radix).unwrap_or(0)
    }
}

fn map_edge_kind(e: AstEdgeKind) -> EdgeKind {
    match e {
        AstEdgeKind::Posedge => EdgeKind::Posedge,
        AstEdgeKind::Negedge => EdgeKind::Negedge,
        AstEdgeKind::Edge => EdgeKind::Edge,
    }
}

fn map_event_kind(k: EventKind) -> Option<EdgeKind> {
    match k {
        EventKind::Posedge => Some(EdgeKind::Posedge),
        EventKind::Negedge => Some(EdgeKind::Negedge),
        EventKind::Edge => Some(EdgeKind::Edge),
        EventKind::Any => None,
    }
}

fn map_binary_op(op: crate::ast::expr::BinaryOp) -> BinaryOpKind {
    use crate::ast::expr::BinaryOp as A;
    match op {
        A::Add => BinaryOpKind::Add,
        A::Sub => BinaryOpKind::Sub,
        A::Mul => BinaryOpKind::Mul,
        A::Div => BinaryOpKind::Div,
        A::Mod => BinaryOpKind::Mod,
        A::Power => BinaryOpKind::Power,
        A::LShift => BinaryOpKind::LShift,
        A::RShift => BinaryOpKind::RShift,
        A::ArithLShift => BinaryOpKind::ArithLShift,
        A::ArithRShift => BinaryOpKind::ArithRShift,
        A::Eq => BinaryOpKind::Eq,
        A::Neq => BinaryOpKind::Neq,
        A::WildcardEq => BinaryOpKind::WildcardEq,
        A::WildcardNeq => BinaryOpKind::WildcardNeq,
        A::Lt => BinaryOpKind::Lt,
        A::Gt => BinaryOpKind::Gt,
        A::Le => BinaryOpKind::Le,
        A::Ge => BinaryOpKind::Ge,
        A::CaseEq => BinaryOpKind::CaseEq,
        A::CaseNeq => BinaryOpKind::CaseNeq,
        A::WildcardCaseEq => BinaryOpKind::WildcardEq,
        A::WildcardCaseNeq => BinaryOpKind::WildcardNeq,
        A::LogicalAnd => BinaryOpKind::LogicalAnd,
        A::LogicalOr => BinaryOpKind::LogicalOr,
        A::BitAnd => BinaryOpKind::BitAnd,
        A::BitOr => BinaryOpKind::BitOr,
        A::BitXor => BinaryOpKind::BitXor,
        A::BitXnor => BinaryOpKind::BitXnor,
        A::Inside => BinaryOpKind::Inside,
        A::Dist => BinaryOpKind::Dist,
        A::Matches => BinaryOpKind::Matches,
        A::Implication => BinaryOpKind::Implication,
        A::Equivalence => BinaryOpKind::Equivalence,
    }
}

fn map_unary_op(op: crate::ast::expr::UnaryOp) -> UnaryOpKind {
    use crate::ast::expr::UnaryOp as A;
    match op {
        A::Plus => UnaryOpKind::Plus,
        A::Minus => UnaryOpKind::Minus,
        A::LogicalNot => UnaryOpKind::LogicalNot,
        A::BitNot => UnaryOpKind::BitNot,
        A::BitAnd => UnaryOpKind::BitAnd,
        A::BitNand => UnaryOpKind::BitNand,
        A::BitOr => UnaryOpKind::BitOr,
        A::BitNor => UnaryOpKind::BitNor,
        A::BitXor => UnaryOpKind::BitXor,
        A::BitXnor => UnaryOpKind::BitXnor,
        A::ReductionAnd => UnaryOpKind::BitAnd,
        A::ReductionOr => UnaryOpKind::BitOr,
        A::ReductionXor => UnaryOpKind::BitXor,
    }
}

fn map_assignop_to_binop(op: crate::ast::stmt::AssignOp) -> BinaryOpKind {
    use crate::ast::stmt::AssignOp as A;
    match op {
        A::Plus => BinaryOpKind::Add,
        A::Minus => BinaryOpKind::Sub,
        A::Mul => BinaryOpKind::Mul,
        A::Div => BinaryOpKind::Div,
        A::Mod => BinaryOpKind::Mod,
        A::And => BinaryOpKind::BitAnd,
        A::Or => BinaryOpKind::BitOr,
        A::Xor => BinaryOpKind::BitXor,
        A::LShift => BinaryOpKind::LShift,
        A::RShift => BinaryOpKind::RShift,
        A::ArithLShift => BinaryOpKind::ArithLShift,
        A::ArithRShift => BinaryOpKind::ArithRShift,
    }
}
