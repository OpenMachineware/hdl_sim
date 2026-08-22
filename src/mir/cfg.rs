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

//! MIR control-flow graph construction
//!
//! Builds basic blocks and a control-flow graph from the HIR graph,
//! directly generating MIR instructions.
//! Supports all control-flow constructs: If, Case,
//! For/While/Repeat/Forever/DoWhile, EventControl, Fork/Join, Block.

use crate::hir::node::LoopKind;
use crate::hir::{IRKind, NodeId, PoolReader};
use crate::mir::inst::BlockId;
use rustc_hash::FxHashMap;

// ============================================================================
// Terminator (intermediate representation during CFG construction)
// ============================================================================

#[derive(Debug, Clone)]
pub enum Terminator {
    /// Unconditional jump
    Jump { target: BlockId },
    /// Conditional branch: if cond then true_block else false_block
    Branch { cond: NodeId, true_block: BlockId, false_block: BlockId },
    /// Case branch: switch expr { pattern => block, ... }
    Switch { expr: NodeId, cases: Vec<SwitchCase>, default: Option<BlockId> },
    /// Event control: @(event) -> target
    EventControl { event: NodeId, target: BlockId },
    /// Delay: #delay -> target
    Delay { delay: NodeId, target: BlockId },
    /// Wait: wait(cond) -> target
    Wait { cond: NodeId, target: BlockId },
    /// Parallel branch: fork { branch0, branch1, ... } -> join_block
    Fork { branches: Vec<BlockId>, join_block: BlockId },
    /// Parallel merge: join -> next_block
    Join { next_block: BlockId },
    /// Return / end
    Return,
    /// Block: no successor (waiting for an event)
    Block,
}

#[derive(Debug, Clone)]
pub struct SwitchCase {
    pub pattern: NodeId,
    pub target: BlockId,
}

// ============================================================================
// CFG building block (HIR node ID list + terminator)
// ============================================================================

#[derive(Debug, Clone)]
pub struct CfgBlock {
    pub id: BlockId,
    /// Which Process this block belongs to
    pub process_node: NodeId,
    /// Nodes inside the block (list of HIR node IDs), executed in order
    pub nodes: Vec<NodeId>,
    /// The terminator
    pub terminator: Option<Terminator>,
    /// Predecessor basic blocks
    pub preds: Vec<BlockId>,
    /// Successor basic blocks (determined by the terminator, cached)
    pub succs: Vec<BlockId>,
}

