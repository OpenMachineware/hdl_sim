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

//! HIR memory pool (Sea-of-Nodes style).
//!
//! Design:
//! - Nodes are stored in a `Vec<IRNode>`; NodeId is the index into it
//!   (no unsafe, no RefCell).
//! - All control and data edges are stored in two global `Vec<NodeId>`
//!   (control_edges / data_edges).
//! - Each node holds two `EdgeRange`s pointing to contiguous intervals
//!   [offset, offset+len) within control_edges / data_edges.
//! - Nodes are immovable once allocated: NodeId is used only as an index.
//!
//! After HIR construction, `split()` partitions the pool by Process into:
//! - `PoolReader`: a unified read-only view (shared nodes + all Process nodes
//!   + extension nodes)
//! - `ProcessSubPool`: a mutable sub-pool exclusive to each Process
//!   (optimization passes allocate/rewrite here)

use crate::hir::node::{EdgeRange, IRKind, IRNode, NodeId};
use rustc_hash::FxHashSet;

// ============================================================================
// HIRPool — HIR construction phase (for sequential building)
// ============================================================================

/// HIR node pool.
///
/// Owns all HIR nodes and edges. Can be moved as a whole (not tied to an
/// Arena lifetime).
#[derive(Clone)]
pub struct HIRPool {
    /// Node table (NodeId = index)
    nodes: Vec<IRNode>,
    /// Global control-edge pool
    control_edges: Vec<NodeId>,
    /// Global data-edge pool
    data_edges: Vec<NodeId>,
}

impl HIRPool {
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn new() -> Self {
        HIRPool {
            nodes: Vec::with_capacity(1024),
            control_edges: Vec::with_capacity(4096),
            data_edges: Vec::with_capacity(4096),
        }
    }

    /// Reserves capacity.
    pub fn reserve(&mut self, nodes: usize, edges: usize) {
        self.nodes.reserve(nodes);
        let e = edges.max(nodes);
        self.control_edges.reserve(e);
        self.data_edges.reserve(e);
    }

    /// Allocates a new node.
    pub fn alloc_node(
        &mut self,
        kind: IRKind,
        control_in: &[NodeId],
        data_in: &[NodeId],
    ) -> NodeId {
        let ctrl_range = EdgeRange {
            offset: self.control_edges.len() as u32,
            len: control_in.len() as u16,
        };
        self.control_edges.extend_from_slice(control_in);

        let data_range = EdgeRange {
            offset: self.data_edges.len() as u32,
            len: data_in.len() as u16,
        };
        self.data_edges.extend_from_slice(data_in);

        let id = NodeId(self.nodes.len() as u32);
        self.nodes.push(IRNode {
            kind,
            control_in: ctrl_range,
            data_in: data_range,
            is_dead: false,
        });
        id
    }

    #[inline]
    pub fn node(&self, id: NodeId) -> &IRNode {
        &self.nodes[id.0 as usize]
    }

    #[inline]
    pub fn kind(&self, id: NodeId) -> &IRKind {
        &self.nodes[id.0 as usize].kind
    }

    #[inline]
    pub fn num_nodes(&self) -> usize {
        self.nodes.len()
    }

    #[inline]
    pub fn num_control_edges(&self) -> usize {
        self.control_edges.len()
    }

    #[inline]
    pub fn num_data_edges(&self) -> usize {
        self.data_edges.len()
    }

    #[inline]
    pub fn control_in(&self, id: NodeId) -> &[NodeId] {
        let r = self.nodes[id.0 as usize].control_in;
        &self.control_edges
            [r.offset as usize..(r.offset + r.len as u32) as usize]
    }

    #[inline]
    pub fn data_in(&self, id: NodeId) -> &[NodeId] {
        let r = self.nodes[id.0 as usize].data_in;
        &self.data_edges[r.offset as usize..(r.offset + r.len as u32) as usize]
    }

    #[inline]
    pub fn control_in_len(&self, id: NodeId) -> usize {
        self.nodes[id.0 as usize].control_in.len as usize
    }

    #[inline]
    pub fn data_in_len(&self, id: NodeId) -> usize {
        self.nodes[id.0 as usize].data_in.len as usize
    }

