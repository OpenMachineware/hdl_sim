//! VHIR 构建器
//!
//! 直接从 AST 节点中读取已经解析好的 type_id

use crate::ast::*;
use crate::base::{Span, SymbolId, TypeId};
use crate::vhir;
use crate::vhir::node::*;
use crate::vhir::pool::VHIRPool;

// 完全限定导入，消除歧义
use crate::ast::decl::PortDirection as AstPortDirection;
use crate::ast::expr::EdgeKind as AstEdgeKind;

pub struct VHIRBuilder<'a> {
    pool: &'a VHIRPool,
}

impl<'a> VHIRBuilder<'a> {
    pub fn new(pool: &'a VHIRPool) -> Self {
        VHIRBuilder { pool }
    }

    // ========================================================================
    // 辅助方法：获取解析后的 TypeId
    // ========================================================================

    /// 从 AstType 获取 TypeId（必须已解析）
    fn get_type_id(&self, ty: &AstType) -> TypeId {
        ty.type_id.expect("Type not resolved")
    }

    // ========================================================================
    // 公共接口
    // ========================================================================

    pub fn build_module(&mut self, ast_module: &AstDecl) -> Option<NodeId> {
        #[allow(unused_variables)]
        let span = ast_module.span();
        match ast_module {
            AstDecl::Module { name, ports, items, span, params: _ } => {
                self.build_module_from_parts(*name, ports, items, *span)
            }
            _ => None,
        }
    }

    pub fn build_all(&mut self, ast_nodes: &[AstNode]) -> Vec<NodeId> {
        let mut module_ids = Vec::new();
        for node in ast_nodes {
            if let AstNode::Decl(decl, _) = node {
                if let Some(module_id) = self.build_module(decl) {
                    module_ids.push(module_id);
                }
            }
        }
        module_ids
    }

    // ========================================================================
    // 模块构建
    // ========================================================================

    fn build_module_from_parts(
        &mut self,
        name: SymbolId,
        ports: &[AstPort],
        items: &[AstModuleItem],
        span: Span,
    ) -> Option<NodeId> {
        let mut port_nodes = Vec::new();
        let mut signal_nodes = Vec::new();
        let mut logic_nodes = Vec::new();

        for port in ports {
            let port_node = self.build_port(port);
            port_nodes.push(port_node);
        }

        for item in items {
            match item {
                AstModuleItem::Decl(decl, _) => {
                    let signals = self.build_signal_decl(decl);
                    if !signals.is_empty() {
                        signal_nodes.extend(signals);
                    } else if let Some(logic) = self.build_decl(decl) {
                        logic_nodes.push(logic);
                    }
                }
                AstModuleItem::Stmt(stmt, _) => {
                    logic_nodes.push(self.build_statement(stmt));
                }
                AstModuleItem::Generate(r#gen, _) => {
                    if let Some(gen_nodes) = self.build_generate(r#gen) {
                        logic_nodes.extend(gen_nodes);
                    }
                }
                _ => {}
            }
        }

        let kind = VHIRKind::Module {
            name,
            ports: port_nodes.clone(), // kind 里拿副本
            signals: signal_nodes.clone(), // kind 里拿副本
            logic: logic_nodes.clone(), // kind 里拿副本
        };
        let mut edges = Vec::new();
        edges.extend(port_nodes); // edges 拿原始的
        edges.extend(signal_nodes);
        edges.extend(logic_nodes);
        Some(self.pool.alloc_node(kind, edges, span))
    }

    // ========================================================================
    // 端口构建
    // ========================================================================

    fn build_port(&mut self, port: &AstPort) -> NodeId {
        let ty = self.get_type_id(port.ty);

        let dir = match port.direction {
            AstPortDirection::Input => vhir::node::PortDirection::Input,
            AstPortDirection::Output => vhir::node::PortDirection::Output,
            AstPortDirection::Inout => vhir::node::PortDirection::Inout,
            AstPortDirection::Ref => vhir::node::PortDirection::Ref,
            AstPortDirection::Clocking => vhir::node::PortDirection::Clocking,
        };
        let kind = VHIRKind::Port { name: port.name, direction: dir, ty };
        self.pool.alloc_node(kind, vec![], port.span)
    }

