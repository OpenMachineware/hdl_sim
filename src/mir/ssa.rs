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

//! MIR SSA construction
//!
//! Builds SSA form on top of the CFG:
//! 1. Insert Phi nodes (MUXes in hardware)
//! 2. Rename variables
//! 3. Preserve the semantic difference between `wire` and `reg`

use crate::base::{SymbolId, TypeId};
use crate::hir::{IRKind, NodeId, OptPool};
use crate::mir::inst::BlockId;
use rustc_hash::FxHashMap;

// ============================================================================
// SSA values
// ============================================================================

/// SSA value ID
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SSAValueId(pub u32);

impl SSAValueId {
    pub const INVALID: Self = SSAValueId(u32::MAX);
}

/// SSA value
#[derive(Debug, Clone)]
pub struct SSAValue {
    pub id: SSAValueId,
    pub name: SymbolId,
    pub ty: TypeId,
    pub version: u32,
    pub def_node: Option<NodeId>,
    pub is_phi: bool,
    pub phi_operands: Vec<(BlockId, SSAValueId)>,
}

impl SSAValue {
    pub fn new(name: SymbolId, ty: TypeId, version: u32) -> Self {
        SSAValue {
            id: SSAValueId::INVALID,
            name,
            ty,
            version,
            def_node: None,
            is_phi: false,
            phi_operands: Vec::new(),
        }
    }
}

// ============================================================================
// Phi information
// ============================================================================

#[derive(Debug, Clone)]
pub struct PhiInfo {
    pub var: SymbolId,
    pub ty: TypeId,
    pub block: BlockId,
    pub value: SSAValueId,
    /// The Phi node on the HIR side
    pub phi_node: NodeId,
}

// ============================================================================
// SSA information (build result)
// ============================================================================

#[derive(Debug, Clone)]
pub struct SSAInfo {
    pub values: Vec<SSAValue>,
    pub phis: Vec<PhiInfo>,
    /// Immediate dominator
    /// idom[block.0] = the immediate dominator of that block;
    /// for the entry block idom[0] = None
    pub idom: Vec<Option<BlockId>>,
}

// ============================================================================
// SSA builder
// ============================================================================

pub struct SSABuilder<'p, 'a, F>
where
    F: Fn(BlockId) -> Option<Vec<NodeId>>,
{
    pool: &'p mut OptPool<'a>,

    /// Get the node list of a block
    get_block_nodes: F,

    /// Total number of blocks
    block_count: u32,

    /// Predecessor list of blocks
    preds_map: FxHashMap<BlockId, Vec<BlockId>>,

    // ---- SSA internal state ----
    /// Version stack of each variable (SymbolId -> Vec<SSAValueId>)
    version_stacks: FxHashMap<SymbolId, Vec<SSAValueId>>,

    /// All SSA values
    ssa_values: Vec<SSAValue>,

    /// Next SSA value ID
    next_value_id: u32,

    /// Variable versions at block exits
    /// (BlockId -> SymbolId -> SSAValueId)
    block_out_versions: FxHashMap<BlockId, FxHashMap<SymbolId, SSAValueId>>,
}

