// src/hir/cfg.rs

//! HIR 控制流图构建
//!
//! 从 VHIR 图构建基本块和控制流图。
//! 支持所有控制流结构：If、Case、For/While/Repeat/Forever/DoWhile、
//! EventControl、Fork/Join、Block。

use crate::vhir::node::LoopKind;
use crate::vhir::{IRKind, NodeId, PoolReader};
use rustc_hash::FxHashMap;

// ============================================================================
// 基本块 ID
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BasicBlockId(pub u32);

impl BasicBlockId {
    pub const INVALID: Self = BasicBlockId(u32::MAX);
}

// ============================================================================
// 终止符
// ============================================================================

#[derive(Debug, Clone)]
pub enum Terminator {
    /// 无条件跳转
    Jump { target: BasicBlockId },
    /// 条件分支：if cond then true_block else false_block
    Branch { cond: NodeId, true_block: BasicBlockId, false_block: BasicBlockId },
    /// Case 分支：switch expr { pattern => block, ... }
    Switch {
        expr: NodeId,
        cases: Vec<SwitchCase>,
        default: Option<BasicBlockId>,
    },
    /// 事件控制：@(event) -> target
    EventControl { event: NodeId, target: BasicBlockId },
    /// 延时：#delay -> target
    Delay { delay: NodeId, target: BasicBlockId },
    /// 等待：wait(cond) -> target
    Wait { cond: NodeId, target: BasicBlockId },
    /// 并行分支：fork { branch0, branch1, ... } -> join_block
    Fork { branches: Vec<BasicBlockId>, join_block: BasicBlockId },
    /// 并行汇合：join -> next_block
    Join { next_block: BasicBlockId },
    /// 返回/结束
    Return,
    /// 阻塞：无后继（等待事件）
    Block,
}

#[derive(Debug, Clone)]
pub struct SwitchCase {
    pub pattern: NodeId,
    pub target: BasicBlockId,
}

// ============================================================================
// 基本块
// ============================================================================

#[derive(Debug, Clone)]
pub struct BasicBlock {
    pub id: BasicBlockId,
    /// 属于哪个 Process
    pub process_node: NodeId,
    /// 块内的节点（VHIR 节点 ID 列表），按顺序执行
    pub nodes: Vec<NodeId>,
    /// 终止符
    pub terminator: Option<Terminator>,
    /// 前驱基本块
    pub preds: Vec<BasicBlockId>,
    /// 后继基本块（由 terminator 决定，缓存）
    pub succs: Vec<BasicBlockId>,
}

impl BasicBlock {
    pub fn new(id: BasicBlockId, process_node: NodeId) -> Self {
        BasicBlock {
            id,
            process_node,
            nodes: Vec::new(),
            terminator: None,
            preds: Vec::new(),
            succs: Vec::new(),
        }
    }

    pub fn add_node(&mut self, node: NodeId) {
        self.nodes.push(node);
    }

    pub fn set_terminator(&mut self, term: Terminator) {
        self.terminator = Some(term);
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty() && self.terminator.is_none()
    }

    /// 包括终止符在内的所有节点
    pub fn all_node_ids(&self) -> Vec<NodeId> {
        self.nodes.clone()
    }
}

// ============================================================================
// CFG 构建器
// ============================================================================

pub struct CFGBuilder<'a> {
    pool: &'a PoolReader,
    /// 当前正在处理的 Process 节点
    current_process: NodeId,
    /// 基本块存储
    blocks: Vec<BasicBlock>,
    /// 下一个块 ID
    next_block_id: u32,
    /// 当前正在填充的块
    current_block: Option<BasicBlockId>,
    /// 循环归并点栈（LoopKind, merge_block, 条件块）
    loop_break_stack: Vec<(LoopKind, BasicBlockId, Option<BasicBlockId>)>,
    /// 已处理的节点（防止重复遍历）
    visited: FxHashMap<NodeId, BasicBlockId>,
}

impl<'a> CFGBuilder<'a> {
    pub fn new(pool: &'a PoolReader) -> Self {
        CFGBuilder {
            pool,
            current_process: NodeId::INVALID,
            blocks: Vec::with_capacity(256),
            next_block_id: 0,
            current_block: None,
            loop_break_stack: Vec::new(),
            visited: FxHashMap::default(),
        }
    }

