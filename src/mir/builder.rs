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

//! HIR → MIR lowering
//!
//! Converts a CFG + SSA into MIR's flat three-address code.
//! Each Process corresponds to one MIRFunction.

use crate::base::global::GlobalContext;
use crate::base::type_pool::SvType;
use crate::base::{FourStateValue, SymbolId, TypeId};
use crate::hir::{
    BinaryOpKind, ConstValue, IRKind, NodeId, OptPool, UnaryOpKind,
};
use crate::mir::cfg::Terminator;
use crate::mir::inst::*;
use crate::mir::scanner::CFGInfo;
use crate::mir::ssa::{PhiInfo, SSAInfo, SSAValue, SSAValueId};
use rustc_hash::FxHashMap;
use std::marker::PhantomData;
use std::sync::Arc;

// ============================================================================
// Lowering builder
// ============================================================================

pub struct MIRBuilder<'a> {
    /// The MIR function currently being built
    current_func: MIRFunction,
    /// HIR node -> MIR ValueId mapping
    value_map: FxHashMap<NodeId, ValueId>,
    /// CFG block -> MIR block mapping
    block_map: FxHashMap<BlockId, BlockId>,
    /// Accumulated phi info
    pending_phis: Vec<(NodeId, BlockId)>,
    /// Shared context (string pool, types): used to resolve system task
    /// names and argument widths while lowering SystemCall nodes.
    ctx: Option<Arc<GlobalContext>>,
    _phantom: PhantomData<&'a ()>,
}

impl<'a> MIRBuilder<'a> {
    pub fn new() -> Self {
        MIRBuilder {
            current_func: MIRFunction::new(SymbolId(0)),
            value_map: FxHashMap::default(),
            block_map: FxHashMap::default(),
            pending_phis: Vec::new(),
            ctx: None,
            _phantom: PhantomData,
        }
    }

    /// Attach the shared compilation context (for symbol/width resolution).
    pub fn set_ctx(&mut self, ctx: Arc<GlobalContext>) {
        self.ctx = Some(ctx);
    }

    // ========================================================================
    // Public interface
    // ========================================================================

    /// Lower the CFG of a Process into a MIRFunction
    pub fn build_from_cfg(
        &mut self,
        pool: &OptPool<'a>,
        cfg_info: &CFGInfo,
        ssa_info: Option<&SSAInfo>,
        proc_name: SymbolId,
    ) -> MIRFunction {
        // Initialize the current function
        self.current_func = MIRFunction::new(proc_name);
        self.value_map.clear();
        self.block_map.clear();
        self.pending_phis.clear();

        let entry = cfg_info.entry_block;

        // First pass: pre-allocate MIR blocks for all HIR blocks
        for bb in &cfg_info.blocks {
            let mir_id = self.current_func.alloc_block();
            self.block_map.insert(bb.id, mir_id);
        }

        // Ensure the entry block exists
        if !self.block_map.contains_key(&entry) {
            let mir_id = self.current_func.alloc_block();
            self.block_map.insert(entry, mir_id);
        }
        self.current_func.entry = self.block_map[&entry];

        // Second pass: build each block's contents + terminator
        for bb in &cfg_info.blocks {
            let mir_id = self.block_map[&bb.id];
            let mut insts = self.build_block(pool, bb.id, &bb.nodes, ssa_info);
            // Read the terminator from the CFG and emit the
            // corresponding MIR control-flow instruction
            if let Some(ref term) = bb.terminator {
                self.emit_terminator(pool, term, &mut insts);
            }
            let block = self.current_func.get_block_mut(mir_id);
            block.insts = insts;
        }

        // Propagate preds/succs
        self.propagate_cf_edges();

        // Resolve Phi nodes
        if let Some(ssa) = ssa_info {
            self.resolve_all_phis(pool, ssa);
        }

        self.current_func.clone()
    }

    // ========================================================================
    // Block building
    // ========================================================================

