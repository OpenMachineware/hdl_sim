// src/hir/cfg.rs

//! HIR 控制流图构建
//!
//! 从 VHIR 图构建基本块和控制流图

use crate::vhir::{NodeId, VHIRKind, VHIRPool};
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
    /// 条件分支: if cond then true_block else false_block
    Branch { cond: NodeId, true_block: BasicBlockId, false_block: BasicBlockId },
    /// Case 分支: switch expr { pattern => block, ... }
    Switch {
        expr: NodeId,
        cases: Vec<SwitchCase>,
        default: Option<BasicBlockId>,
    },
    /// 事件控制: @(event) -> target
    EventControl { event: NodeId, target: BasicBlockId },
    /// 延时: #delay -> target
    Delay { delay: NodeId, target: BasicBlockId },
    /// 等待: wait(cond) -> target
    Wait { cond: NodeId, target: BasicBlockId },
    /// 并行分支: fork { branch0, branch1, ... } -> join_block
    Fork { branches: Vec<BasicBlockId>, join_block: BasicBlockId },
    /// 并行汇合: join -> next_block
    Join { next_block: BasicBlockId },
    /// 返回/结束
    Return,
    /// 阻塞: 无后继（等待事件）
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
}

// ============================================================================
// CFG 构建器
// ============================================================================

pub struct CFGBuilder<'a> {
    pool: &'a VHIRPool,
    /// 当前正在处理的 Process 节点
    current_process: NodeId,
    /// 基本块存储
    blocks: Vec<BasicBlock>,
    /// 下一个块 ID
    next_block_id: u32,
    /// 当前正在填充的块
    current_block: Option<BasicBlockId>,
    /// 已处理的节点（防止重复遍历）
    visited: FxHashMap<NodeId, BasicBlockId>,
}

impl<'a> CFGBuilder<'a> {
    pub fn new(pool: &'a VHIRPool) -> Self {
        CFGBuilder {
            pool,
            current_process: NodeId::INVALID,
            blocks: Vec::with_capacity(256),
            next_block_id: 0,
            current_block: None,
            visited: FxHashMap::default(),
        }
    }

    // ========================================================================
    // 公共接口
    // ========================================================================

    /// 为指定 Process 构建 CFG
    pub fn build_for_process(&mut self, process_node: NodeId) -> BasicBlockId {
        self.current_process = process_node;
        self.visited.clear();

        // 创建入口块
        let entry = self.new_block(process_node);
        self.current_block = Some(entry);

        // 获取 Process 的 body（control_in 第一个节点）
        let body = self.pool.control_in(process_node).first().copied();

        if let Some(body_node) = body {
            self.visit_node(body_node);
        }

        // 如果当前块非空但没有终止符，添加 Return
        self.finalize_current_block(terminator_if_empty(Some(
            Terminator::Return,
        )));

        entry
    }

    /// 获取所有基本块
    pub fn blocks(&self) -> &[BasicBlock] {
        &self.blocks
    }

    /// 获取基本块
    pub fn get_block(&self, id: BasicBlockId) -> Option<&BasicBlock> {
        self.blocks.get(id.0 as usize)
    }

    /// 获取基本块（可变）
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
        // 如果已访问，返回所在块
        if let Some(&block_id) = self.visited.get(&node) {
            return block_id;
        }