    pub fn iter(&self) -> impl Iterator<Item = (NodeId, &IRNode)> + '_ {
        self.nodes.iter().enumerate().map(|(i, n)| (NodeId(i as u32), n))
    }

    pub fn iter_kinds(&self) -> impl Iterator<Item = &IRKind> + '_ {
        self.nodes.iter().map(|n| &n.kind)
    }

    pub fn iter_ids(&self) -> impl Iterator<Item = NodeId> + '_ {
        (0..self.nodes.len() as u32).map(NodeId)
    }

    /// Creates a read-only view (treats the entire pool as shared nodes).
    /// Used for scenarios such as tests that do not need process splitting.
    pub fn view(&self) -> PoolReader {
        PoolReader {
            shared_nodes: self.nodes.clone(),
            shared_ctrl: self.control_edges.clone(),
            shared_data: self.data_edges.clone(),
            shared_count: self.nodes.len() as u32,
            proc_ranges: vec![],
            ext_ranges: vec![],
        }
    }

    /// For tests: consumes `HIRPool` and wraps it into the
    /// `(PoolReader, ProcessSubPool)` needed by a single-process `OptPool`.
    ///
    /// The reader contains a copy of all nodes (for scanning); the
    /// ProcessSubPool contains all nodes (for optimization mutation).
    /// Cost: node data is copied once more. Test-only.
    pub fn into_test_opt(self) -> (PoolReader, ProcessSubPool) {
        let count = self.nodes.len() as u32;
        let reader = self.view(); // copy for scanning
        (
            reader,
            ProcessSubPool {
                process_node_id: NodeId(0),
                nodes: self.nodes,
                control_edges: self.control_edges,
                data_edges: self.data_edges,
                start_id: 0,
                end_id: count,
                local_ids: (0..count).collect(),
                ext_nodes: vec![],
                ext_ctrl: vec![],
                ext_data: vec![],
                ext_base: 5000000,
                dead_set: rustc_hash::FxHashSet::default(),
            },
        )
    }

    /// For tests: restores an `HIRPool` from the `into_test_opt` state.
    /// Merges the original and extension nodes and renumbers them.
    pub fn from_test_opt(proc: ProcessSubPool) -> Self {
        use rustc_hash::FxHashMap;

        // Merge nodes: original + extension, renumber
        let mut remap: FxHashMap<NodeId, NodeId> = FxHashMap::default();

        // Original nodes keep their IDs
        for i in 0..proc.nodes.len() {
            remap.insert(NodeId(i as u32), NodeId(i as u32));
        }
        // Extension nodes get renumbered
        for i in 0..proc.ext_nodes.len() {
            remap.insert(
                NodeId(proc.ext_base + i as u32),
                NodeId((proc.nodes.len() + i) as u32),
            );
        }

        let mut nodes = proc.nodes;
        let mut ctrl = proc.control_edges;
        let mut data = proc.data_edges;

        // Extension nodes
        for mut node in proc.ext_nodes {
            node.control_in = EdgeRange {
                offset: ctrl.len() as u32,
                len: node.control_in.len,
            };
            node.data_in =
                EdgeRange { offset: data.len() as u32, len: node.data_in.len };
            nodes.push(node);
        }
        ctrl.extend(proc.ext_ctrl);
        data.extend(proc.ext_data);

        // Remap all edges
        for e in ctrl.iter_mut().chain(data.iter_mut()) {
            if let Some(&new_id) = remap.get(e) {
                *e = new_id;
            }
        }

        HIRPool { nodes, control_edges: ctrl, data_edges: data }
    }

    // ——— Mutation methods (HIR construction phase only) ———

    pub fn set_data_in_at(&mut self, id: NodeId, idx: usize, target: NodeId) {
        let r = self.nodes[id.0 as usize].data_in;
        self.data_edges[(r.offset as usize) + idx] = target;
    }

    pub fn set_control_in_at(
        &mut self,
        id: NodeId,
        idx: usize,
        target: NodeId,
    ) {
        let r = self.nodes[id.0 as usize].control_in;
        self.control_edges[(r.offset as usize) + idx] = target;
    }

    pub fn replace_all_data_in(&mut self, id: NodeId, new_targets: &[NodeId]) {
        let r = self.nodes[id.0 as usize].data_in;
        let start = r.offset as usize;
        let end = start + r.len as usize;
        assert_eq!(end - start, new_targets.len());
        self.data_edges[start..end].copy_from_slice(new_targets);
    }

    pub fn replace_all_control_in(
        &mut self,
        id: NodeId,
        new_targets: &[NodeId],
    ) {
        let r = self.nodes[id.0 as usize].control_in;
        let start = r.offset as usize;
        let end = start + r.len as usize;
        assert_eq!(end - start, new_targets.len());
        self.control_edges[start..end].copy_from_slice(new_targets);
    }

    pub fn clone_node_with_data(
        &mut self,
        id: NodeId,
        new_data: &[NodeId],
    ) -> NodeId {
        let ctrl = self.control_in(id).to_vec();
        self.alloc_node(self.kind(id).clone(), &ctrl, new_data)
    }

    pub fn mark_dead(&mut self, id: NodeId) {
        self.nodes[id.0 as usize].is_dead = true;
    }

    pub fn is_dead(&self, id: NodeId) -> bool {
        self.nodes[id.0 as usize].is_dead
    }

    // ========================================================================
    // split: partitions HIRPool into a read-only pool + writable sub-pools
    // ========================================================================

    /// Consumes HIRPool, splitting it along Process boundaries into:
    /// - `PoolReader`: a unified read-only view
    /// - `Vec<ProcessSubPool>`: a mutable sub-pool per Process
    ///
    /// After splitting, each Process's optimization pass can safely run in
    /// parallel on multiple threads.
    pub fn split(self) -> (PoolReader, Vec<ProcessSubPool>) {
        // 1. Scan all Process nodes
        let mut process_nodes: Vec<(NodeId, u32)> = Vec::new();
        for (i, node) in self.nodes.iter().enumerate() {
            if matches!(node.kind, IRKind::Process { .. }) {
                process_nodes.push((NodeId(i as u32), i as u32));
            }
        }

        if process_nodes.is_empty() {
            // No Process: everything becomes a shared node
            let shared_count = self.nodes.len() as u32;
            let reader = PoolReader {
                shared_nodes: self.nodes,
                shared_ctrl: self.control_edges,
                shared_data: self.data_edges,
                shared_count,
                proc_ranges: Vec::new(),
                ext_ranges: Vec::new(),
            };
            return (reader, Vec::new());
        }

        // 2. BFS each Process to collect the nodes it owns
        let total_nodes = self.nodes.len() as u32;
        let mut owner: Vec<u32> = vec![total_nodes; self.nodes.len()]; // u32 max = shared
        let mut proc_ranges: Vec<(u32, u32, u32)> = Vec::new(); // (proc_idx, start, end)

        for (pid, &(proc_node, _)) in process_nodes.iter().enumerate() {
            let mut reachable = FxHashSet::default();
            let mut stack = Vec::new();

            // BFS starts from the Process node's body (control_in[0])
            let body_start = self.nodes[proc_node.0 as usize].control_in;
            if body_start.len > 0 {
                let ctrl = self.control_in(proc_node);
                for &child in ctrl {
                    stack.push(child);
                }
            }
            // Also start from data_in (a Process may link child statements
            // through data_in)
            let data = self.data_in(proc_node).to_vec();
            for &child in &data {
                stack.push(child);
            }

            while let Some(node) = stack.pop() {
                if node.0 >= total_nodes {
                    continue;
                }
                if !reachable.insert(node.0) {
                    continue;
                }
                // Do not cross Process boundaries
                if node != proc_node
                    && matches!(
                        self.nodes[node.0 as usize].kind,
                        IRKind::Process { .. }
                    )
                {
                    continue;
                }
                // Do not include top-level module nodes (Module/Port/Signal...)
                if matches!(
                    self.nodes[node.0 as usize].kind,
                    IRKind::Module { .. }
                        | IRKind::Port { .. }
                        | IRKind::Signal { .. }
                ) {
                    continue;
                }
                // Traverse child nodes
                for &child in self.control_in(node) {
                    stack.push(child);
                }
                let di = self.data_in(node).to_vec();
                for &child in &di {
                    stack.push(child);
                }
            }

            // Record ownership
            for &nid in &reachable {
                if nid < owner.len() as u32 {
                    owner[nid as usize] = pid as u32;
                }
            }

            // Find this Process's node ID range
            let mut min_id = total_nodes;
            let mut max_id = 0u32;
            for &nid in &reachable {
                if nid < min_id {
                    min_id = nid;
                }
                if nid > max_id {
                    max_id = nid;
                }
            }
            if min_id < total_nodes {
                proc_ranges.push((pid as u32, min_id, max_id + 1));
            }
        }

        // Mark all process nodes as owned (not shared) in the owner map
        // Nodes without a process owner → shared

        // 3. Build the sub-pools
        let shared_count = self.nodes.len() as u32; // shared nodes keep original index
        let mut shared_nodes = self.nodes;
        let shared_ctrl = self.control_edges;
        let shared_data = self.data_edges;

        let sub_pools: Vec<ProcessSubPool> = process_nodes
            .iter()
            .enumerate()
            .map(|(pid, &(_pnode, pidx))| {
                // `owner` stores the *sequential* process index (from the BFS
                // loop), so compare against `pid`, not the global `pidx`.
                let pnode_id = pid as u32;
                // Find all nodes owned by this Process
                let mut local_nodes: Vec<IRNode> = Vec::new();
                let mut local_ctrl: Vec<NodeId> = Vec::new();
                let mut local_data: Vec<NodeId> = Vec::new();
                // First pass: collect node IDs in order
                let mut owned_ids: Vec<u32> = Vec::new();
                for (i, &o) in owner.iter().enumerate() {
                    if o == pnode_id {
                        owned_ids.push(i as u32);
                    }
                }
                owned_ids.sort_unstable();

                // Build the global→local mapping
                for &gi in &owned_ids {
                    // Copy the node
                    let mut node = shared_nodes[gi as usize].clone();

                    // Remap edges: compute local offset
                    let old_ctrl_offset = node.control_in.offset;
                    let old_ctrl_len = node.control_in.len as usize;
                    node.control_in.offset = local_ctrl.len() as u32;
                    // Copy edges (NodeId values stay global — they point to shared or other nodes)
                    let ctrl_slice: Vec<NodeId> = shared_ctrl[old_ctrl_offset
                        as usize
                        ..(old_ctrl_offset as usize + old_ctrl_len)]
                        .to_vec();
                    local_ctrl.extend_from_slice(&ctrl_slice);

                    let old_data_offset = node.data_in.offset;
                    let old_data_len = node.data_in.len as usize;
                    node.data_in.offset = local_data.len() as u32;
                    let data_slice: Vec<NodeId> = shared_data[old_data_offset
                        as usize
                        ..(old_data_offset as usize + old_data_len)]
                        .to_vec();
                    local_data.extend_from_slice(&data_slice);

                    local_nodes.push(node);
                }

                // Record ext_base: use a high range starting from total_nodes + 1_000_000 * pidx
                let ext_base = total_nodes + 1_000_000 * (pidx as u32 + 1);

                ProcessSubPool {
                    process_node_id: NodeId(pidx),
                    nodes: local_nodes,
                    control_edges: local_ctrl,
                    data_edges: local_data,
                    start_id: *owned_ids.first().unwrap_or(&0),
                    end_id: owned_ids.last().map(|x| x + 1).unwrap_or(0),
                    local_ids: owned_ids.clone(),
                    ext_base,
                    ext_nodes: Vec::new(),
                    ext_ctrl: Vec::new(),
                    ext_data: Vec::new(),
                    dead_set: FxHashSet::default(),
                }
            })
            .collect();

        // 4. Build PoolReader
        // Mark process-owned nodes in shared pool as dead (they're now in sub_pools)
        for (i, &o) in owner.iter().enumerate() {
            if o < process_nodes.len() as u32 {
                shared_nodes[i].is_dead = true;
            }
        }

        let reader = PoolReader {
            shared_nodes,
            shared_ctrl,
            shared_data,
            shared_count,
            proc_ranges: proc_ranges
                .into_iter()
                .map(|(pid, s, e)| (s, e, pid as usize))
                .collect(),
            ext_ranges: sub_pools
                .iter()
                .map(|p| (p.ext_base, p.ext_base + 500_000))
                .collect(),
        };

        (reader, sub_pools)
    }
}