    fn build_block(
        &mut self,
        pool: &OptPool<'a>,
        hir_block: BlockId,
        nodes: &[NodeId],
        _ssa_info: Option<&SSAInfo>,
    ) -> Vec<MIRInst> {
        let mut insts: Vec<MIRInst> = Vec::new();

        // Step 1: collect HIRPhi nodes (they appear at the block head)
        let mut phi_nodes: Vec<NodeId> = Vec::new();
        for &node in nodes {
            if pool.is_dead(node) {
                continue;
            }
            if matches!(pool.kind(node), IRKind::HIRPhi { .. }) {
                phi_nodes.push(node);
            }
        }

        // Pre-allocate value slots for phi nodes
        for &phi in &phi_nodes {
            let _ty = match pool.kind(phi) {
                IRKind::HIRPhi { ty } => *ty,
                _ => TypeId(0),
            };
            let vid = self.current_func.alloc_value();
            self.value_map.insert(phi, vid);
            // Record into pending_phis, handled later in resolve_all_phis
            let mir_id = self.block_map[&hir_block];
            self.pending_phis.push((phi, mir_id));
        }

        // Step 2: build ordinary nodes
        for &node in nodes {
            if pool.is_dead(node) {
                continue;
            }
            if matches!(pool.kind(node), IRKind::HIRPhi { .. }) {
                continue; // phi already handled above
            }
            self.build_node(pool, node, &mut insts);
        }

        // Step 3: build the terminator (inferred from block_nodes / terminator)
        // The terminator is handled automatically by the following nodes:
        // If, Case, Loop, Fork, Join, Wait, Event, Delay
        // If the last node did not produce a terminator, check whether a
        // default terminator is needed.

        insts
    }

    // ========================================================================
    // Terminator conversion
    // ========================================================================

    /// Convert a HIR CFG Terminator into a MIR control-flow instruction
    fn emit_terminator(
        &mut self,
        pool: &OptPool<'a>,
        term: &Terminator,
        insts: &mut Vec<MIRInst>,
    ) {
        match term {
            Terminator::Jump { target } => {
                if let Some(&mir_target) = self.block_map.get(target) {
                    insts.push(MIRInst::Jump { target: mir_target });
                }
            }
            Terminator::Branch { cond, true_block, false_block } => {
                let cond_val = self.get_or_create_value(pool, *cond, insts);
                let true_target = self
                    .block_map
                    .get(true_block)
                    .copied()
                    .unwrap_or(BlockId::INVALID);
                let false_target = self
                    .block_map
                    .get(false_block)
                    .copied()
                    .unwrap_or(BlockId::INVALID);
                insts.push(MIRInst::Branch {
                    cond: cond_val,
                    true_block: true_target,
                    false_block: false_target,
                });
            }
            Terminator::Switch { expr, cases, default } => {
                let expr_val = self.get_or_create_value(pool, *expr, insts);
                let mir_cases: Vec<_> = cases
                    .iter()
                    .map(|c| {
                        let pv =
                            self.get_or_create_value(pool, c.pattern, insts);
                        let tb = self
                            .block_map
                            .get(&c.target)
                            .copied()
                            .unwrap_or(BlockId::INVALID);
                        (pv, tb)
                    })
                    .collect();
                let mir_default =
                    default.and_then(|d| self.block_map.get(&d).copied());
                insts.push(MIRInst::Switch {
                    expr: expr_val,
                    cases: mir_cases,
                    default: mir_default,
                });
            }
            Terminator::EventControl { event, target } => {
                let event_val =
                    self.resolve_control_signal(pool, *event, insts);
                let mir_target = self
                    .block_map
                    .get(target)
                    .copied()
                    .unwrap_or(BlockId::INVALID);
                insts.push(MIRInst::EventControl {
                    event: event_val,
                    target: mir_target,
                });
            }
            Terminator::Delay { delay, target } => {
                let delay_val =
                    self.resolve_control_signal(pool, *delay, insts);
                let mir_target = self
                    .block_map
                    .get(target)
                    .copied()
                    .unwrap_or(BlockId::INVALID);
                insts.push(MIRInst::Delay {
                    delay: delay_val,
                    target: mir_target,
                });
            }
            Terminator::Wait { cond, target } => {
                let cond_val = self.resolve_control_signal(pool, *cond, insts);
                let mir_target = self
                    .block_map
                    .get(target)
                    .copied()
                    .unwrap_or(BlockId::INVALID);
                insts
                    .push(MIRInst::Wait { cond: cond_val, target: mir_target });
            }
            Terminator::Fork { branches, join_block } => {
                let mir_branches: Vec<_> = branches
                    .iter()
                    .filter_map(|b| self.block_map.get(b).copied())
                    .collect();
                let mir_join = self
                    .block_map
                    .get(join_block)
                    .copied()
                    .unwrap_or(BlockId::INVALID);
                insts.push(MIRInst::Fork {
                    branches: mir_branches,
                    join_block: mir_join,
                });
            }
            Terminator::Join { next_block } => {
                let mir_next = self
                    .block_map
                    .get(next_block)
                    .copied()
                    .unwrap_or(BlockId::INVALID);
                insts.push(MIRInst::Join { next_block: mir_next });
            }
            Terminator::Return => {
                insts.push(MIRInst::Return);
            }
            Terminator::Block => {
                insts.push(MIRInst::Block);
            }
        }
    }