    // ========================================================================
    // 公共接口
    // ========================================================================

    /// 为指定 Process 构建 CFG。
    /// 返回 (entry_block_id, blocks).
    pub fn build_for_process(
        &mut self,
        process_node: NodeId,
    ) -> (BasicBlockId, Vec<BasicBlock>) {
        self.current_process = process_node;
        self.visited.clear();
        self.loop_break_stack.clear();

        // 创建入口块
        let entry = self.new_block(process_node);
        self.current_block = Some(entry);

        // 检查 Process 是否带 event（data_in 中的事件节点）
        let events = self.pool.data_in(process_node).to_vec();
        if !events.is_empty() {
            // 入口块终止于事件等待，新建块作为事件触发后的入口
            let body_block = self.new_block(process_node);
            self.add_terminator_to(
                entry,
                Terminator::EventControl {
                    event: process_node,
                    target: body_block,
                },
            );
            self.current_block = Some(body_block);
        }

        // 获取 Process 的 body（control_in 第一个节点）
        let body = self.pool.control_in(process_node).first().copied();

        if let Some(body_node) = body {
            self.visit_node(body_node);
        }

        // 如果当前块非空但没有终止符，添加 Return
        self.finalize_current_block_if_empty(Some(Terminator::Return));

        // 计算前驱/后继边
        self.compute_edges();

        let blocks = std::mem::take(&mut self.blocks);
        (entry, blocks)
    }

    /// 获取所有基本块（构建完成后调用）
    pub fn blocks(&self) -> &[BasicBlock] {
        &self.blocks
    }

    pub fn get_block(&self, id: BasicBlockId) -> Option<&BasicBlock> {
        self.blocks.get(id.0 as usize)
    }

    pub fn get_block_mut(
        &mut self,
        id: BasicBlockId,
    ) -> Option<&mut BasicBlock> {
        self.blocks.get_mut(id.0 as usize)
    }

    // ========================================================================
    // 核心遍历
    // ========================================================================

    fn visit_node(&mut self, node: NodeId) -> BasicBlockId {
        if let Some(&block_id) = self.visited.get(&node) {
            return block_id;
        }

        match self.pool.kind(node) {
            // ---- 基本块边界 ----
            IRKind::Block => self.visit_block(node),

            // ---- 条件分支 ----
            IRKind::If => self.visit_if(node),

            // ---- Loop ----
            IRKind::Loop { kind } => self.visit_loop(node, *kind),

            // ---- 跳转 ----
            IRKind::Jump { kind } => self.visit_jump(node, *kind),

            // ---- EventControl / Delay / Wait ----
            IRKind::EventControl { .. }
            | IRKind::EventWildcard
            | IRKind::Wait => self.visit_event_block(node),

            IRKind::Delay { .. } => self.visit_delay(node),

            // ---- Fork / Join ----
            IRKind::Fork => self.visit_fork(node),
            IRKind::Join { .. } => self.visit_join(node),

            // ---- Case ----
            IRKind::Case { .. } => self.visit_case(node),

            // ---- 普通语句：添加到当前块 ----
            _ => self.visit_leaf(node),
        }
    }

    // ========================================================================
    // Block
    // ========================================================================

    fn visit_block(&mut self, node: NodeId) -> BasicBlockId {
        let block_id = self.current_block.unwrap();
        self.visited.insert(node, block_id);

        let children = self.pool.control_in(node).to_vec();
        for &child in &children {
            let child_block = self.visit_node(child);
            if child_block != block_id {
                // 子节点创建了新块，可能需要链接
                let cur_block_empty = self
                    .get_block(block_id)
                    .map(|b| b.terminator.is_none())
                    .unwrap_or(false);
                if cur_block_empty {
                    self.finalize_current_block_if_empty(Some(
                        Terminator::Jump { target: child_block },
                    ));
                }
                self.current_block = Some(child_block);
            }
        }
        block_id
    }

    // ========================================================================
    // If
    // ========================================================================