impl Default for HIRPool {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// PoolReader — unified read-only view (thread-safe)
// ============================================================================

/// A unified read-only view across all sub-pools.
///
/// Has no `&mut self` methods, so it can be shared across threads.
pub struct PoolReader {
    /// Shared nodes (Module, Port, Signal, etc.), keeping their original indices
    shared_nodes: Vec<IRNode>,
    shared_ctrl: Vec<NodeId>,
    shared_data: Vec<NodeId>,
    /// Number of shared nodes (ids < shared_count are shared nodes)
    shared_count: u32,

    /// Process original-node ranges: [(start, end, proc_idx)]
    proc_ranges: Vec<(u32, u32, usize)>,
    /// Process extension-node ranges: [(ext_base, ext_max)]
    ext_ranges: Vec<(u32, u32)>,
}

impl PoolReader {
    #[inline]
    pub fn len(&self) -> usize {
        self.shared_nodes.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.shared_nodes.is_empty()
    }

    #[inline]
    pub fn num_nodes(&self) -> usize {
        self.shared_nodes.len()
    }

    /// Finds the sub-pool to which node_id belongs.
    /// Returns `None` for the shared pool, `Some(proc_idx)` for the
    /// corresponding ProcessSubPool.
    #[inline]
    fn resolve(&self, id: NodeId) -> Option<usize> {
        if id.0 < self.shared_count {
            return None; // shared pool
        }
        // Search the original ranges
        for &(start, end, pi) in &self.proc_ranges {
            if id.0 >= start && id.0 < end {
                return Some(pi);
            }
        }
        // Search the extension ranges
        for (pi, &(ext_base, ext_max)) in self.ext_ranges.iter().enumerate() {
            if id.0 >= ext_base && id.0 < ext_max {
                return Some(pi);
            }
        }
        None
    }