    /// Resolve the expression value of a control-signal node
    /// (EventControl / Delay / Wait)
    fn resolve_control_signal(
        &mut self,
        pool: &OptPool<'a>,
        node: NodeId,
        insts: &mut Vec<MIRInst>,
    ) -> ValueId {
        let kind = pool.kind(node);
        match kind {
            IRKind::EventControl { .. } | IRKind::SeqDelay | IRKind::Wait => {
                // These nodes hold the actual expression operand in data_in
                let data = pool.data_in(node).to_vec();
                if let Some(&op) = data.first() {
                    self.get_or_create_value(pool, op, insts)
                } else {
                    let d = self.current_func.alloc_value();
                    insts.push(MIRInst::Const {
                        dest: d,
                        value: FourStateValue::zero(),
                        ty: TypeId(0),
                    });
                    d
                }
            }
            _ => {
                // Handle directly as an ordinary value node
                self.get_or_create_value(pool, node, insts)
            }
        }
    }

    // ========================================================================
    // Single-node building
    // ========================================================================

    fn build_node(
        &mut self,
        pool: &OptPool<'a>,
        node: NodeId,
        insts: &mut Vec<MIRInst>,
    ) {
        let kind = pool.kind(node).clone();
        match kind {
            IRKind::Assign { .. } => self.build_assign(pool, node, insts),
            IRKind::BinaryOp { op, ty } => {
                self.build_binary(pool, node, op, ty, insts)
            }
            IRKind::UnaryOp { op, ty } => {
                self.build_unary(pool, node, op, ty, insts)
            }
            IRKind::Const { value, ty } => {
                self.build_const(node, value, ty, insts)
            }
            IRKind::Ref { .. } => self.build_ref(pool, node, insts),
            IRKind::Conditional { ty } => {
                self.build_conditional(pool, node, ty, insts);
            }
            IRKind::Concatenate { ty } => {
                self.build_concat(pool, node, ty, insts)
            }
            IRKind::Slice { ty } => self.build_slice(pool, node, ty, insts),
            IRKind::Replicate { ty } => {
                self.build_replicate(pool, node, ty, insts)
            }
            IRKind::Cast { ty } => self.build_cast(pool, node, ty, insts),
            IRKind::Call { target, ty } => {
                self.build_call(pool, node, target, ty, insts)
            }
            IRKind::SystemCall { name, ty } => {
                self.build_system_call(pool, node, name, ty, insts)
            }
            // The control-flow nodes below are handled uniformly by the
            // CFG Terminator and are not in the block node list
            IRKind::If
            | IRKind::Case { .. }
            | IRKind::Fork
            | IRKind::Join { .. }
            | IRKind::Loop { .. }
            | IRKind::EventControl { .. }
            | IRKind::SeqDelay => {}
            IRKind::Block => {
                insts.push(MIRInst::Block);
            }
            // Skipped node kinds
            IRKind::HIRPhi { .. }
            | IRKind::WaitFork
            | IRKind::WaitOrder
            | IRKind::MemberAccess { .. }
            | IRKind::Index { .. }
            | IRKind::Inside
            | IRKind::Dist
            | IRKind::DistItem
            | IRKind::ContinuousAssign
            | IRKind::Process { .. } => {
                // These nodes are handled implicitly by the block
                // structure or the terminator
            }
            _ => {
                // Unknown node kind; ignore
                eprintln!("[MIRBuilder] unknown node kind: {:?}", kind);
            }
        }
    }