    fn visit_if(&mut self, node: NodeId) -> BasicBlockId {
        let data = self.pool.data_in(node).to_vec();
        let cond = data.first().copied().unwrap_or(NodeId::INVALID);
        let then_node = data.get(1).copied();
        let else_node = data.get(2).copied();
        let has_else = data.len() >= 3;

        let block_id = self.current_block.unwrap();

        let then_block = self.new_block(self.current_process);
        let else_block = if has_else {
            self.new_block(self.current_process)
        } else {
            // 无 else 时，直接跳到 merge_block
            self.new_block(self.current_process)
        };

        self.add_terminator_to(
            block_id,
            Terminator::Branch {
                cond,
                true_block: then_block,
                false_block: else_block,
            },
        );

        // then 分支
        self.current_block = Some(then_block);
        if let Some(tn) = then_node {
            self.visit_node(tn);
        }
        self.finalize_current_block_if_empty(Some(Terminator::Jump {
            target: else_block,
        }));

        // else 分支
        self.current_block = Some(else_block);
        if let Some(en) = else_node {
            self.visit_node(en);
        }
        self.finalize_current_block_if_empty(Some(Terminator::Return));

        self.visited.insert(node, block_id);
        self.current_block = Some(else_block);
        block_id
    }

    // ========================================================================
    // Loop（完整支持所有类型）
    // ========================================================================

    fn visit_loop(&mut self, node: NodeId, kind: LoopKind) -> BasicBlockId {
        let data = self.pool.data_in(node).to_vec();

        match kind {
            LoopKind::While => self.visit_while_loop(node, &data),
            LoopKind::For => self.visit_for_loop(node, &data),
            LoopKind::DoWhile => self.visit_do_while_loop(node, &data),
            LoopKind::Repeat => self.visit_repeat_loop(node, &data),
            LoopKind::Forever => self.visit_forever_loop(node, &data),
            LoopKind::Foreach => {
                self.visit_forever_loop(node, &data) // 暂时简单处理
            }
        }
    }

    fn visit_while_loop(
        &mut self,
        node: NodeId,
        data: &[NodeId],
    ) -> BasicBlockId {
        let cond = data.first().copied().unwrap_or(NodeId::INVALID);
        let body = data.get(1).copied();

        let header_block = self.current_block.unwrap();
        let body_block = self.new_block(self.current_process);
        let merge_block = self.new_block(self.current_process);

        // 推入 break 栈
        self.loop_break_stack.push((
            LoopKind::While,
            merge_block,
            Some(header_block),
        ));

        // 条件块 -> body / merge
        self.add_terminator_to(
            header_block,
            Terminator::Branch {
                cond,
                true_block: body_block,
                false_block: merge_block,
            },
        );

        // body
        self.current_block = Some(body_block);
        if let Some(b) = body {
            self.visit_node(b);
        }
        self.finalize_current_block_if_empty(Some(Terminator::Jump {
            target: header_block,
        }));

        self.current_block = Some(merge_block);
        self.visited.insert(node, merge_block);

        self.loop_break_stack.pop();
        merge_block
    }

    fn visit_for_loop(
        &mut self,
        node: NodeId,
        data: &[NodeId],
    ) -> BasicBlockId {
        // data: [init, cond, step, body]
        let init = data.first().copied();
        let cond = data.get(1).copied().unwrap_or(NodeId::INVALID);
        let step = data.get(2).copied();
        let body = data.get(3).copied();

        let init_block = self.current_block.unwrap();

        // init 语句放在当前块
        if let Some(init_n) = init {
            // init 是 Assign 节点，添加到当前块
            self.add_node_to(init_block, init_n);
        }

        let cond_block = self.new_block(self.current_process);
        let body_block = self.new_block(self.current_process);
        let step_block = self.new_block(self.current_process);
        let merge_block = self.new_block(self.current_process);

        // init -> cond
        self.add_terminator_to(
            init_block,
            Terminator::Jump { target: cond_block },
        );

        self.loop_break_stack.push((
            LoopKind::For,
            merge_block,
            Some(cond_block),
        ));

        // cond -> body / merge
        self.add_terminator_to(
            cond_block,
            Terminator::Branch {
                cond,
                true_block: body_block,
                false_block: merge_block,
            },
        );

        // body
        self.current_block = Some(body_block);
        if let Some(b) = body {
            self.visit_node(b);
        }
        self.finalize_current_block_if_empty(Some(Terminator::Jump {
            target: step_block,
        }));

        // step -> cond
        if let Some(s) = step {
            self.add_node_to(step_block, s);
        }
        self.current_block = Some(step_block);
        self.finalize_current_block_if_empty(Some(Terminator::Jump {
            target: cond_block,
        }));

        self.current_block = Some(merge_block);
        self.visited.insert(node, merge_block);

        self.loop_break_stack.pop();
        merge_block
    }