    #[inline]
    pub fn kind(&self, id: NodeId) -> &IRKind {
        match self.resolve(id) {
            None => &self.shared_nodes[id.0 as usize].kind,
            // PoolReader does not hold a ProcessSubPool reference; the caller
            // must fetch the correct ProcessSubPool itself. Only shared nodes
            // are supported here; Process nodes are obtained via
            // ProcessSubPool.kind().
            Some(_) => {
                // fallback: try reading from the shared pool (a node may be
                // marked dead yet still readable)
                &self.shared_nodes[id.0 as usize].kind
            }
        }
    }

    #[inline]
    pub fn data_in(&self, id: NodeId) -> &[NodeId] {
        let r = self.shared_nodes[id.0 as usize].data_in;
        &self.shared_data[r.offset as usize..(r.offset + r.len as u32) as usize]
    }

    #[inline]
    pub fn control_in(&self, id: NodeId) -> &[NodeId] {
        let r = self.shared_nodes[id.0 as usize].control_in;
        &self.shared_ctrl[r.offset as usize..(r.offset + r.len as u32) as usize]
    }

    #[inline]
    pub fn control_in_len(&self, id: NodeId) -> usize {
        self.shared_nodes[id.0 as usize].control_in.len as usize
    }

    #[inline]
    pub fn data_in_len(&self, id: NodeId) -> usize {
        self.shared_nodes[id.0 as usize].data_in.len as usize
    }

    #[inline]
    pub fn is_dead(&self, id: NodeId) -> bool {
        self.shared_nodes[id.0 as usize].is_dead
    }

    pub fn iter(&self) -> impl Iterator<Item = (NodeId, &IRNode)> + '_ {
        self.shared_nodes.iter().enumerate().map(|(i, n)| (NodeId(i as u32), n))
    }

    pub fn iter_ids(&self) -> impl Iterator<Item = NodeId> + '_ {
        (0..self.shared_nodes.len() as u32).map(NodeId)
    }
}

// ============================================================================
// ProcessSubPool — a mutable sub-pool for a single Process
// ============================================================================

/// A node sub-pool for a single Process.
///
/// Owns all nodes and edges of that Process and supports the mutation
/// operations of optimization passes. `&mut ProcessSubPool` guarantees
/// exclusive access, so it can safely run in parallel across threads.
pub struct ProcessSubPool {
    /// The Process node ID this sub-pool corresponds to (global namespace)
    pub process_node_id: NodeId,
    /// Original nodes (split from HIRPool; local indices)
    nodes: Vec<IRNode>,
    /// Original control edges (NodeId values are global)
    control_edges: Vec<NodeId>,
    /// Original data edges (NodeId values are global)
    data_edges: Vec<NodeId>,

    /// This Process's NodeId range in the global namespace: [start_id, end_id)
    pub start_id: u32,
    pub end_id: u32,
    /// Global NodeId of each original node, indexed by local index.
    /// Kept in sync with `nodes`; needed because owned nodes are not
    /// guaranteed to be contiguous in the global namespace.
    local_ids: Vec<u32>,

    /// Base ID of extension nodes (new nodes allocated by optimization passes
    /// start from here)
    ext_base: u32,
    /// Nodes allocated at runtime
    ext_nodes: Vec<IRNode>,
    ext_ctrl: Vec<NodeId>,
    ext_data: Vec<NodeId>,