    // ========================================================================
    // Expression building
    // ========================================================================

    fn build_assign(
        &mut self,
        pool: &OptPool<'a>,
        node: NodeId,
        insts: &mut Vec<MIRInst>,
    ) {
        let data = pool.data_in(node).to_vec();
        if data.len() < 2 {
            return;
        }
        let lhs = data[0];
        let rhs = data[1];

        let rhs_val = self.get_or_create_value(pool, rhs, insts);

        // Check whether the left side is a Ref (signal assignment)
        if let IRKind::Ref { symbol, .. } = pool.kind(lhs) {
            let sym = *symbol;
            // Signal store
            insts.push(MIRInst::Store { dest: rhs_val, symbol: sym });
            // Also Load so later references are visible
            let dest = self.current_func.alloc_value();
            insts.push(MIRInst::Load {
                dest,
                symbol: sym,
                ty: self.infer_ty(pool, lhs),
            });
            self.value_map.insert(lhs, dest);
        } else {
            // Non-signal target (SSA temp): direct Copy
            let dest = self.current_func.alloc_value();
            insts.push(MIRInst::Copy { dest, src: rhs_val });
            self.value_map.insert(lhs, dest);
        }
    }

    fn build_binary(
        &mut self,
        pool: &OptPool<'a>,
        node: NodeId,
        op: BinaryOpKind,
        ty: TypeId,
        insts: &mut Vec<MIRInst>,
    ) {
        let data = pool.data_in(node).to_vec();
        if data.len() < 2 {
            return;
        }
        let lhs_val = self.get_or_create_value(pool, data[0], insts);
        let rhs_val = self.get_or_create_value(pool, data[1], insts);
        let dest = self.current_func.alloc_value();
        let mir_op = map_binary_op(op);
        insts.push(MIRInst::BinaryOp {
            dest,
            op: mir_op,
            lhs: lhs_val,
            rhs: rhs_val,
            ty,
        });
        self.value_map.insert(node, dest);
    }

    fn build_unary(
        &mut self,
        pool: &OptPool<'a>,
        node: NodeId,
        op: UnaryOpKind,
        ty: TypeId,
        insts: &mut Vec<MIRInst>,
    ) {
        let data = pool.data_in(node).to_vec();
        if data.is_empty() {
            return;
        }
        let src_val = self.get_or_create_value(pool, data[0], insts);
        let dest = self.current_func.alloc_value();
        if let Some(mir_op) = map_unary_op(op) {
            insts.push(MIRInst::UnaryOp { dest, op: mir_op, src: src_val, ty });
        } else {
            // Unsupported unary operation: use Copy instead
            insts.push(MIRInst::Copy { dest, src: src_val });
        }
        self.value_map.insert(node, dest);
    }

    fn build_const(
        &mut self,
        node: NodeId,
        value: ConstValue,
        ty: TypeId,
        insts: &mut Vec<MIRInst>,
    ) {
        let fsv = const_to_fourstate(value);
        let dest = self.current_func.alloc_value();
        insts.push(MIRInst::Const { dest, value: fsv, ty });
        self.value_map.insert(node, dest);
    }

    fn build_ref(
        &mut self,
        pool: &OptPool<'a>,
        node: NodeId,
        insts: &mut Vec<MIRInst>,
    ) {
        let sym = match pool.kind(node) {
            IRKind::Ref { symbol, .. } => *symbol,
            _ => return,
        };

        // If already mapped (e.g. the LHS of an Assign already created a
        // Load), return directly
        if self.value_map.contains_key(&node) {
            return;
        }

        let ty = self.infer_ty(pool, node);
        let dest = self.current_func.alloc_value();
        insts.push(MIRInst::Load { dest, symbol: sym, ty });
        self.value_map.insert(node, dest);
    }