impl CfgBlock {
    pub fn new(id: BlockId, process_node: NodeId) -> Self {
        CfgBlock {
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

    /// All nodes, including the terminator
    pub fn all_node_ids(&self) -> Vec<NodeId> {
        self.nodes.clone()
    }
}

// ============================================================================
// CFG builder
// ============================================================================

pub struct CFGBuilder<'a> {
    pool: &'a PoolReader,
    /// The Process node currently being processed
    current_process: NodeId,
    /// Basic block storage
    blocks: Vec<CfgBlock>,
    /// Next block ID
    next_block_id: u32,
    /// The block currently being filled
    current_block: Option<BlockId>,
    /// Loop merge-point stack (LoopKind, merge_block, condition block)
    loop_break_stack: Vec<(LoopKind, BlockId, Option<BlockId>)>,
    /// Processed nodes (to prevent duplicate traversal)
    visited: FxHashMap<NodeId, BlockId>,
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
    // Public interface
    // ========================================================================

    /// Build the CFG for the given Process.
    /// Returns (entry_block_id, blocks).
    pub fn build_for_process(
        &mut self,
        process_node: NodeId,
    ) -> (BlockId, Vec<CfgBlock>) {
        self.current_process = process_node;
        self.visited.clear();
        self.loop_break_stack.clear();

        // Create the entry block
        let entry = self.new_block(process_node);
        self.current_block = Some(entry);

        // Check whether the Process has an event (the event node in
        // data_in)
        let events = self.pool.data_in(process_node).to_vec();
        if !events.is_empty() {
            // The entry block terminates at an event wait; create a new
            // block as the entry after the event triggers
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

        // Get the body of the Process (the first control_in node)
        let body = self.pool.control_in(process_node).first().copied();

        if let Some(body_node) = body {
            self.visit_node(body_node);
        }

        // If the current block is non-empty but has no terminator, add a
        // Return
        self.finalize_current_block_if_empty(Some(Terminator::Return));

        // Compute predecessor/successor edges
        self.compute_edges();

        let blocks = std::mem::take(&mut self.blocks);
        (entry, blocks)
    }

    /// Get all basic blocks (call after construction is complete)
    pub fn blocks(&self) -> &[CfgBlock] {
        &self.blocks
    }

    pub fn get_block(&self, id: BlockId) -> Option<&CfgBlock> {
        self.blocks.get(id.0 as usize)
    }

    pub fn get_block_mut(&mut self, id: BlockId) -> Option<&mut CfgBlock> {
        self.blocks.get_mut(id.0 as usize)
    }

    // ========================================================================
    // Core traversal
    // ========================================================================

    fn visit_node(&mut self, node: NodeId) -> BlockId {
        if let Some(&block_id) = self.visited.get(&node) {
            return block_id;
        }

        match self.pool.kind(node) {
            // ---- Basic-block boundary ----
            IRKind::Block => self.visit_block(node),

            // ---- Conditional branch ----
            IRKind::If => self.visit_if(node),

            // ---- Loop ----
            IRKind::Loop { kind } => self.visit_loop(node, *kind),

            // ---- Jump ----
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

            // ---- Ordinary statement: add to the current block ----
            _ => self.visit_leaf(node),
        }
    }

    // ========================================================================
    // Block
    // ========================================================================

    fn visit_block(&mut self, node: NodeId) -> BlockId {
        let block_id = self.current_block.unwrap();
        self.visited.insert(node, block_id);

        let children = self.pool.control_in(node).to_vec();
        for &child in &children {
            let child_block = self.visit_node(child);
            if child_block != block_id {
                // The child node created a new block, which may need to
                // be linked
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

    fn visit_if(&mut self, node: NodeId) -> BlockId {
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
            // Without an else, jump directly to the merge_block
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

        // then branch
        self.current_block = Some(then_block);
        if let Some(tn) = then_node {
            self.visit_node(tn);
        }
        self.finalize_current_block_if_empty(Some(Terminator::Jump {
            target: else_block,
        }));

        // else branch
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
    // Loop (full support for all types)
    // ========================================================================

    fn visit_loop(&mut self, node: NodeId, kind: LoopKind) -> BlockId {
        let data = self.pool.data_in(node).to_vec();

        match kind {
            LoopKind::While => self.visit_while_loop(node, &data),
            LoopKind::For => self.visit_for_loop(node, &data),
            LoopKind::DoWhile => self.visit_do_while_loop(node, &data),
            LoopKind::Repeat => self.visit_repeat_loop(node, &data),
            LoopKind::Forever => self.visit_forever_loop(node, &data),
            LoopKind::Foreach => {
                self.visit_forever_loop(node, &data) // handled simply for now
            }
        }
    }

    fn visit_while_loop(&mut self, node: NodeId, data: &[NodeId]) -> BlockId {
        let cond = data.first().copied().unwrap_or(NodeId::INVALID);
        let body = data.get(1).copied();

        let header_block = self.current_block.unwrap();
        let body_block = self.new_block(self.current_process);
        let merge_block = self.new_block(self.current_process);

        // Push onto the break stack
        self.loop_break_stack.push((
            LoopKind::While,
            merge_block,
            Some(header_block),
        ));

        // Condition block -> body / merge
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

    fn visit_for_loop(&mut self, node: NodeId, data: &[NodeId]) -> BlockId {
        // data: [init, cond, step, body]
        let init = data.first().copied();
        let cond = data.get(1).copied().unwrap_or(NodeId::INVALID);
        let step = data.get(2).copied();
        let body = data.get(3).copied();

        let init_block = self.current_block.unwrap();

        // Place the init statement in the current block
        if let Some(init_n) = init {
            // init is an Assign node; add it to the current block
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
    ) -> BlockId {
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

    fn visit_repeat_loop(&mut self, node: NodeId, data: &[NodeId]) -> BlockId {
        // data: [count, body]
        // Unrolled into a counter + while in hardware
        let body = data.get(1).copied();

        let header = self.current_block.unwrap();
        let body_block = self.new_block(self.current_process);
        let merge_block = self.new_block(self.current_process);

        self.loop_break_stack.push((
            LoopKind::Repeat,
            merge_block,
            Some(header),
        ));

        // Simplified: count acts as the condition (the HIR should
        // actually unroll and generate the counting logic)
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

    fn visit_forever_loop(&mut self, node: NodeId, data: &[NodeId]) -> BlockId {
        // data: [body]
        let body = data.first().copied();

        let body_block = self.current_block.unwrap();

        // forever has no natural exit, but break can jump out
        // Create a merge block for break
        let merge_block = self.new_block(self.current_process);

        self.loop_break_stack.push((LoopKind::Forever, merge_block, None));

        // body -> unconditionally jump back to body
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
    // Jumps
    // ========================================================================

    fn visit_jump(
        &mut self,
        node: NodeId,
        kind: crate::hir::node::JumpKind,
    ) -> BlockId {
        let block_id = self.current_block.unwrap();
        self.add_node_to(block_id, node);
        self.visited.insert(node, block_id);

        match kind {
            crate::hir::node::JumpKind::Break => {
                // Jump to the merge_block of the innermost loop
                if let Some(&(_, merge, _)) = self.loop_break_stack.last() {
                    self.add_terminator_to(
                        block_id,
                        Terminator::Jump { target: merge },
                    );
                }
                // Create a new block (unreachable, but occupies a slot
                // in the CFG)
                let unreachable = self.new_block(self.current_process);
                self.current_block = Some(unreachable);
            }
            crate::hir::node::JumpKind::Continue => {
                // Jump to the condition block of the innermost loop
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
            crate::hir::node::JumpKind::Return => {
                self.add_terminator_to(block_id, Terminator::Return);
                let unreachable = self.new_block(self.current_process);
                self.current_block = Some(unreachable);
            }
            _ => {
                // disable, disable fork: simplified to Return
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

    fn visit_event_block(&mut self, node: NodeId) -> BlockId {
        // EventControl / Wait: the current block terminates at an event
        // wait; create a new block as the code entry after the event
        // triggers
        let cur_block = self.current_block.unwrap();

        // Put the event node itself into the current block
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

    fn visit_delay(&mut self, node: NodeId) -> BlockId {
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

    fn visit_fork(&mut self, node: NodeId) -> BlockId {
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

    fn visit_join(&mut self, node: NodeId) -> BlockId {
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

    fn visit_case(&mut self, node: NodeId) -> BlockId {
        let data = self.pool.data_in(node).to_vec();
        let expr = data.first().copied().unwrap_or(NodeId::INVALID);
        let mut cases = Vec::new();
        let mut default: Option<BlockId> = None;

        let header_block = self.current_block.unwrap();
        let merge_block = self.new_block(self.current_process);

        // Case structure: data_in = [expr, pattern0, body0, pattern1,
        // body1, ..., default_body?]
        // has_default indicates whether the last item is the default body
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
                // The last item is the default body (no pattern)
                let case_block = self.new_block(self.current_process);
                self.current_block = Some(case_block);
                self.visit_node(data[idx]);
                self.finalize_current_block_if_empty(Some(Terminator::Jump {
                    target: merge_block,
                }));
                default = Some(case_block);
                break;
            } else if idx + 1 < data.len() {
                // pattern, body pair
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
    // Leaf nodes (ordinary statements)
    // ========================================================================

    fn visit_leaf(&mut self, node: NodeId) -> BlockId {
        let block_id = self.current_block.unwrap();
        self.add_node_to(block_id, node);
        self.visited.insert(node, block_id);
        block_id
    }

    // ========================================================================
    // Helper methods
    // ========================================================================

    fn new_block(&mut self, process_node: NodeId) -> BlockId {
        let id = BlockId(self.next_block_id);
        self.next_block_id += 1;
        self.blocks.push(CfgBlock::new(id, process_node));
        id
    }

    fn add_node_to(&mut self, block_id: BlockId, node: NodeId) {
        if let Some(block) = self.get_block_mut(block_id) {
            block.add_node(node);
        }
    }

    fn add_terminator_to(&mut self, block_id: BlockId, term: Terminator) {
        if let Some(block) = self.get_block_mut(block_id) {
            if block.terminator.is_none() {
                block.set_terminator(term);
            }
        }
    }

    /// If the current block has no terminator, add the default terminator
    fn finalize_current_block_if_empty(
        &mut self,
        default_term: Option<Terminator>,
    ) {
        let block_id = self.current_block.unwrap_or(BlockId::INVALID);
        if block_id == BlockId::INVALID {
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
    // Edge computation (call after construction is complete)
    // ========================================================================

    fn compute_edges(&mut self) {
        // Collect succs
        let mut succ_map: FxHashMap<BlockId, Vec<BlockId>> =
            FxHashMap::default();

        for block in &self.blocks {
            let succs = block
                .terminator
                .as_ref()
                .map_or(Vec::new(), |term| self.terminator_succs(term));
            succ_map.insert(block.id, succs);
        }

        // Write back preds / succs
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

    fn terminator_succs(&self, term: &Terminator) -> Vec<BlockId> {
        match term {
            Terminator::Jump { target } => vec![*target],
            Terminator::Branch { true_block, false_block, .. } => {
                vec![*true_block, *false_block]
            }
            Terminator::Switch { cases, default, .. } => {
                let mut succs: Vec<BlockId> =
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