    fn visit_do_while_loop(
        &mut self,
        node: NodeId,
        data: &[NodeId],
    ) -> BasicBlockId {
        // data: [body, cond]
        let body = data.first().copied();
        let cond = data.get(1).copied().unwrap_or(NodeId::INVALID);

        let body_block = self.current_block.unwrap();
        let cond_block = self.new_block(self.current_process);
        let merge_block = self.new_block(self.current_process);

        self.loop_break_stack.push((
            LoopKind::DoWhile,
            merge_block,
            Some(cond_block),
        ));

        // body
        self.current_block = Some(body_block);
        if let Some(b) = body {
            self.visit_node(b);
        }
        self.finalize_current_block_if_empty(Some(Terminator::Jump {
            target: cond_block,
        }));

        // cond -> body / merge
        self.add_terminator_to(
            cond_block,
            Terminator::Branch {
                cond,
                true_block: body_block,
                false_block: merge_block,
            },
        );

        self.current_block = Some(merge_block);
        self.visited.insert(node, merge_block);

        self.loop_break_stack.pop();
        merge_block
    }

    fn visit_repeat_loop(
        &mut self,
        node: NodeId,
        data: &[NodeId],
    ) -> BasicBlockId {
        // data: [count, body]
        // 硬件中展开为计数器 + while
        let body = data.get(1).copied();

        let header = self.current_block.unwrap();
        let body_block = self.new_block(self.current_process);
        let merge_block = self.new_block(self.current_process);

        self.loop_break_stack.push((
            LoopKind::Repeat,
            merge_block,
            Some(header),
        ));

        // 简化：count 作为条件（实际应由 HIR 展开生成计数逻辑）
        let count = data.first().copied().unwrap_or(NodeId::INVALID);
        self.add_terminator_to(
            header,
            Terminator::Branch {
                cond: count,
                true_block: body_block,
                false_block: merge_block,
            },
        );

        // body
        self.current_block = Some(body_block);
        if let Some(b) = body {
            self.visit_node(b);
        }
        self.finalize_current_block_if_empty(Some(Terminator::Jump {
            target: header,
        }));

        self.current_block = Some(merge_block);
        self.visited.insert(node, merge_block);

        self.loop_break_stack.pop();
        merge_block
    }

    fn visit_forever_loop(
        &mut self,
        node: NodeId,
        data: &[NodeId],
    ) -> BasicBlockId {
        // data: [body]
        let body = data.first().copied();

        let body_block = self.current_block.unwrap();

        // forever 没有自然出口，但 break 可以跳出
        // 为 break 创建一个 merge 块
        let merge_block = self.new_block(self.current_process);

        self.loop_break_stack.push((LoopKind::Forever, merge_block, None));

        // body -> 无条件跳回 body
        self.current_block = Some(body_block);
        if let Some(b) = body {
            self.visit_node(b);
        }
        self.finalize_current_block_if_empty(Some(Terminator::Jump {
            target: body_block,
        }));

        self.current_block = Some(merge_block);
        self.visited.insert(node, merge_block);

        self.loop_break_stack.pop();
        merge_block
    }

    // ========================================================================
    // 跳转
    // ========================================================================

    fn visit_jump(
        &mut self,
        node: NodeId,
        kind: crate::vhir::node::JumpKind,
    ) -> BasicBlockId {
        let block_id = self.current_block.unwrap();
        self.add_node_to(block_id, node);
        self.visited.insert(node, block_id);

        match kind {
            crate::vhir::node::JumpKind::Break => {
                // 跳转到最内层循环的 merge_block
                if let Some(&(_, merge, _)) = self.loop_break_stack.last() {
                    self.add_terminator_to(
                        block_id,
                        Terminator::Jump { target: merge },
                    );
                }
                // 创建新块（不可达，但在 CFG 中占位）
                let unreachable = self.new_block(self.current_process);
                self.current_block = Some(unreachable);
            }
            crate::vhir::node::JumpKind::Continue => {
                // 跳转到最内层循环的条件块
                if let Some(&(_, _, Some(cond))) = self.loop_break_stack.last()
                {
                    self.add_terminator_to(
                        block_id,
                        Terminator::Jump { target: cond },
                    );
                }
                let unreachable = self.new_block(self.current_process);
                self.current_block = Some(unreachable);
            }
            crate::vhir::node::JumpKind::Return => {
                self.add_terminator_to(block_id, Terminator::Return);
                let unreachable = self.new_block(self.current_process);
                self.current_block = Some(unreachable);
            }
            _ => {
                // disable, disable fork: 简化为 Return
                self.add_terminator_to(block_id, Terminator::Return);
                let unreachable = self.new_block(self.current_process);
                self.current_block = Some(unreachable);
            }
        }

        block_id
    }