    /// Dead-node set (local index → whether dead)
    dead_set: FxHashSet<u32>,
}

impl ProcessSubPool {
    /// Converts a global NodeId to this pool's local index.
    /// For extension nodes, returns a local index (offset from ext_base).
    /// Returns None for nodes not belonging to this pool.
    #[inline]
    pub fn try_local(&self, id: NodeId) -> Option<u32> {
        if id.0 >= self.start_id && id.0 < self.end_id {
            // Original node: owned ids may be non-contiguous, so look it up
            // in the global→local index instead of subtracting start_id.
            self.local_ids.binary_search(&id.0).ok().map(|i| i as u32)
        } else if id.0 >= self.ext_base
            && id.0 < self.ext_base + self.ext_nodes.len() as u32
        {
            Some((id.0 - self.ext_base) + self.nodes.len() as u32)
        } else {
            None
        }
    }

    /// Checks whether a local index is dead
    #[inline]
    fn is_local_dead(&self, local: u32) -> bool {
        if local < self.nodes.len() as u32 {
            self.nodes[local as usize].is_dead || self.dead_set.contains(&local)
        } else {
            let ext_idx = local - self.nodes.len() as u32;
            (ext_idx as usize) < self.ext_nodes.len()
                && self.ext_nodes[ext_idx as usize].is_dead
        }
    }

    // ========================================================================
    // Read methods (nodes of this pool)
    // ========================================================================

    #[inline]
    pub fn kind(&self, id: NodeId) -> Option<&IRKind> {
        let local = self.try_local(id)?;
        if local < self.nodes.len() as u32 {
            Some(&self.nodes[local as usize].kind)
        } else {
            let ext_idx = local - self.nodes.len() as u32;
            if (ext_idx as usize) < self.ext_nodes.len() {
                Some(&self.ext_nodes[ext_idx as usize].kind)
            } else {
                None
            }
        }
    }

    #[inline]
    pub fn data_in(&self, id: NodeId) -> &[NodeId] {
        let local = self.try_local(id).unwrap();
        if local < self.nodes.len() as u32 {
            let r = self.nodes[local as usize].data_in;
            &self.data_edges
                [r.offset as usize..(r.offset + r.len as u32) as usize]
        } else {
            let ext_idx = local - self.nodes.len() as u32;
            let r = self.ext_nodes[ext_idx as usize].data_in;
            &self.ext_data
                [r.offset as usize..(r.offset + r.len as u32) as usize]
        }
    }

    #[inline]
    pub fn control_in(&self, id: NodeId) -> &[NodeId] {
        let local = self.try_local(id).unwrap();
        if local < self.nodes.len() as u32 {
            let r = self.nodes[local as usize].control_in;
            &self.control_edges
                [r.offset as usize..(r.offset + r.len as u32) as usize]
        } else {
            let ext_idx = local - self.nodes.len() as u32;
            let r = self.ext_nodes[ext_idx as usize].control_in;
            &self.ext_data
                [r.offset as usize..(r.offset + r.len as u32) as usize]
        }
    }

    #[inline]
    pub fn control_in_len(&self, id: NodeId) -> usize {
        let local = self.try_local(id).unwrap();
        if local < self.nodes.len() as u32 {
            self.nodes[local as usize].control_in.len as usize
        } else {
            let ext_idx = local - self.nodes.len() as u32;
            self.ext_nodes[ext_idx as usize].control_in.len as usize
        }
    }

    #[inline]
    pub fn data_in_len(&self, id: NodeId) -> usize {
        let local = self.try_local(id).unwrap();
        if local < self.nodes.len() as u32 {
            self.nodes[local as usize].data_in.len as usize
        } else {
            let ext_idx = local - self.nodes.len() as u32;
            self.ext_nodes[ext_idx as usize].data_in.len as usize
        }
    }

    #[inline]
    pub fn is_dead(&self, id: NodeId) -> bool {
        self.try_local(id)
            .map(|local| self.is_local_dead(local))
            .unwrap_or(false)
    }

    pub fn len(&self) -> usize {
        self.nodes.len() + self.ext_nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty() && self.ext_nodes.is_empty()
    }

    // ========================================================================
    // Mutation methods
    // ========================================================================

    /// Allocates a new node (extension region). NodeId is globally unique
    /// (based on ext_base).
    pub fn alloc_node(
        &mut self,
        kind: IRKind,
        control_in: &[NodeId],
        data_in: &[NodeId],
    ) -> NodeId {
        let ctrl_range = EdgeRange {
            offset: self.ext_ctrl.len() as u32,
            len: control_in.len() as u16,
        };
        self.ext_ctrl.extend_from_slice(control_in);

        let data_range = EdgeRange {
            offset: self.ext_data.len() as u32,
            len: data_in.len() as u16,
        };
        self.ext_data.extend_from_slice(data_in);

        let ext_idx = self.ext_nodes.len() as u32;
        let id = NodeId(self.ext_base + ext_idx);
        self.ext_nodes.push(IRNode {
            kind,
            control_in: ctrl_range,
            data_in: data_range,
            is_dead: false,
        });
        id
    }

    /// Modifies a data edge
    pub fn set_data_in_at(&mut self, id: NodeId, idx: usize, target: NodeId) {
        let local = self.try_local(id).unwrap();
        if local < self.nodes.len() as u32 {
            let r = self.nodes[local as usize].data_in;
            self.data_edges[(r.offset as usize) + idx] = target;
        } else {
            let ext_idx = local - self.nodes.len() as u32;
            let r = self.ext_nodes[ext_idx as usize].data_in;
            self.ext_data[(r.offset as usize) + idx] = target;
        }
    }