        match self.pool.kind(node) {
            // =================================================================
            // 基本块边界
            // =================================================================
            VHIRKind::Block => {
                // Block 是基本块边界：把子节点放到同一个块中
                let block_id = self.current_block.unwrap();
                let children = self.pool.control_in(node);
                self.visited.insert(node, block_id);

                for &child in children {
                    // 子节点可能分裂出新的块，但 Block 本身不分裂
                    // 用 visit_node 处理子节点，它们会添加到当前块或创建新块
                    let child_block = self.visit_node(child);
                    // 如果子节点创建了新块，需要链接当前块到子块
                    if child_block != block_id {
                        let child_block_terminator = self
                            .get_block_mut(block_id)
                            .and_then(|b| b.terminator.clone());
                        if child_block_terminator.is_none() {
                            // 当前块没有终止符，添加跳转到子块
                            self.finalize_current_block(Some(
                                Terminator::Jump { target: child_block },
                            ));
                            self.current_block = Some(child_block);
                            self.visited.insert(node, child_block);
                        }
                    }
                }
                block_id
            }

            // =================================================================
            // 条件分支
            // =================================================================
            VHIRKind::If => {
                let data = self.pool.data_in(node);
                let cond = data.first().copied().unwrap_or(NodeId::INVALID);
                let then_node = data.get(1).copied();
                let else_node = data.get(2).copied();

                let block_id = self.current_block.unwrap();

                // 完成当前块（条件）
                let then_block = self.new_block(self.current_process);
                let else_block = self.new_block(self.current_process);

                self.finalize_current_block(Some(Terminator::Branch {
                    cond,
                    true_block: then_block,
                    false_block: else_block,
                }));

                // 处理 then 分支
                self.current_block = Some(then_block);
                if let Some(then_n) = then_node {
                    self.visit_node(then_n);
                }
                self.finalize_current_block(terminator_if_empty(Some(
                    Terminator::Jump { target: else_block },
                )));

                // 处理 else 分支
                self.current_block = Some(else_block);
                if let Some(else_n) = else_node {
                    self.visit_node(else_n);
                }
                self.finalize_current_block(terminator_if_empty(Some(
                    Terminator::Return,
                )));

                self.current_block = Some(block_id);
                self.visited.insert(node, block_id);
                block_id
            }

            // =================================================================
            // Loop
            // =================================================================
            VHIRKind::Loop { kind } => {
                let data = self.pool.data_in(node);
                let block_id = self.current_block.unwrap();

                match kind {
                    crate::vhir::node::LoopKind::While => {
                        let cond =
                            data.first().copied().unwrap_or(NodeId::INVALID);
                        let body = data.get(1).copied();

                        let body_block = self.new_block(self.current_process);
                        let merge_block = self.new_block(self.current_process);

                        // 条件块
                        self.finalize_current_block(Some(Terminator::Branch {
                            cond,
                            true_block: body_block,
                            false_block: merge_block,
                        }));

                        // body
                        self.current_block = Some(body_block);
                        if let Some(body_n) = body {
                            self.visit_node(body_n);
                        }
                        self.finalize_current_block(Some(Terminator::Jump {
                            target: block_id,
                        }));

                        self.current_block = Some(merge_block);
                        self.visited.insert(node, merge_block);
                        merge_block
                    }
                    _ => {
                        // 其他循环类型简化处理
                        block_id
                    }
                }
            }

            // =================================================================
            // 终止节点：添加到当前块，不分裂
            // =================================================================
            _ => {
                let block_id = self.current_block.unwrap();
                if let Some(block) = self.get_block_mut(block_id) {
                    block.add_node(node);
                }
                self.visited.insert(node, block_id);
                block_id
            }
        }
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

    fn finalize_current_block(
        &mut self,
        default_terminator: Option<Terminator>,
    ) {
        let block_id = self.current_block.unwrap_or(BasicBlockId::INVALID);
        if block_id == BasicBlockId::INVALID {
            return;
        }

        // 如果块是空的且没有终止符，添加默认终止符
        let block = self.get_block_mut(block_id).unwrap();
        if block.terminator.is_none() {
            if let Some(term) = default_terminator {
                block.set_terminator(term);
            }
        }
    }

    /// 构建完成后调用，计算所有块的 preds/succs
    pub fn compute_edges(&mut self) {
        let blocks: Vec<BasicBlock> = self.blocks.clone();
        #[allow(unused_variables)]
        let block_ids: Vec<BasicBlockId> =
            blocks.iter().map(|b| b.id).collect();

        // 清空 preds/succs
        for block in self.blocks.iter_mut() {
            block.preds.clear();
            block.succs.clear();
        }

        // 计算 succs
        for block in &blocks {
            let succs = block
                .terminator
                .as_ref()
                .map_or(Vec::new(), |term| self.terminator_succs(term));
            if let Some(b) = self.get_block_mut(block.id) {
                b.succs = succs.clone();
            }
            // 更新 preds
            for succ in succs {
                if let Some(succ_block) = self.get_block_mut(succ) {
                    succ_block.preds.push(block.id);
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

/// 如果当前块为空，使用给定终止符
fn terminator_if_empty(term: Option<Terminator>) -> Option<Terminator> {
    term
}