    // ========================================================================
    // 信号构建
    // ========================================================================

    fn build_signal_decl(&mut self, decl: &AstDecl) -> Vec<NodeId> {
        match decl {
            AstDecl::Var { names, ty, rand_modifier, span } => {
                let ty_id = self.get_type_id(ty);
                let mut nodes = Vec::new();
                for (name, _init) in *names {
                    let kind = VHIRKind::Signal {
                        name: *name,
                        ty: ty_id,
                        is_reg: matches!(
                            rand_modifier,
                            RandModifier::Rand | RandModifier::Randc
                        ),
                    };
                    nodes.push(self.pool.alloc_node(kind, vec![], *span));
                }
                nodes
            }
            _ => Vec::new(),
        }
    }

    // ========================================================================
    // 声明构建
    // ========================================================================

    fn build_decl(&mut self, decl: &AstDecl) -> Option<NodeId> {
        match decl {
            AstDecl::Port { name, direction, ty, span } => {
                let ty_id = self.get_type_id(ty);

                let dir = match direction {
                    AstPortDirection::Input => vhir::node::PortDirection::Input,
                    AstPortDirection::Output => {
                        vhir::node::PortDirection::Output
                    }
                    AstPortDirection::Inout => vhir::node::PortDirection::Inout,
                    AstPortDirection::Ref => vhir::node::PortDirection::Ref,
                    AstPortDirection::Clocking => {
                        vhir::node::PortDirection::Clocking
                    }
                };
                let kind =
                    VHIRKind::Port { name: *name, direction: dir, ty: ty_id };
                Some(self.pool.alloc_node(kind, vec![], *span))
            }
            // Var 已在 build_module_from_parts 里通过 build_signal_decl 处理
            AstDecl::Var { .. } => None,
            _ => None,
        }
    }

    // ========================================================================
    // 语句构建
    // ========================================================================