    /// Modifies a control edge
    pub fn set_control_in_at(
        &mut self,
        id: NodeId,
        idx: usize,
        target: NodeId,
    ) {
        let local = self.try_local(id).unwrap();
        if local < self.nodes.len() as u32 {
            let r = self.nodes[local as usize].control_in;
            self.control_edges[(r.offset as usize) + idx] = target;
        } else {
            let ext_idx = local - self.nodes.len() as u32;
            let r = self.ext_nodes[ext_idx as usize].control_in;
            self.ext_ctrl[(r.offset as usize) + idx] = target;
        }
    }

    pub fn replace_all_data_in(&mut self, id: NodeId, new_targets: &[NodeId]) {
        let local = self.try_local(id).unwrap();
        if local < self.nodes.len() as u32 {
            let r = self.nodes[local as usize].data_in;
            let start = r.offset as usize;
            let end = start + r.len as usize;
            assert_eq!(end - start, new_targets.len());
            self.data_edges[start..end].copy_from_slice(new_targets);
        } else {
            let ext_idx = local - self.nodes.len() as u32;
            let r = self.ext_nodes[ext_idx as usize].data_in;
            let start = r.offset as usize;
            let end = start + r.len as usize;
            assert_eq!(end - start, new_targets.len());
            self.ext_data[start..end].copy_from_slice(new_targets);
        }
    }

    pub fn replace_all_control_in(
        &mut self,
        id: NodeId,
        new_targets: &[NodeId],
    ) {
        let local = self.try_local(id).unwrap();
        if local < self.nodes.len() as u32 {
            let r = self.nodes[local as usize].control_in;
            let start = r.offset as usize;
            let end = start + r.len as usize;
            assert_eq!(end - start, new_targets.len());
            self.control_edges[start..end].copy_from_slice(new_targets);
        } else {
            let ext_idx = local - self.nodes.len() as u32;
            let r = self.ext_nodes[ext_idx as usize].control_in;
            let start = r.offset as usize;
            let end = start + r.len as usize;
            assert_eq!(end - start, new_targets.len());
            self.ext_ctrl[start..end].copy_from_slice(new_targets);
        }
    }

    pub fn mark_dead(&mut self, id: NodeId) {
        if let Some(local) = self.try_local(id) {
            if local < self.nodes.len() as u32 {
                self.nodes[local as usize].is_dead = true;
                self.dead_set.insert(local);
            } else {
                let ext_idx = local - self.nodes.len() as u32;
                if (ext_idx as usize) < self.ext_nodes.len() {
                    self.ext_nodes[ext_idx as usize].is_dead = true;
                }
            }
        }
    }
}

// ============================================================================
// Unified query helpers: lookups across PoolReader + ProcessSubPool
// ============================================================================

/// Queries a node's kind from the shared pool or a Process sub-pool.
/// Looks in ProcessSubPool first; if not found, falls back to PoolReader
/// (the shared pool).
#[inline]
pub fn resolve_kind<'a>(
    reader: &'a PoolReader,
    pool: &'a ProcessSubPool,
    id: NodeId,
) -> Option<&'a IRKind> {
    pool.kind(id).or_else(|| {
        if id.0 < reader.shared_count {
            Some(&reader.shared_nodes[id.0 as usize].kind)
        } else {
            None
        }
    })
}

/// Queries data edges: checks ProcessSubPool first, then PoolReader.
#[inline]
pub fn resolve_data_in<'a>(
    reader: &'a PoolReader,
    pool: &'a ProcessSubPool,
    id: NodeId,
) -> Option<&'a [NodeId]> {
    if pool.try_local(id).is_some() {
        Some(pool.data_in(id))
    } else if id.0 < reader.shared_count {
        let r = reader.shared_nodes[id.0 as usize].data_in;
        Some(
            &reader.shared_data
                [r.offset as usize..(r.offset + r.len as u32) as usize],
        )
    } else {
        None
    }
}

/// Queries control edges: checks ProcessSubPool first, then PoolReader.
#[inline]
pub fn resolve_control_in<'a>(
    reader: &'a PoolReader,
    pool: &'a ProcessSubPool,
    id: NodeId,
) -> Option<&'a [NodeId]> {
    if pool.try_local(id).is_some() {
        Some(pool.control_in(id))
    } else if id.0 < reader.shared_count {
        let r = reader.shared_nodes[id.0 as usize].control_in;
        Some(
            &reader.shared_ctrl
                [r.offset as usize..(r.offset + r.len as u32) as usize],
        )
    } else {
        None
    }
}

/// Checks whether a node is dead (checks ProcessSubPool first, then PoolReader)
#[inline]
pub fn resolve_is_dead(
    reader: &PoolReader,
    pool: &ProcessSubPool,
    id: NodeId,
) -> bool {
    pool.is_dead(id) || (id.0 < reader.shared_count && reader.is_dead(id))
}

// ============================================================================
// OptPool — unified interface for optimization passes
// (PoolReader + ProcessSubPool)
// ============================================================================

/// A unified pool-access interface used by optimization passes.
///
/// Wraps `&PoolReader` (shared read-only) and `&mut ProcessSubPool` (this
/// Process's mutable state) and exposes an API nearly identical to the
/// original `HIRPool`, so pass code needs no large-scale rewrite.
pub struct OptPool<'a> {
    pub reader: &'a PoolReader,
    pub proc: &'a mut ProcessSubPool,
}