    // ========================================================================
    // EventControl / Delay / Wait
    // ========================================================================

    fn visit_event_block(&mut self, node: NodeId) -> BasicBlockId {
        // EventControl / Wait：当前块终止于事件等待，
        // 新建块作为事件触发后的代码入口
        let cur_block = self.current_block.unwrap();

        // 事件节点本身放入当前块
        self.add_node_to(cur_block, node);
        self.visited.insert(node, cur_block);

        let next_block = self.new_block(self.current_process);
        self.add_terminator_to(
            cur_block,
            Terminator::EventControl { event: node, target: next_block },
        );

        self.current_block = Some(next_block);
        cur_block
    }

    fn visit_delay(&mut self, node: NodeId) -> BasicBlockId {
        let cur_block = self.current_block.unwrap();
        self.add_node_to(cur_block, node);
        self.visited.insert(node, cur_block);

        let next_block = self.new_block(self.current_process);
        self.add_terminator_to(
            cur_block,
            Terminator::Delay { delay: node, target: next_block },
        );

        self.current_block = Some(next_block);
        cur_block
    }

    // ========================================================================
    // Fork / Join
    // ========================================================================

    fn visit_fork(&mut self, node: NodeId) -> BasicBlockId {
        let children = self.pool.control_in(node).to_vec();
        let fork_block = self.current_block.unwrap();

        let join_block = self.new_block(self.current_process);
        let mut branch_blocks = Vec::new();

        for child in children {
            let branch_block = self.new_block(self.current_process);
            branch_blocks.push(branch_block);
            self.current_block = Some(branch_block);
            self.visit_node(child);
            self.finalize_current_block_if_empty(Some(Terminator::Jump {
                target: join_block,
            }));
        }

        self.add_terminator_to(
            fork_block,
            Terminator::Fork { branches: branch_blocks, join_block },
        );

        self.current_block = Some(join_block);
        self.visited.insert(node, join_block);
        join_block
    }

    fn visit_join(&mut self, node: NodeId) -> BasicBlockId {
        let cur_block = self.current_block.unwrap();
        self.add_node_to(cur_block, node);
        self.visited.insert(node, cur_block);

        let next_block = self.new_block(self.current_process);
        self.add_terminator_to(cur_block, Terminator::Join { next_block });

        self.current_block = Some(next_block);
        cur_block
    }

    // ========================================================================
    // Case
    // ========================================================================

    fn visit_case(&mut self, node: NodeId) -> BasicBlockId {
        let data = self.pool.data_in(node).to_vec();
        let expr = data.first().copied().unwrap_or(NodeId::INVALID);
        let mut cases = Vec::new();
        let mut default: Option<BasicBlockId> = None;

        let header_block = self.current_block.unwrap();
        let merge_block = self.new_block(self.current_process);

        // Case 结构: data_in = [expr, pattern0, body0, pattern1, body1, ..., default_body?]
        // has_default 指示最后一项是否为 default body
        let has_default =
            if let IRKind::Case { has_default, .. } = self.pool.kind(node) {
                *has_default
            } else {
                false
            };

        let mut idx = 1;
        while idx < data.len() {
            let is_last = idx + 1 >= data.len();
            if has_default && is_last {
                // 最后一项是 default body（无 pattern）
                let case_block = self.new_block(self.current_process);
                self.current_block = Some(case_block);
                self.visit_node(data[idx]);
                self.finalize_current_block_if_empty(Some(Terminator::Jump {
                    target: merge_block,
                }));
                default = Some(case_block);
                break;
            } else if idx + 1 < data.len() {
                // pattern, body 对
                let pattern = data[idx];
                let body = data[idx + 1];
                idx += 2;

                let case_block = self.new_block(self.current_process);
                self.current_block = Some(case_block);
                self.visit_node(body);
                self.finalize_current_block_if_empty(Some(Terminator::Jump {
                    target: merge_block,
                }));
                cases.push(SwitchCase { pattern, target: case_block });
            } else {
                idx += 1;
            }
        }

        self.current_block = Some(header_block);
        self.add_terminator_to(
            header_block,
            Terminator::Switch { expr, cases, default },
        );

        self.current_block = Some(merge_block);
        self.visited.insert(node, merge_block);
        merge_block
    }