    fn build_conditional(
        &mut self,
        pool: &OptPool<'a>,
        node: NodeId,
        ty: TypeId,
        insts: &mut Vec<MIRInst>,
    ) {
        let data = pool.data_in(node).to_vec();
        // Conditional data_in: [cond, true_val, false_val]
        let cond = self.get_or_create_value(
            pool,
            data.get(0).copied().unwrap_or(NodeId::INVALID),
            insts,
        );
        let true_val = self.get_or_create_value(
            pool,
            data.get(1).copied().unwrap_or(NodeId::INVALID),
            insts,
        );
        let false_val = self.get_or_create_value(
            pool,
            data.get(2).copied().unwrap_or(NodeId::INVALID),
            insts,
        );
        let dest = self.current_func.alloc_value();
        insts.push(MIRInst::Conditional {
            dest,
            cond,
            true_val,
            false_val,
            ty,
        });
        self.value_map.insert(node, dest);
    }

    fn build_concat(
        &mut self,
        pool: &OptPool<'a>,
        node: NodeId,
        ty: TypeId,
        insts: &mut Vec<MIRInst>,
    ) {
        let data = pool.data_in(node).to_vec();
        // Extract the bit width of each operand from the HIR child kinds
        let widths: Vec<u32> = data
            .iter()
            .map(|&child| match pool.kind(child) {
                IRKind::Ref { ty: cty, .. }
                | IRKind::BinaryOp { ty: cty, .. }
                | IRKind::UnaryOp { ty: cty, .. }
                | IRKind::Const { ty: cty, .. }
                | IRKind::Conditional { ty: cty, .. }
                | IRKind::Concatenate { ty: cty, .. }
                | IRKind::Slice { ty: cty, .. }
                | IRKind::Replicate { ty: cty, .. }
                | IRKind::Cast { ty: cty, .. }
                | IRKind::Call { ty: cty, .. }
                | IRKind::SystemCall { ty: cty, .. }
                | IRKind::HIRPhi { ty: cty, .. } => (cty.0 & 0xFF) as u32,
                _ => 64, // unknown node defaults to 64 bits
            })
            .collect();
        let operands: Vec<ValueId> = data
            .iter()
            .map(|&d| self.get_or_create_value(pool, d, insts))
            .collect();
        let dest = self.current_func.alloc_value();
        insts.push(MIRInst::Concatenate { dest, operands, widths, ty });
        self.value_map.insert(node, dest);
    }

    fn build_slice(
        &mut self,
        pool: &OptPool<'a>,
        node: NodeId,
        ty: TypeId,
        insts: &mut Vec<MIRInst>,
    ) {
        let data = pool.data_in(node).to_vec();
        if data.len() < 3 {
            return;
        }
        let src = self.get_or_create_value(pool, data[0], insts);
        let hi = self.get_or_create_value(pool, data[1], insts);
        let lo = self.get_or_create_value(pool, data[2], insts);
        let dest = self.current_func.alloc_value();
        insts.push(MIRInst::Slice { dest, src, hi, lo, ty });
        self.value_map.insert(node, dest);
    }

    fn build_replicate(
        &mut self,
        pool: &OptPool<'a>,
        node: NodeId,
        ty: TypeId,
        insts: &mut Vec<MIRInst>,
    ) {
        let data = pool.data_in(node).to_vec();
        if data.len() < 2 {
            return;
        }
        let count = self.get_or_create_value(pool, data[0], insts);
        let operand = self.get_or_create_value(pool, data[1], insts);
        let dest = self.current_func.alloc_value();
        insts.push(MIRInst::Replicate { dest, count, operand, ty });
        self.value_map.insert(node, dest);
    }

    fn build_cast(
        &mut self,
        pool: &OptPool<'a>,
        node: NodeId,
        ty: TypeId,
        insts: &mut Vec<MIRInst>,
    ) {
        let data = pool.data_in(node).to_vec();
        if data.is_empty() {
            return;
        }
        let src = self.get_or_create_value(pool, data[0], insts);
        let src_ty = self.infer_ty(pool, data[0]);
        let dest = self.current_func.alloc_value();
        insts.push(MIRInst::Cast { dest, src, from_ty: src_ty, to_ty: ty });
        self.value_map.insert(node, dest);
    }