impl<'a> OptPool<'a> {
    pub fn new(reader: &'a PoolReader, proc: &'a mut ProcessSubPool) -> Self {
        OptPool { reader, proc }
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.reader.len() + self.proc.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.reader.is_empty() && self.proc.is_empty()
    }

    #[inline]
    pub fn num_nodes(&self) -> usize {
        self.reader.num_nodes()
    }

    #[inline]
    pub fn kind(&self, id: NodeId) -> &IRKind {
        self.proc.kind(id).unwrap_or_else(|| self.reader.kind(id))
    }

    #[inline]
    pub fn data_in(&self, id: NodeId) -> &[NodeId] {
        if self.proc.try_local(id).is_some() {
            self.proc.data_in(id)
        } else {
            self.reader.data_in(id)
        }
    }

    #[inline]
    pub fn control_in(&self, id: NodeId) -> &[NodeId] {
        if self.proc.try_local(id).is_some() {
            self.proc.control_in(id)
        } else {
            self.reader.control_in(id)
        }
    }

    #[inline]
    pub fn control_in_len(&self, id: NodeId) -> usize {
        if self.proc.try_local(id).is_some() {
            self.proc.control_in_len(id)
        } else {
            self.reader.control_in_len(id)
        }
    }

    #[inline]
    pub fn data_in_len(&self, id: NodeId) -> usize {
        if self.proc.try_local(id).is_some() {
            self.proc.data_in_len(id)
        } else {
            self.reader.data_in_len(id)
        }
    }