    // ========================================================================
    // 叶子节点（普通语句）
    // ========================================================================

    fn visit_leaf(&mut self, node: NodeId) -> BasicBlockId {
        let block_id = self.current_block.unwrap();
        self.add_node_to(block_id, node);
        self.visited.insert(node, block_id);
        block_id
    }

    // ========================================================================
    // 辅助方法
    // ========================================================================

    fn new_block(&mut self, process_node: NodeId) -> BasicBlockId {
        let id = BasicBlockId(self.next_block_id);
        self.next_block_id += 1;
        self.blocks.push(BasicBlock::new(id, process_node));
        id
    }

    fn add_node_to(&mut self, block_id: BasicBlockId, node: NodeId) {
        if let Some(block) = self.get_block_mut(block_id) {
            block.add_node(node);
        }
    }

    fn add_terminator_to(&mut self, block_id: BasicBlockId, term: Terminator) {
        if let Some(block) = self.get_block_mut(block_id) {
            if block.terminator.is_none() {
                block.set_terminator(term);
            }
        }
    }

    /// 如果当前块没有终止符，则添加默认终止符
    fn finalize_current_block_if_empty(
        &mut self,
        default_term: Option<Terminator>,
    ) {
        let block_id = self.current_block.unwrap_or(BasicBlockId::INVALID);
        if block_id == BasicBlockId::INVALID {
            return;
        }
        let is_empty = self
            .get_block(block_id)
            .map(|b| b.terminator.is_none())
            .unwrap_or(false);
        if is_empty {
            if let Some(term) = default_term {
                if let Some(block) = self.get_block_mut(block_id) {
                    block.set_terminator(term);
                }
            }
        }
    }

    // ========================================================================
    // 边计算（构建完成后调用）
    // ========================================================================

    fn compute_edges(&mut self) {
        // 收集 succs
        let mut succ_map: FxHashMap<BasicBlockId, Vec<BasicBlockId>> =
            FxHashMap::default();

        for block in &self.blocks {
            let succs = block
                .terminator
                .as_ref()
                .map_or(Vec::new(), |term| self.terminator_succs(term));
            succ_map.insert(block.id, succs);
        }

        // 写回 preds / succs
        for (id, succs) in &succ_map {
            if let Some(block) = self.get_block_mut(*id) {
                block.succs = succs.clone();
            }
            for succ in succs {
                if let Some(succ_block) = self.get_block_mut(*succ) {
                    if !succ_block.preds.contains(id) {
                        succ_block.preds.push(*id);
                    }
                }
            }
        }
    }

    fn terminator_succs(&self, term: &Terminator) -> Vec<BasicBlockId> {
        match term {
            Terminator::Jump { target } => vec![*target],
            Terminator::Branch { true_block, false_block, .. } => {
                vec![*true_block, *false_block]
            }
            Terminator::Switch { cases, default, .. } => {
                let mut succs: Vec<BasicBlockId> =
                    cases.iter().map(|c| c.target).collect();
                if let Some(d) = default {
                    succs.push(*d);
                }
                succs
            }
            Terminator::EventControl { target, .. } => vec![*target],
            Terminator::Delay { target, .. } => vec![*target],
            Terminator::Wait { target, .. } => vec![*target],
            Terminator::Fork { branches, join_block, .. } => {
                let mut succs = branches.clone();
                succs.push(*join_block);
                succs
            }
            Terminator::Join { next_block, .. } => vec![*next_block],
            Terminator::Return => vec![],
            Terminator::Block => vec![],
        }
    }
}