    fn build_call(
        &mut self,
        pool: &OptPool<'a>,
        node: NodeId,
        target: SymbolId,
        ty: TypeId,
        insts: &mut Vec<MIRInst>,
    ) {
        let data = pool.data_in(node).to_vec();
        let args: Vec<ValueId> = data
            .iter()
            .map(|&d| self.get_or_create_value(pool, d, insts))
            .collect();
        let dest = self.current_func.alloc_value();
        insts.push(MIRInst::Call { dest, name: target, args, ty });
        self.value_map.insert(node, dest);
    }

    fn build_system_call(
        &mut self,
        pool: &OptPool<'a>,
        node: NodeId,
        name: SymbolId,
        ty: TypeId,
        insts: &mut Vec<MIRInst>,
    ) {
        let data = pool.data_in(node).to_vec();
        let mut fmt: Option<String> = None;
        let mut args: Vec<ValueId> = Vec::with_capacity(data.len());
        let mut widths: Vec<u32> = Vec::with_capacity(data.len());
        for (i, &d) in data.iter().enumerate() {
            // The first string-literal argument is the format string for
            // `$display` / `$write` / `$monitor`, or the output path for
            // `$dumpfile`. String constants cannot be represented as
            // FourStateValue, so inline them into the instruction.
            if i == 0 {
                if let IRKind::Const { value: ConstValue::String(id), .. } =
                    pool.kind(d)
                {
                    if let Some(ctx) = &self.ctx {
                        fmt = Some(ctx.strings.get(*id).to_string());
                        continue;
                    }
                }
            }
            args.push(self.get_or_create_value(pool, d, insts));
            widths.push(self.width_of(pool, d));
        }
        let name_str = self
            .ctx
            .as_ref()
            .and_then(|ctx| ctx.symbol_name(name))
            .map(String::from)
            .unwrap_or_default();
        let dest = self.current_func.alloc_value();
        insts.push(MIRInst::SystemCall {
            dest,
            name: name_str,
            fmt,
            args,
            widths,
            ty,
        });
        self.value_map.insert(node, dest);
    }

    /// Best-effort bit width of a HIR node (for formatted `$display` output).
    fn width_of(&self, pool: &OptPool<'a>, node: NodeId) -> u32 {
        let ty = self.infer_ty(pool, node);
        match &self.ctx {
            Some(ctx) => sv_width(ctx.types.get_type(ty)),
            None => 64,
        }
    }

    // ========================================================================
    // Helper methods
    // ========================================================================

    /// Get or create the MIR ValueId for a HIR node.
    /// If the node has not yet been mapped, generate the corresponding
    /// MIR instruction.
    fn get_or_create_value(
        &mut self,
        pool: &OptPool<'a>,
        node: NodeId,
        insts: &mut Vec<MIRInst>,
    ) -> ValueId {
        if node == NodeId::INVALID {
            // Return a zero constant
            let dest = self.current_func.alloc_value();
            insts.push(MIRInst::Const {
                dest,
                value: FourStateValue::zero(),
                ty: TypeId(0),
            });
            return dest;
        }

        if let Some(&existing) = self.value_map.get(&node) {
            return existing;
        }

        // An instruction needs to be generated
        let kind = pool.kind(node).clone();
        match kind {
            IRKind::Const { value, ty } => {
                let fsv = const_to_fourstate(value);
                let dest = self.current_func.alloc_value();
                insts.push(MIRInst::Const { dest, value: fsv, ty });
                self.value_map.insert(node, dest);
                dest
            }
            IRKind::Ref { symbol, ty } => {
                let dest = self.current_func.alloc_value();
                insts.push(MIRInst::Load { dest, symbol, ty });
                self.value_map.insert(node, dest);
                dest
            }
            IRKind::BinaryOp { op, ty } => {
                let data = pool.data_in(node).to_vec();
                let lhs = self.get_or_create_value(pool, data[0], insts);
                let rhs = self.get_or_create_value(pool, data[1], insts);
                let dest = self.current_func.alloc_value();
                insts.push(MIRInst::BinaryOp {
                    dest,
                    op: map_binary_op(op),
                    lhs,
                    rhs,
                    ty,
                });
                self.value_map.insert(node, dest);
                dest
            }
            _ => {
                // Recursively build a compound node
                // (Conditional, UnaryOp, Concatenate, etc.)
                let mut tmp = Vec::new();
                self.build_node(pool, node, &mut tmp);
                // Push all child instructions into insts
                insts.append(&mut tmp);
                // Fetch the dest set by build_node from value_map
                if let Some(&d) = self.value_map.get(&node) {
                    d
                } else {
                    // fallback: should not reach here
                    let dest = self.current_func.alloc_value();
                    insts.push(MIRInst::Const {
                        dest,
                        value: FourStateValue::x(),
                        ty: TypeId(0),
                    });
                    self.value_map.insert(node, dest);
                    dest
                }
            }
        }
    }