    fn build_statement(&mut self, stmt: &AstStmt) -> NodeId {
        let span = stmt.span();
        match stmt {
            AstStmt::BlockingAssign { lhs, rhs, span } => {
                let lhs_node = self.build_expression(lhs);
                let rhs_node = self.build_expression(rhs);
                let kind =
                    VHIRKind::BlockingAssign { lhs: lhs_node, rhs: rhs_node };
                let edges = vec![lhs_node, rhs_node];
                self.pool.alloc_node(kind, edges, *span)
            }
            AstStmt::NonblockingAssign { lhs, rhs, span } => {
                let lhs_node = self.build_expression(lhs);
                let rhs_node = self.build_expression(rhs);
                let kind = VHIRKind::NonblockingAssign {
                    lhs: lhs_node,
                    rhs: rhs_node,
                };
                let edges = vec![lhs_node, rhs_node];
                self.pool.alloc_node(kind, edges, *span)
            }
            AstStmt::Assign { lhs, rhs, span } => {
                let lhs_node = self.build_expression(lhs);
                let rhs_node = self.build_expression(rhs);
                let kind =
                    VHIRKind::ContinuousAssign { lhs: lhs_node, rhs: rhs_node };
                let edges = vec![lhs_node, rhs_node];
                self.pool.alloc_node(kind, edges, *span)
            }
            AstStmt::Begin { items, span } => {
                let mut stmt_nodes = Vec::new();
                for item in *items {
                    stmt_nodes.push(self.build_statement(item));
                }
                let kind = VHIRKind::Block { stmts: stmt_nodes.clone() };
                // Block 的 edges = 所有子语句
                let edges = stmt_nodes;
                self.pool.alloc_node(kind, edges, *span)
            }
            AstStmt::If { cond, then_block, else_block, span } => {
                let cond_node = self.build_expression(cond);
                let then_node = self.build_statement(then_block);
                let else_node = else_block.map(|b| self.build_statement(b));
                let kind = VHIRKind::If {
                    cond: cond_node,
                    then_branch: then_node,
                    else_branch: else_node,
                };
                let mut edges = vec![cond_node, then_node];
                if let Some(else_node) = else_node {
                    edges.push(else_node);
                }
                self.pool.alloc_node(kind, edges, *span)
            }
            AstStmt::Case { expr, items, span } => {
                let expr_node = self.build_expression(expr);
                let mut case_items = Vec::new();
                let mut default_node = None;
                for item in *items {
                    if item.patterns.is_empty() {
                        default_node = Some(self.build_statement(item.stmt));
                    } else {
                        let mut pattern_nodes = Vec::new();
                        for pat in item.patterns {
                            pattern_nodes.push(self.build_expression(pat));
                        }
                        let stmt_node = self.build_statement(item.stmt);
                        let case_item_kind = VHIRKind::CaseItem {
                            patterns: pattern_nodes.clone(),
                            stmt: stmt_node,
                        };
                        let case_item_edges = {
                            let mut e = pattern_nodes;
                            e.push(stmt_node);
                            e
                        };
                        case_items.push(self.pool.alloc_node(
                            case_item_kind,
                            case_item_edges,
                            item.span,
                        ));
                    }
                }
                let kind = VHIRKind::Case {
                    expr: expr_node,
                    items: case_items.clone(),
                    default: default_node,
                };
                let mut edges = vec![expr_node];
                edges.extend(case_items);
                if let Some(default) = default_node {
                    edges.push(default);
                }
                self.pool.alloc_node(kind, edges, *span)
            }
            AstStmt::For { init, cond, step, body, span } => {
                let init_node = init
                    .map(|s| self.build_statement(s))
                    .unwrap_or_else(|| {
                        let kind = VHIRKind::Empty;
                        self.pool.alloc_node(kind, vec![], *span)
                    });
                let cond_node = cond
                    .map(|e| self.build_expression(e))
                    .unwrap_or_else(|| {
                        let kind =
                            VHIRKind::Const { value: ConstValue::Int(1) };
                        self.pool.alloc_node(kind, vec![], *span)
                    });
                let step_node = step
                    .map(|s| self.build_statement(s))
                    .unwrap_or_else(|| {
                        let kind = VHIRKind::Empty;
                        self.pool.alloc_node(kind, vec![], *span)
                    });
                let body_node = self.build_statement(body);
                let kind = VHIRKind::For {
                    init: init_node,
                    cond: cond_node,
                    step: step_node,
                    body: body_node,
                };
                let edges = vec![init_node, cond_node, step_node, body_node];
                self.pool.alloc_node(kind, edges, *span)
            }
            AstStmt::While { cond, body, span } => {
                let cond_node = self.build_expression(cond);
                let body_node = self.build_statement(body);
                let kind = VHIRKind::While { cond: cond_node, body: body_node };
                let edges = vec![cond_node, body_node];
                self.pool.alloc_node(kind, edges, *span)
            }
            AstStmt::ExprStmt { expr, span } => {
                let expr_node = self.build_expression(expr);
                let kind = VHIRKind::ExprStmt { expr: expr_node };
                let edges = vec![expr_node];
                self.pool.alloc_node(kind, edges, *span)
            }
            AstStmt::Always { event, body, span } => {
                let event_node = self.build_event(event);
                let body_node = self.build_statement(body);
                let kind = VHIRKind::ProceduralBlock {
                    event: Some(event_node),
                    stmts: vec![body_node],
                };
                let edges = vec![event_node, body_node];
                self.pool.alloc_node(kind, edges, *span)
            }
            AstStmt::AlwaysFf { event, body, span } => {
                let event_node = self.build_event(event);
                let body_node = self.build_statement(body);
                let kind = VHIRKind::ProceduralBlock {
                    event: Some(event_node),
                    stmts: vec![body_node],
                };
                let edges = vec![event_node, body_node];
                self.pool.alloc_node(kind, edges, *span)
            }
            AstStmt::AlwaysComb { body, span } => {
                let body_node = self.build_statement(body);
                let kind = VHIRKind::ProceduralBlock {
                    event: None,
                    stmts: vec![body_node],
                };
                let edges = vec![body_node];
                self.pool.alloc_node(kind, edges, *span)
            }
            AstStmt::AlwaysLatch { body, span } => {
                let body_node = self.build_statement(body);
                let kind = VHIRKind::ProceduralBlock {
                    event: None,
                    stmts: vec![body_node],
                };
                let edges = vec![body_node];
                self.pool.alloc_node(kind, edges, *span)
            }
            // 注意：EventControl 的事件是 AstExpr，不是 AstEvent
            // 需要把 AstExpr 包装成 AstEvent，或者直接使用 expr 构建事件节点
            // 这里暂不处理，因为 AstEvent 是结构化的，EventControl 的事件表达式可能需要解析为 AstEvent
            // 在 SV 中 EventControl 的事件通常是 @(posedge clk) 这种，而 @ 是 token，解析后是 AstEvent
            // 实际上 Parser 中 EventControl 的 event 字段是 &'a AstExpr，而不是 AstEvent，所以这里需要直接构建事件节点
            // 但为了简单，我们可以先忽略 EventControl 的事件节点，或者直接使用 expr 构建事件
            // 根据实际情况，EventControl 的事件是一个表达式，比如 `posedge clk`，它被解析为 AstExpr，其中包含了 EdgeKind 信息。
            // 我们可以尝试从 expr 中提取边沿信息，但直接使用 AstExpr 也能工作，只是丢失了边沿信息。
            // 为了完整性，建议在 Parser 中生成 AstEvent 而不是 AstExpr，但那是 parser 的修改。
            // 目前先简单处理：生成一个不带边沿的事件节点。
            AstStmt::EventControl { event, stmt, span } => {
                let event_node = self.build_event_from_expr(event);
                let stmt_node = self.build_statement(stmt);
                let kind = VHIRKind::ProceduralBlock {
                    event: Some(event_node),
                    stmts: vec![stmt_node],
                };
                let edges = vec![event_node, stmt_node];
                self.pool.alloc_node(kind, edges, *span)
            }
            AstStmt::Empty { span } => {
                self.pool.alloc_node(VHIRKind::Empty, vec![], *span)
            }
            _ => self.pool.alloc_node(VHIRKind::Empty, vec![], span),
        }
    }