impl<'p, 'a, F> SSABuilder<'p, 'a, F>
where
    F: Fn(BlockId) -> Option<Vec<NodeId>>,
{
    pub fn new(
        pool: &'p mut OptPool<'a>,
        get_block_nodes: F,
        block_count: u32,
        preds_map: FxHashMap<BlockId, Vec<BlockId>>,
    ) -> Self {
        SSABuilder {
            pool,
            get_block_nodes,
            block_count,
            preds_map,
            version_stacks: FxHashMap::default(),
            ssa_values: Vec::with_capacity(512),
            next_value_id: 0,
            block_out_versions: FxHashMap::default(),
        }
    }

    // ========================================================================
    // Public entry point
    // ========================================================================

    /// Build SSA form
    pub fn build_ssa(&mut self) -> SSAInfo {
        // 1. Compute the dominator tree
        let doms = self.compute_dominators();

        // 2. Compute dominance frontiers
        let frontiers = self.compute_dominance_frontiers(&doms);

        // 3. Insert Phi nodes (iterate to a fixed point)
        let phis = self.insert_phi_nodes(&frontiers);

        // 4. Rename variables
        let dom_children = self.build_dom_children(&doms);
        let entry = BlockId(0);
        self.rename_block(entry, &dom_children);

        // 5. Resolve Phi operands
        self.resolve_phi_operands(&phis);

        SSAInfo { values: self.ssa_values.clone(), phis, idom: doms }
    }

    // ========================================================================
    // Step 1: dominator tree
    // ========================================================================

    fn compute_dominators(&self) -> Vec<Option<BlockId>> {
        let n = self.block_count as usize;
        let mut doms: Vec<Option<BlockId>> = vec![None; n];
        let entry = BlockId(0);
        doms[0] = Some(entry);

        let mut changed = true;
        while changed {
            changed = false;
            for i in 1..n {
                let bid = BlockId(i as u32);
                let preds =
                    self.preds_map.get(&bid).cloned().unwrap_or_default();
                // Find the first predecessor whose dom is defined as the
                // starting point
                let mut new_dom: Option<BlockId> = None;
                for pred in &preds {
                    if let Some(pred_dom) = doms[pred.0 as usize] {
                        new_dom = Some(pred_dom);
                        break;
                    }
                }
                // Intersect with the remaining predecessors whose dom is
                // defined
                for pred in &preds {
                    if let Some(pred_dom) = doms[pred.0 as usize] {
                        if new_dom.is_none() {
                            new_dom = Some(pred_dom);
                        } else {
                            new_dom =
                                Self::intersect(new_dom, Some(pred_dom), &doms);
                        }
                    }
                }
                if new_dom.is_none() {
                    // No predecessor has a defined dom; keep the current
                    // value
                    continue;
                }
                if doms[i] != new_dom {
                    doms[i] = new_dom;
                    changed = true;
                }
            }
        }

        doms
    }

    /// The lowest common ancestor of two nodes in the dominator tree
    fn intersect(
        a: Option<BlockId>,
        b: Option<BlockId>,
        doms: &[Option<BlockId>],
    ) -> Option<BlockId> {
        // Walk up the tree using doms as the immediate dominator until
        // the two meet
        let (mut f1, mut f2) = (a, b);
        // Add an upper bound to avoid an infinite loop
        let max_steps = doms.len();
        let mut steps = 0;
        while f1 != f2 && steps < max_steps {
            match (f1, f2) {
                (Some(id1), Some(id2)) => {
                    let idx1 = id1.0 as usize;
                    let idx2 = id2.0 as usize;
                    if idx1 > idx2 {
                        f1 = doms[idx1];
                    } else {
                        f2 = doms[idx2];
                    }
                }
                _ => return None,
            }
            steps += 1;
        }
        f1
    }

    // ========================================================================
    // Step 2: dominance frontiers
    // ========================================================================

    fn compute_dominance_frontiers(
        &self,
        doms: &[Option<BlockId>],
    ) -> FxHashMap<BlockId, Vec<BlockId>> {
        let mut df: FxHashMap<BlockId, Vec<BlockId>> = FxHashMap::default();

        // Standard DF algorithm: for each edge A -> B
        for bid in 0..self.block_count {
            let b = BlockId(bid);
            let preds = self.preds_map.get(&b).cloned().unwrap_or_default();
            for &runner in &preds {
                let mut runner = runner;
                let mut df_steps = 0;
                let max_df_steps = (self.block_count as usize) * 2;
                // Walk up the dominator tree until runner dominates b
                while (runner.0 as usize) < (self.block_count as usize)
                    && !self.dominates(doms, runner, b)
                    && df_steps < max_df_steps
                {
                    df.entry(runner).or_default().push(b);
                    // Move to the immediate dominator of runner
                    runner = match doms[runner.0 as usize] {
                        Some(idom) => idom,
                        None => break,
                    };
                    df_steps += 1;
                }
            }
        }

        // De-duplicate
        for v in df.values_mut() {
            v.sort_by_key(|id| id.0);
            v.dedup();
        }

        df
    }

    fn dominates(
        &self,
        doms: &[Option<BlockId>],
        a: BlockId,
        b: BlockId,
    ) -> bool {
        if a == b {
            return true;
        }
        let mut cur = b;
        let mut steps = 0;
        let max_steps = doms.len() + 1;
        while steps < max_steps {
            let next = doms[cur.0 as usize];
            match next {
                Some(idom) => {
                    if idom == a {
                        return true;
                    }
                    if idom == cur {
                        return false; // entry block
                    }
                    cur = idom;
                }
                None => return false,
            }
            steps += 1;
        }
        false
    }

    fn build_dom_children(
        &self,
        doms: &[Option<BlockId>],
    ) -> FxHashMap<BlockId, Vec<BlockId>> {
        let mut children: FxHashMap<BlockId, Vec<BlockId>> =
            FxHashMap::default();
        for i in 0..self.block_count {
            let bid = BlockId(i);
            if let Some(idom) = doms[i as usize] {
                if idom != bid {
                    children.entry(idom).or_default().push(bid);
                }
            }
        }
        children
    }

    // ========================================================================
    // Step 3: insert Phi nodes (iterate to a fixed point)
    // ========================================================================

    fn insert_phi_nodes(
        &mut self,
        frontiers: &FxHashMap<BlockId, Vec<BlockId>>,
    ) -> Vec<PhiInfo> {
        let assigned_vars = self.collect_assigned_vars();
        let mut phis: Vec<PhiInfo> = Vec::new();

        // Track which blocks already have a phi for a given variable
        let mut has_phi: FxHashMap<(BlockId, SymbolId), SSAValueId> =
            FxHashMap::default();

        // Iterate DF+: for each assigned variable, insert phis into the
        // blocks of DF+
        for (var, ty) in &assigned_vars {
            let mut worklist: Vec<BlockId> = Vec::new();
            let mut in_worklist: FxHashMap<BlockId, bool> =
                FxHashMap::default();

            // Initial: all blocks that assign to var
            for bid in 0..self.block_count {
                let b = BlockId(bid);
                if self.is_var_assigned_in_block(*var, b) {
                    if !in_worklist.contains_key(&b) {
                        worklist.push(b);
                        in_worklist.insert(b, true);
                    }
                }
            }

            while let Some(block) = worklist.pop() {
                if let Some(df_blocks) = frontiers.get(&block) {
                    for &df_block in df_blocks {
                        if has_phi.contains_key(&(df_block, *var)) {
                            continue;
                        }
                        // Insert the Phi
                        let phi_value_id =
                            self.insert_phi_value(*var, *ty, df_block);
                        has_phi.insert((df_block, *var), phi_value_id);
                        phis.push(PhiInfo {
                            var: *var,
                            ty: *ty,
                            block: df_block,
                            value: phi_value_id,
                            phi_node: self.pool.alloc_node(
                                IRKind::HIRPhi { ty: *ty },
                                &[],
                                &[],
                            ),
                        });
                        // Add df_block to the worklist as well (DF+)
                        if !in_worklist.contains_key(&df_block) {
                            worklist.push(df_block);
                            in_worklist.insert(df_block, true);
                        }
                    }
                }
            }
        }

        phis
    }

    fn collect_assigned_vars(&self) -> Vec<(SymbolId, TypeId)> {
        let mut vars = Vec::new();
        for bid in 0..self.block_count {
            let b = BlockId(bid);
            if let Some(nodes) = (self.get_block_nodes)(b) {
                for node_id in nodes {
                    if let IRKind::Assign { .. } = self.pool.kind(node_id) {
                        let data = self.pool.data_in(node_id);
                        if let Some(&lhs) = data.first() {
                            if let IRKind::Ref { symbol, ty } =
                                self.pool.kind(lhs)
                            {
                                if !vars.iter().any(|(s, _)| *s == *symbol) {
                                    vars.push((*symbol, *ty));
                                }
                            }
                        }
                    }
                }
            }
        }
        vars
    }

    fn is_var_assigned_in_block(
        &self,
        var: SymbolId,
        block_id: BlockId,
    ) -> bool {
        if let Some(nodes) = (self.get_block_nodes)(block_id) {
            for node_id in nodes {
                if let IRKind::Assign { .. } = self.pool.kind(node_id) {
                    let data = self.pool.data_in(node_id);
                    if let Some(&lhs) = data.first() {
                        if let IRKind::Ref { symbol, .. } = self.pool.kind(lhs)
                        {
                            if *symbol == var {
                                return true;
                            }
                        }
                    }
                }
            }
        }
        false
    }

    fn insert_phi_value(
        &mut self,
        var: SymbolId,
        ty: TypeId,
        _block_id: BlockId,
    ) -> SSAValueId {
        let id = self.alloc_value_id();
        let mut value = SSAValue::new(var, ty, 0);
        value.is_phi = true;
        value.id = id;
        self.ssa_values.push(value);
        id
    }

    // ========================================================================
    // Step 4: rename variables
    // ========================================================================

    fn rename_block(
        &mut self,
        block_id: BlockId,
        dom_children: &FxHashMap<BlockId, Vec<BlockId>>,
    ) {
        // Save a snapshot of the version stacks (only the count of
        // currently pushed entries)
        let snapshot: FxHashMap<SymbolId, usize> =
            self.version_stacks.iter().map(|(k, v)| (*k, v.len())).collect();

        // Traverse the nodes in the block
        if let Some(nodes) = (self.get_block_nodes)(block_id) {
            let nodes = nodes.clone();
            for node_id in nodes {
                self.rename_node(node_id);
            }
        }

        // Record the exit versions of the block
        let out_versions: FxHashMap<SymbolId, SSAValueId> =
            self.snapshot_current_versions();
        self.block_out_versions.insert(block_id, out_versions);

        // Recursively process the dominator-tree children
        if let Some(children) = dom_children.get(&block_id) {
            let children = children.clone();
            for child in children {
                self.rename_block(child, dom_children);
            }
        }

        // Restore the version stacks
        for (var, len) in snapshot {
            if let Some(stack) = self.version_stacks.get_mut(&var) {
                stack.truncate(len);
            }
        }
    }

    fn rename_node(&mut self, node_id: NodeId) {
        let kind = self.pool.kind(node_id).clone();
        let data = self.pool.data_in(node_id).to_vec();

        match &kind {
            IRKind::HIRPhi { .. } => {
                // The Phi node is at the block head; its lhs is a new
                // version
                // Not handled here -- Phi operands are handled in
                // resolve_phi_operands
            }
            IRKind::Assign { .. } => {
                // First rename the rhs
                if let Some(&rhs) = data.get(1) {
                    if let Some(replacement) = self.try_rename_ref(rhs) {
                        self.pool.set_data_in_at(node_id, 1, replacement);
                    }
                }
                // Then handle the lhs: create a new version
                if let Some(&lhs) = data.first() {
                    let lhs_kind = self.pool.kind(lhs).clone();
                    if let IRKind::Ref { symbol, ty } = lhs_kind {
                        let version = self
                            .version_stacks
                            .get(&symbol)
                            .map(|v| v.len() as u32)
                            .unwrap_or(0);
                        let new_id = self.alloc_value_id();
                        let mut value = SSAValue::new(symbol, ty, version);
                        value.id = new_id;
                        value.def_node = Some(node_id);
                        self.ssa_values.push(value);
                        self.version_stacks
                            .entry(symbol)
                            .or_default()
                            .push(new_id);
                    }
                }
            }
            IRKind::Ref { .. } => {
                // A standalone Ref in a block (e.g. in the condition of
                // an If/Switch) is handled along with the parent node
                // traversal; skip here
            }
            _ => {
                // Recursively process the child nodes (nested children in
                // data_in)
                for (i, &child) in data.iter().enumerate() {
                    if matches!(self.pool.kind(child), IRKind::Ref { .. }) {
                        if let Some(replacement) = self.try_rename_ref(child) {
                            self.pool.set_data_in_at(node_id, i, replacement);
                        }
                    }
                }
            }
        }
    }

    /// If node is a Ref, return the replacement SSA value for it
    fn try_rename_ref(&self, node_id: NodeId) -> Option<NodeId> {
        if let IRKind::Ref { symbol, .. } = self.pool.kind(node_id) {
            if let Some(stack) = self.version_stacks.get(&symbol) {
                if let Some(&ssa_id) = stack.last() {
                    if let Some(value) = self.ssa_values.get(ssa_id.0 as usize)
                    {
                        if let Some(def) = value.def_node {
                            // When def_node is an Assign, return its LHS
                            // (the Ref node) rather than the whole Assign
                            // node
                            if matches!(
                                self.pool.kind(def),
                                IRKind::Assign { .. }
                            ) {
                                return self.pool.data_in(def).first().copied();
                            }
                            return Some(def);
                        }
                    }
                }
            }
            // No version = uninitialized value; keep the original Ref
            None
        } else {
            None
        }
    }

    fn snapshot_current_versions(&self) -> FxHashMap<SymbolId, SSAValueId> {
        let mut m = FxHashMap::default();
        for (sym, stack) in &self.version_stacks {
            if let Some(&top) = stack.last() {
                m.insert(*sym, top);
            }
        }
        m
    }

    // ========================================================================
    // Step 5: resolve Phi operands
    // ========================================================================

    fn resolve_phi_operands(&mut self, phis: &[PhiInfo]) {
        for phi in phis {
            let mut operands = Vec::new();
            let preds =
                self.preds_map.get(&phi.block).cloned().unwrap_or_default();
            for &pred in &preds {
                let version =
                    self.find_var_version_at_block_exit(pred, phi.var);
                operands.push((pred, version));
            }
            if let Some(value) = self.ssa_values.get_mut(phi.value.0 as usize) {
                value.phi_operands = operands;
            }
        }
    }

    fn find_var_version_at_block_exit(
        &self,
        block_id: BlockId,
        var: SymbolId,
    ) -> SSAValueId {
        self.block_out_versions
            .get(&block_id)
            .and_then(|m| m.get(&var))
            .copied()
            .unwrap_or(SSAValueId::INVALID)
    }

    // ========================================================================
    // Helpers
    // ========================================================================

    fn alloc_value_id(&mut self) -> SSAValueId {
        let id = SSAValueId(self.next_value_id);
        self.next_value_id += 1;
        id
    }
}