    /// Infer the type of a node
    fn infer_ty(&self, pool: &OptPool<'a>, node: NodeId) -> TypeId {
        match pool.kind(node) {
            IRKind::BinaryOp { ty, .. }
            | IRKind::UnaryOp { ty, .. }
            | IRKind::Const { ty, .. }
            | IRKind::Ref { ty, .. }
            | IRKind::Conditional { ty, .. }
            | IRKind::Concatenate { ty, .. }
            | IRKind::Slice { ty, .. }
            | IRKind::Replicate { ty, .. }
            | IRKind::Cast { ty, .. }
            | IRKind::Call { ty, .. }
            | IRKind::SystemCall { ty, .. }
            | IRKind::HIRPhi { ty, .. } => *ty,
            _ => TypeId(0),
        }
    }

    /// Propagate control-flow edges (preds/succs)
    fn propagate_cf_edges(&mut self) {
        let mut succs_map: FxHashMap<BlockId, Vec<BlockId>> =
            FxHashMap::default();

        for block in &self.current_func.blocks {
            if let Some(term) = block.terminator() {
                let succs = term.successors();
                for &s in &succs {
                    succs_map.entry(block.id).or_default().push(s);
                }
            }
        }

        // Write back succs
        for (block_id, succs) in &succs_map {
            let block = self.current_func.get_block_mut(*block_id);
            block.succs = succs.clone();
        }

        // Derive preds from succs
        let mut preds_map: FxHashMap<BlockId, Vec<BlockId>> =
            FxHashMap::default();
        for (block_id, succs) in &succs_map {
            for &s in succs {
                preds_map.entry(s).or_default().push(*block_id);
            }
        }

        for (block_id, preds) in &preds_map {
            let block = self.current_func.get_block_mut(*block_id);
            block.preds = preds.clone();
        }
    }

    /// Resolve all Phi nodes
    fn resolve_all_phis(&mut self, pool: &OptPool<'a>, ssa_info: &SSAInfo) {
        // Build a SSAValueId -> SSAValue index
        let value_by_id: FxHashMap<SSAValueId, &SSAValue> =
            ssa_info.values.iter().map(|v| (v.id, v)).collect();

        // Build a NodeId -> PhiInfo index
        let phi_by_node: FxHashMap<NodeId, &PhiInfo> =
            ssa_info.phis.iter().map(|p| (p.phi_node, p)).collect();

        for &(phi_node, mir_block) in &self.pending_phis {
            let phi_info = match phi_by_node.get(&phi_node) {
                Some(info) => info,
                None => continue,
            };

            let ssa_val = match value_by_id.get(&phi_info.value) {
                Some(val) => val,
                None => continue,
            };

            if !ssa_val.is_phi || ssa_val.phi_operands.is_empty() {
                continue;
            }

            // Convert operands: BlockId, SSAValueId -> MIR ValueId
            let sources: Vec<(BlockId, ValueId)> = ssa_val
                .phi_operands
                .iter()
                .filter_map(|(pred_bb, ssa_val_id)| {
                    let pred_mir = self.block_map.get(pred_bb)?;
                    let value_sv = value_by_id.get(ssa_val_id)?;
                    let def_node = value_sv.def_node?;
                    let mir_value = self.value_map.get(&def_node)?;
                    Some((*pred_mir, *mir_value))
                })
                .collect();

            if sources.is_empty() {
                continue;
            }

            let ty = match pool.kind(phi_node) {
                IRKind::HIRPhi { ty } => *ty,
                _ => TypeId(0),
            };

            let dest =
                *self.value_map.get(&phi_node).unwrap_or(&ValueId::INVALID);
            if dest == ValueId::INVALID {
                continue;
            }

            // Insert the Phi at the start of the MIR block
            let block = self.current_func.get_block_mut(mir_block);
            block.insts.insert(0, MIRInst::Phi { dest, sources, ty });
        }
    }
}