    /// 从表达式构建事件节点（用于 EventControl）
    fn build_event_from_expr(&mut self, expr: &AstExpr) -> NodeId {
        // 尝试匹配 AstExpr::EventExpr
        if let AstExpr::EventExpr { kind, expr: inner, span } = expr {
            let edge = match kind {
                EventKind::Posedge => Some(vhir::node::EdgeKind::Posedge),
                EventKind::Negedge => Some(vhir::node::EdgeKind::Negedge),
                EventKind::Edge => Some(vhir::node::EdgeKind::Edge),
                EventKind::Any => None,
            };
            let expr_node = self.build_expression(inner);
            let kind = VHIRKind::Event { edge, expr: expr_node };
            let edges = vec![expr_node];
            self.pool.alloc_node(kind, edges, *span)
        } else {
            // 如果不是 EventExpr，直接使用表达式作为事件（不带边沿）
            let expr_node = self.build_expression(expr);
            let kind = VHIRKind::Event { edge: None, expr: expr_node };
            self.pool.alloc_node(kind, vec![expr_node], expr.span())
        }
    }

    // ========================================================================
    // 表达式构建
    // ========================================================================

    fn build_expression(&mut self, expr: &AstExpr) -> NodeId {
        let span = expr.span();
        match expr {
            AstExpr::LiteralInt {
                value,
                width: _,
                signed: _,
                base: _,
                span,
            } => {
                let val = value.parse::<u64>().unwrap_or(0);
                let kind = VHIRKind::Const { value: ConstValue::Int(val) };
                self.pool.alloc_node(kind, vec![], *span)
            }
            AstExpr::LiteralReal { value, span } => {
                let kind = VHIRKind::Const { value: ConstValue::Real(*value) };
                self.pool.alloc_node(kind, vec![], *span)
            }
            AstExpr::LiteralString { value, span } => {
                let kind =
                    VHIRKind::Const { value: ConstValue::String(*value) };
                self.pool.alloc_node(kind, vec![], *span)
            }
            AstExpr::Identifier { name, span } => {
                let kind = VHIRKind::VarRef { symbol: *name };
                self.pool.alloc_node(kind, vec![], *span)
            }
            AstExpr::UnaryOp { op, operand, span } => {
                let operand_node = self.build_expression(operand);
                let op_kind = self.convert_unary_op(*op);
                let kind =
                    VHIRKind::UnaryOp { op: op_kind, operand: operand_node };
                let edges = vec![operand_node];
                self.pool.alloc_node(kind, edges, *span)
            }
            AstExpr::BinaryOp { op, left, right, span } => {
                let left_node = self.build_expression(left);
                let right_node = self.build_expression(right);
                let op_kind = self.convert_binary_op(*op);
                let kind = VHIRKind::BinaryOp {
                    op: op_kind,
                    lhs: left_node,
                    rhs: right_node,
                };
                let edges = vec![left_node, right_node];
                self.pool.alloc_node(kind, edges, *span)
            }
            AstExpr::Conditional { cond, then_expr, else_expr, span } => {
                let cond_node = self.build_expression(cond);
                let true_node = self.build_expression(then_expr);
                let false_node = self.build_expression(else_expr);
                let kind = VHIRKind::Conditional {
                    cond: cond_node,
                    true_val: true_node,
                    false_val: false_node,
                };
                let edges = vec![cond_node, true_node, false_node];
                self.pool.alloc_node(kind, edges, *span)
            }
            AstExpr::MemberAccess { object, field, span } => {
                let object_node = self.build_expression(object);
                let kind = VHIRKind::MemberAccess {
                    object: object_node,
                    field: *field,
                };
                let edges = vec![object_node];
                self.pool.alloc_node(kind, edges, *span)
            }
            AstExpr::Index { array, index, span } => {
                let array_node = self.build_expression(array);
                let index_node = self.build_expression(index);
                let kind =
                    VHIRKind::Index { array: array_node, index: index_node };
                let edges = vec![array_node, index_node];
                self.pool.alloc_node(kind, edges, *span)
            }
            AstExpr::Call { func, args, span } => {
                let func_node = self.build_expression(func);
                let mut arg_nodes = Vec::new();
                for arg in *args {
                    arg_nodes.push(self.build_expression(arg));
                }
                let args_clone = arg_nodes.clone();
                let kind = VHIRKind::Call { func: func_node, args: args_clone };
                let edges = std::iter::once(func_node)
                    .chain(arg_nodes)
                    .collect::<Vec<_>>(); // arg_nodes 没被 move
                self.pool.alloc_node(kind, edges, *span)
            }
            AstExpr::SystemCall { name, args, span } => {
                let mut arg_nodes = Vec::new();
                for arg in *args {
                    arg_nodes.push(self.build_expression(arg));
                }
                let args_clone = arg_nodes.clone();
                let kind =
                    VHIRKind::SystemCall { name: *name, args: args_clone };
                let edges = arg_nodes; // arg_nodes 已经被 clone 给 kind 了，这里直接消费
                self.pool.alloc_node(kind, edges, *span)
            }
            AstExpr::Concatenate { elems, span } => {
                let mut elem_nodes = Vec::new();
                for elem in *elems {
                    elem_nodes.push(self.build_expression(elem));
                }
                let elems_clone = elem_nodes.clone();
                let kind = VHIRKind::Concatenate { elems: elems_clone };
                let edges = elem_nodes;
                self.pool.alloc_node(kind, edges, *span)
            }
            AstExpr::Replicate { count, expr, span } => {
                let count_node = self.build_expression(count);
                let expr_node = self.build_expression(expr);
                let kind =
                    VHIRKind::Replicate { count: count_node, expr: expr_node };
                let edges = vec![count_node, expr_node];
                self.pool.alloc_node(kind, edges, *span)
            }
            AstExpr::Cast { ty, expr, span } => {
                let _ty_id = self.get_type_id(ty);
                let expr_node = self.build_expression(expr);
                let kind = VHIRKind::Cast { ty: _ty_id, expr: expr_node };
                let edges = vec![expr_node];
                self.pool.alloc_node(kind, edges, *span)
            }
            AstExpr::Inside { expr, set, span } => {
                let expr_node = self.build_expression(expr);
                let mut set_nodes = Vec::new();
                for item in *set {
                    set_nodes.push(self.build_expression(item));
                }
                let set_clone = set_nodes.clone();
                let kind = VHIRKind::Inside { expr: expr_node, set: set_clone };
                let mut edges = vec![expr_node];
                edges.extend(set_nodes);
                self.pool.alloc_node(kind, edges, *span)
            }
            AstExpr::Dist { expr, dist_list, span } => {
                let expr_node = self.build_expression(expr);
                let mut item_nodes = Vec::new();
                for item in *dist_list {
                    let value_node = self.build_expression(item.expr);
                    // 直接是 &AstExpr，不是 Option
                    let weight_node = self.build_expression(item.weight);
                    let dist_item_kind = VHIRKind::DistItem {
                        value: value_node,
                        // VHIR 里用 Option 保留灵活性
                        weight: Some(weight_node),
                    };
                    let dist_item_node = self.pool.alloc_node(
                        dist_item_kind,
                        vec![value_node, weight_node],
                        item.span,
                    );
                    item_nodes.push(dist_item_node);
                }
                let items_clone = item_nodes.clone();
                let kind =
                    VHIRKind::Dist { expr: expr_node, items: items_clone };
                let mut edges = vec![expr_node];
                edges.extend(item_nodes);
                self.pool.alloc_node(kind, edges, *span)
            }
            AstExpr::SeqDelay { left, delay, right, span } => {
                let left_node = self.build_expression(left);
                let delay_node = self.build_expression(delay);
                let right_node = self.build_expression(right);
                let kind = VHIRKind::SeqDelay {
                    left: left_node,
                    delay: delay_node,
                    right: right_node,
                };
                let edges = vec![left_node, delay_node, right_node];
                self.pool.alloc_node(kind, edges, *span)
            }
            _ => {
                let kind = VHIRKind::Const { value: ConstValue::Int(0) };
                self.pool.alloc_node(kind, vec![], span)
            }
        }
    }