    #[inline]
    pub fn is_dead(&self, id: NodeId) -> bool {
        if self.proc.try_local(id).is_some() {
            self.proc.is_dead(id)
        } else {
            self.reader.is_dead(id)
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (NodeId, &IRNode)> + '_ {
        self.reader.iter()
    }

    pub fn iter_ids(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.reader.iter_ids()
    }

    // ——— Mutation methods ———

    #[inline]
    pub fn alloc_node(
        &mut self,
        kind: IRKind,
        control_in: &[NodeId],
        data_in: &[NodeId],
    ) -> NodeId {
        self.proc.alloc_node(kind, control_in, data_in)
    }

    #[inline]
    pub fn set_data_in_at(&mut self, id: NodeId, idx: usize, target: NodeId) {
        self.proc.set_data_in_at(id, idx, target)
    }

    #[inline]
    pub fn set_control_in_at(
        &mut self,
        id: NodeId,
        idx: usize,
        target: NodeId,
    ) {
        self.proc.set_control_in_at(id, idx, target)
    }

    #[inline]
    pub fn replace_all_data_in(&mut self, id: NodeId, new_targets: &[NodeId]) {
        self.proc.replace_all_data_in(id, new_targets)
    }

    #[inline]
    pub fn replace_all_control_in(
        &mut self,
        id: NodeId,
        new_targets: &[NodeId],
    ) {
        self.proc.replace_all_control_in(id, new_targets)
    }

    #[inline]
    pub fn clone_node_with_data(
        &mut self,
        id: NodeId,
        new_data: &[NodeId],
    ) -> NodeId {
        let ctrl = self.control_in(id).to_vec();
        self.proc.alloc_node(self.kind(id).clone(), &ctrl, new_data)
    }

    #[inline]
    pub fn mark_dead(&mut self, id: NodeId) {
        self.proc.mark_dead(id)
    }

    /// Gets this Process's root node ID (the Process node itself)
    pub fn num_control_edges(&self) -> usize {
        self.reader.shared_ctrl.len()
    }

    pub fn num_data_edges(&self) -> usize {
        self.reader.shared_data.len()
    }
}

// ============================================================================
// merge: merges the split pools back into a single HIRPool
// ============================================================================

impl ProcessSubPool {
    /// Consumes self and returns the raw parts, for merging.
    pub fn into_raw_parts(
        self,
    ) -> (
        u32,
        u32,
        Vec<IRNode>,
        Vec<NodeId>,
        Vec<NodeId>,
        Vec<IRNode>,
        Vec<NodeId>,
        Vec<NodeId>,
    ) {
        (
            self.start_id,
            self.end_id,
            self.nodes,
            self.control_edges,
            self.data_edges,
            self.ext_nodes,
            self.ext_ctrl,
            self.ext_data,
        )
    }
}

impl HIRPool {
    /// Merges the split sub-pools back into a single `HIRPool`.
    ///
    /// Strategy: nodes are sorted by NodeId into a contiguous array, and all
    /// edges are renumbered uniformly. O(N+E) complexity, run only once at
    /// the end of the pipeline.
    #[allow(clippy::type_complexity)]
    pub fn merge(reader: PoolReader, processes: Vec<ProcessSubPool>) -> Self {
        use rustc_hash::FxHashMap;

        // 1. Collect all nodes: (old NodeId, node, control_edges, data_edges)
        let mut all: Vec<(NodeId, IRNode, Vec<NodeId>, Vec<NodeId>)> =
            Vec::new();

        // Live nodes in the shared pool
        for (i, node) in reader.shared_nodes.iter().enumerate() {
            let id = NodeId(i as u32);
            if id.0 < reader.shared_count && !node.is_dead {
                let c = &reader.shared_ctrl[node.control_in.offset as usize..]
                    [..node.control_in.len as usize];
                let d = &reader.shared_data[node.data_in.offset as usize..]
                    [..node.data_in.len as usize];
                all.push((
                    id,
                    IRNode { is_dead: false, ..node.clone() },
                    c.to_vec(),
                    d.to_vec(),
                ));
            }
        }

        // Process original nodes
        for proc in &processes {
            for (li, node) in proc.nodes.iter().enumerate() {
                if node.is_dead {
                    continue;
                }
                // Owned global ids are not necessarily contiguous: use the
                // explicit per-node mapping instead of `start_id + li`.
                let gi = NodeId(
                    *proc
                        .local_ids
                        .get(li)
                        .unwrap_or(&(proc.start_id + li as u32)),
                );
                let c = &proc.control_edges[node.control_in.offset as usize..]
                    [..node.control_in.len as usize];
                let d = &proc.data_edges[node.data_in.offset as usize..]
                    [..node.data_in.len as usize];
                all.push((
                    gi,
                    IRNode { is_dead: false, ..node.clone() },
                    c.to_vec(),
                    d.to_vec(),
                ));
            }
        }

        // Process extension nodes
        for proc in &processes {
            for (ei, node) in proc.ext_nodes.iter().enumerate() {
                if node.is_dead {
                    continue;
                }
                let gi = NodeId(proc.ext_base + ei as u32);
                let c = &proc.ext_ctrl[node.control_in.offset as usize..]
                    [..node.control_in.len as usize];
                let d = &proc.ext_data[node.data_in.offset as usize..]
                    [..node.data_in.len as usize];
                all.push((
                    gi,
                    IRNode { is_dead: false, ..node.clone() },
                    c.to_vec(),
                    d.to_vec(),
                ));
            }
        }

        // 2. Sort by old NodeId (keeps insertion order stable)
        all.sort_by_key(|(id, _, _, _)| id.0);

        // 3. Build the remap table
        let mut remap: FxHashMap<NodeId, NodeId> = FxHashMap::default();
        for (new_idx, (old_id, _, _, _)) in all.iter().enumerate() {
            remap.insert(*old_id, NodeId(new_idx as u32));
        }
        // Nodes absent from `all` (e.g. dead nodes) map to themselves
        // (they should not be referenced; fallback)
        for i in 0..reader.shared_nodes.len() {
            let id = NodeId(i as u32);
            remap.entry(id).or_insert(id);
        }

        // 4. Build the new pool
        let mut nodes = Vec::with_capacity(all.len());
        let mut control_edges = Vec::new();
        let mut data_edges = Vec::new();

        for (_old_id, mut node, ctrl, dat) in all {
            node.control_in = EdgeRange {
                offset: control_edges.len() as u32,
                len: ctrl.len() as u16,
            };
            for &old in &ctrl {
                control_edges.push(remap[&old]);
            }

            node.data_in = EdgeRange {
                offset: data_edges.len() as u32,
                len: dat.len() as u16,
            };
            for &old in &dat {
                data_edges.push(remap[&old]);
            }

            nodes.push(node);
        }

        HIRPool { nodes, control_edges, data_edges }
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::SymbolId;
    use crate::hir::node::LangTag;

    fn dummy_module(name: SymbolId) -> IRKind {
        IRKind::Module {
            name,
            lang: LangTag::SystemVerilog,
            port_cnt: 0,
            signal_cnt: 0,
        }
    }

    #[test]
    fn test_alloc_and_index() {
        let mut pool = HIRPool::new();
        let n0 = pool.alloc_node(dummy_module(SymbolId(0)), &[], &[]);
        let n1 = pool.alloc_node(dummy_module(SymbolId(1)), &[], &[]);

        assert_eq!(n0, NodeId(0));
        assert_eq!(n1, NodeId(1));
        assert_eq!(pool.num_nodes(), 2);
        assert!(matches!(pool.kind(n0), IRKind::Module { .. }));
    }

    #[test]
    fn test_edges() {
        let mut pool = HIRPool::new();
        let a = pool.alloc_node(dummy_module(SymbolId(0)), &[], &[]);
        let b = pool.alloc_node(dummy_module(SymbolId(1)), &[], &[]);
        let c = pool.alloc_node(dummy_module(SymbolId(2)), &[a, b], &[a]);

        assert_eq!(pool.control_in(c), &[a, b]);
        assert_eq!(pool.data_in(c), &[a]);
        assert_eq!(pool.control_in_len(c), 2);
        assert_eq!(pool.data_in_len(c), 1);
    }

    #[test]
    fn test_empty_edges() {
        let mut pool = HIRPool::new();
        let n = pool.alloc_node(dummy_module(SymbolId(0)), &[], &[]);
        assert!(pool.control_in(n).is_empty());
        assert!(pool.data_in(n).is_empty());
    }

    #[test]
    fn test_iter() {
        let mut pool = HIRPool::new();
        pool.alloc_node(dummy_module(SymbolId(0)), &[], &[]);
        pool.alloc_node(dummy_module(SymbolId(1)), &[], &[]);

        let ids: Vec<NodeId> = pool.iter_ids().collect();
        assert_eq!(ids, vec![NodeId(0), NodeId(1)]);
        assert_eq!(pool.iter().count(), 2);
    }

    #[test]
    fn test_split_no_process() {
        let mut pool = HIRPool::new();
        pool.alloc_node(dummy_module(SymbolId(0)), &[], &[]);
        let (reader, subs) = pool.split();
        assert_eq!(reader.len(), 1);
        assert!(subs.is_empty());
    }
}