// ============================================================================
// Type mapping
// ============================================================================

fn map_binary_op(op: BinaryOpKind) -> MIRBinaryOp {
    use BinaryOpKind::*;
    match op {
        Add => MIRBinaryOp::Add,
        Sub => MIRBinaryOp::Sub,
        Mul => MIRBinaryOp::Mul,
        Div => MIRBinaryOp::Div,
        Mod => MIRBinaryOp::Mod,
        BitAnd => MIRBinaryOp::BitAnd,
        BitOr => MIRBinaryOp::BitOr,
        BitXor => MIRBinaryOp::BitXor,
        LShift => MIRBinaryOp::LShift,
        RShift => MIRBinaryOp::RShift,
        ArithLShift => MIRBinaryOp::ArithLShift,
        ArithRShift => MIRBinaryOp::ArithRShift,
        Eq => MIRBinaryOp::Eq,
        Neq => MIRBinaryOp::Neq,
        Lt => MIRBinaryOp::Lt,
        Gt => MIRBinaryOp::Gt,
        Le => MIRBinaryOp::Le,
        Ge => MIRBinaryOp::Ge,
        LogicalAnd => MIRBinaryOp::LogicalAnd,
        LogicalOr => MIRBinaryOp::LogicalOr,
        CaseEq => MIRBinaryOp::CaseEq,
        CaseNeq => MIRBinaryOp::CaseNeq,
        WildcardEq => MIRBinaryOp::WildcardEq,
        WildcardNeq => MIRBinaryOp::WildcardNeq,
        Power => MIRBinaryOp::Power,
        _ => MIRBinaryOp::Add,
    }
}

fn map_unary_op(op: UnaryOpKind) -> Option<MIRUnaryOp> {
    match op {
        UnaryOpKind::LogicalNot => Some(MIRUnaryOp::Not),
        UnaryOpKind::BitNot => Some(MIRUnaryOp::BitNot),
        UnaryOpKind::Minus => Some(MIRUnaryOp::Neg),
        UnaryOpKind::BitAnd => Some(MIRUnaryOp::BitAnd),
        UnaryOpKind::BitOr => Some(MIRUnaryOp::BitOr),
        UnaryOpKind::BitXor => Some(MIRUnaryOp::BitXor),
        // Unsupported unary operation: return None
        _ => None,
    }
}

pub(crate) fn const_to_fourstate(value: ConstValue) -> FourStateValue {
    match value {
        ConstValue::Int(v) => FourStateValue::from_u64(v),
        ConstValue::Real(f) => {
            // Convert the f64 into a bit pattern
            FourStateValue::from_u64(f.to_bits())
        }
        ConstValue::Undefined | ConstValue::X => FourStateValue::x(),
        ConstValue::Z => FourStateValue::z(),
        _ => FourStateValue::x(),
    }
}

/// Best-effort bit width of an SvType (for formatted output). Vector
/// types report their declared width; everything else defaults to 64.
fn sv_width(ty: &SvType) -> u32 {
    match ty {
        SvType::Bit(s)
        | SvType::Byte(s)
        | SvType::ShortInt(s)
        | SvType::Int(s)
        | SvType::LongInt(s)
        | SvType::Logic(s)
        | SvType::Reg(s)
        | SvType::Wire(s)
        | SvType::Integer(s)
        | SvType::Time(s) => s.width() as u32,
        SvType::PackedArray(d) => {
            // e.g. `logic [7:0]` → msb=7, lsb=0 → 8 bits
            (d.msb.max(d.lsb).abs_diff(d.msb.min(d.lsb)) + 1) as u32
        }
        _ => 64,
    }
}