    // ========================================================================
    // 事件构建
    // ========================================================================

    fn build_event(&mut self, event: &AstEvent) -> NodeId {
        let expr_node = self.build_expression(event.expr);
        let edge = event.edge.map(|e| match e {
            AstEdgeKind::Posedge => vhir::node::EdgeKind::Posedge,
            AstEdgeKind::Negedge => vhir::node::EdgeKind::Negedge,
            AstEdgeKind::Edge => vhir::node::EdgeKind::Edge,
        });
        let kind = VHIRKind::Event { edge, expr: expr_node };
        let edges = vec![expr_node];
        self.pool.alloc_node(kind, edges, event.span)
    }

    // ========================================================================
    // Generate 展开
    // ========================================================================

    fn build_generate(&mut self, r#gen: &AstDecl) -> Option<Vec<NodeId>> {
        match r#gen {
            AstDecl::Generate { items, span: _ } => {
                let mut gen_nodes = Vec::new();
                for item in *items {
                    match item {
                        AstGenItem::Decl(decl, _) => {
                            if let Some(node) = self.build_decl(decl) {
                                gen_nodes.push(node);
                            }
                        }
                        AstGenItem::Stmt(stmt, _) => {
                            gen_nodes.push(self.build_statement(stmt));
                        }
                        AstGenItem::Generate(gen_decl, _) => {
                            if let Some(nodes) = self.build_generate(gen_decl) {
                                gen_nodes.extend(nodes);
                            }
                        }
                        _ => {}
                    }
                }
                Some(gen_nodes)
            }
            _ => None,
        }
    }

    // ========================================================================
    // 操作符转换
    // ========================================================================

    fn convert_binary_op(
        &self,
        op: crate::ast::expr::BinaryOp,
    ) -> BinaryOpKind {
        use crate::ast::expr::BinaryOp as AstOp;
        match op {
            AstOp::Add => BinaryOpKind::Add,
            AstOp::Sub => BinaryOpKind::Sub,
            AstOp::Mul => BinaryOpKind::Mul,
            AstOp::Div => BinaryOpKind::Div,
            AstOp::Mod => BinaryOpKind::Mod,
            AstOp::Power => BinaryOpKind::Power,
            AstOp::LShift => BinaryOpKind::LShift,
            AstOp::RShift => BinaryOpKind::RShift,
            AstOp::ArithLShift => BinaryOpKind::ArithLShift,
            AstOp::ArithRShift => BinaryOpKind::ArithRShift,
            AstOp::Eq => BinaryOpKind::Eq,
            AstOp::Neq => BinaryOpKind::Neq,
            AstOp::WildcardEq => BinaryOpKind::WildcardEq,
            AstOp::WildcardNeq => BinaryOpKind::WildcardNeq,
            AstOp::Lt => BinaryOpKind::Lt,
            AstOp::Gt => BinaryOpKind::Gt,
            AstOp::Le => BinaryOpKind::Le,
            AstOp::Ge => BinaryOpKind::Ge,
            AstOp::CaseEq => BinaryOpKind::CaseEq,
            AstOp::CaseNeq => BinaryOpKind::CaseNeq,
            AstOp::WildcardCaseEq => BinaryOpKind::WildcardEq,
            AstOp::WildcardCaseNeq => BinaryOpKind::WildcardNeq,
            AstOp::LogicalAnd => BinaryOpKind::LogicalAnd,
            AstOp::LogicalOr => BinaryOpKind::LogicalOr,
            AstOp::BitAnd => BinaryOpKind::BitAnd,
            AstOp::BitOr => BinaryOpKind::BitOr,
            AstOp::BitXor => BinaryOpKind::BitXor,
            AstOp::BitXnor => BinaryOpKind::BitXnor,
            AstOp::Inside => BinaryOpKind::Inside,
            AstOp::Dist => BinaryOpKind::Dist,
            AstOp::Matches => BinaryOpKind::Matches,
            AstOp::Implication => BinaryOpKind::Implication,
            AstOp::Equivalence => BinaryOpKind::Equivalence,
        }
    }

    fn convert_unary_op(&self, op: crate::ast::expr::UnaryOp) -> UnaryOpKind {
        use crate::ast::expr::UnaryOp as AstOp;
        match op {
            AstOp::Plus => UnaryOpKind::Plus,
            AstOp::Minus => UnaryOpKind::Minus,
            AstOp::LogicalNot => UnaryOpKind::LogicalNot,
            AstOp::BitNot => UnaryOpKind::BitNot,
            AstOp::BitAnd => UnaryOpKind::BitAnd,
            AstOp::BitNand => UnaryOpKind::BitNand,
            AstOp::BitOr => UnaryOpKind::BitOr,
            AstOp::BitNor => UnaryOpKind::BitNor,
            AstOp::BitXor => UnaryOpKind::BitXor,
            AstOp::BitXnor => UnaryOpKind::BitXnor,
            AstOp::ReductionAnd => UnaryOpKind::BitAnd,
            AstOp::ReductionOr => UnaryOpKind::BitOr,
            AstOp::ReductionXor => UnaryOpKind::BitXor,
        }
    }
}
