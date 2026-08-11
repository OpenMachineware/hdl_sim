//! HIR 内存池（Sea of Nodes 风格）
//!
//! 设计：
//! - 节点存储在 `Vec<IRNode>` 中，NodeId 是其下标（无 unsafe、无 RefCell）。
//! - 所有控制边和数据边存于两个全局 `Vec<NodeId>`（control_edges / data_edges）。
//! - 每个节点持有两个 `EdgeRange`，分别指向 control_edges / data_edges 中的
//!   连续区间 [offset, offset+len)。
//! - 节点一旦分配不可移动语义：NodeId 仅作下标使用。
//!
//! HIR 构造完成后，通过 `split()` 将池按 Process 拆分为：
//! - `PoolReader`：统一只读视图（共享节点 + 所有 Process 节点 + 扩展节点）
//! - `ProcessSubPool`：每个 Process 独享的可变子池（优化 Pass 在此分配/改写）

use crate::hir::node::{EdgeRange, IRKind, IRNode, NodeId};
use rustc_hash::FxHashSet;

// ============================================================================
// HHIRPool — HIR 构造期（顺序构建用）
// ============================================================================

/// HIR 节点池
///
/// 拥有所有 HIR 节点与边。可整体 move（不绑定 Arena 生命周期）。
#[derive(Clone)]
pub struct HIRPool {
    /// 节点表（NodeId = 下标）
    nodes: Vec<IRNode>,
    /// 全局控制边池
    control_edges: Vec<NodeId>,
    /// 全局数据边池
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

    /// 预留容量
    pub fn reserve(&mut self, nodes: usize, edges: usize) {
        self.nodes.reserve(nodes);
        let e = edges.max(nodes);
        self.control_edges.reserve(e);
        self.data_edges.reserve(e);
    }

    /// 分配一个新节点。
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

    /// 创建只读视图（将整个池视为共享节点）。
    /// 用于测试等不需要进程拆分的场景。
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

    /// 测试用：消耗 `HIRPool` 并包装为单进程 `OptPool` 所需的 `(PoolReader, ProcessSubPool)`。
    ///
    /// reader 包含所有节点的拷贝（供扫描），ProcessSubPool 包含所有节点（供优化变异）。
    /// 代价：节点数据额外拷贝一次。仅测试使用。
    pub fn into_test_opt(self) -> (PoolReader, ProcessSubPool) {
        let count = self.nodes.len() as u32;
        let reader = self.view(); // 拷贝一份用于扫描
        (
            reader,
            ProcessSubPool {
                process_node_id: NodeId(0),
                nodes: self.nodes,
                control_edges: self.control_edges,
                data_edges: self.data_edges,
                start_id: 0,
                end_id: count,
                ext_nodes: vec![],
                ext_ctrl: vec![],
                ext_data: vec![],
                ext_base: 5000000,
                dead_set: rustc_hash::FxHashSet::default(),
            },
        )
    }

    /// 测试用：从 `into_test_opt` 的状态还原 `HIRPool`。
    /// 合并原始节点和扩展节点，重新编号。
    pub fn from_test_opt(proc: ProcessSubPool) -> Self {
        use rustc_hash::FxHashMap;

        // 合并节点：原始 + 扩展，重新编号
        let mut remap: FxHashMap<NodeId, NodeId> = FxHashMap::default();

        // 原始节点保持 ID
        for i in 0..proc.nodes.len() {
            remap.insert(NodeId(i as u32), NodeId(i as u32));
        }
        // 扩展节点重编号
        for i in 0..proc.ext_nodes.len() {
            remap.insert(
                NodeId(proc.ext_base + i as u32),
                NodeId((proc.nodes.len() + i) as u32),
            );
        }

        let mut nodes = proc.nodes;
        let mut ctrl = proc.control_edges;
        let mut data = proc.data_edges;

        // 扩展节点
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

        // 重映射所有边
        for e in ctrl.iter_mut().chain(data.iter_mut()) {
            if let Some(&new_id) = remap.get(e) {
                *e = new_id;
            }
        }

        HIRPool { nodes, control_edges: ctrl, data_edges: data }
    }

    // ——— 变异方法（仅 HIR 构造期使用）———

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
    // split: 将 HIRPool 按 Process 拆分为只读 + 可写子池
    // ========================================================================

    /// 消费 HIRPool，按 Process 边界拆分为：
    /// - `PoolReader`：统一只读视图
    /// - `Vec<ProcessSubPool>`：每个 Process 独立可变的子池
    ///
    /// 拆分后，每个 Process 的优化 Pass 可安全地多线程并行。
    pub fn split(self) -> (PoolReader, Vec<ProcessSubPool>) {
        // 1. 扫描所有 Process 节点
        let mut process_nodes: Vec<(NodeId, u32)> = Vec::new();
        for (i, node) in self.nodes.iter().enumerate() {
            if matches!(node.kind, IRKind::Process { .. }) {
                process_nodes.push((NodeId(i as u32), i as u32));
            }
        }

        if process_nodes.is_empty() {
            // 没有 Process：全部作为共享节点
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

        // 2. 对每个 Process 做 BFS 收集其拥有的节点
        let total_nodes = self.nodes.len() as u32;
        let mut owner: Vec<u32> = vec![total_nodes; self.nodes.len()]; // u32 max = 共享
        let mut proc_ranges: Vec<(u32, u32, u32)> = Vec::new(); // (proc_idx, start, end)

        for (pid, &(proc_node, _)) in process_nodes.iter().enumerate() {
            let mut reachable = FxHashSet::default();
            let mut stack = Vec::new();

            // 从 Process 节点的 body（control_in[0]）开始 BFS
            let body_start = self.nodes[proc_node.0 as usize].control_in;
            if body_start.len > 0 {
                let ctrl = self.control_in(proc_node);
                for &child in ctrl {
                    stack.push(child);
                }
            }
            // 也从 data_in 开始（Process 可能通过 data_in 连接子句）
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
                // 不跨越 Process 边界
                if node != proc_node
                    && matches!(
                        self.nodes[node.0 as usize].kind,
                        IRKind::Process { .. }
                    )
                {
                    continue;
                }
                // 不纳入 Module/Port/Signal 等顶层模块节点
                if matches!(
                    self.nodes[node.0 as usize].kind,
                    IRKind::Module { .. }
                        | IRKind::Port { .. }
                        | IRKind::Signal { .. }
                ) {
                    continue;
                }
                // 遍历子节点
                for &child in self.control_in(node) {
                    stack.push(child);
                }
                let di = self.data_in(node).to_vec();
                for &child in &di {
                    stack.push(child);
                }
            }

            // 记录归属
            for &nid in &reachable {
                if nid < owner.len() as u32 {
                    owner[nid as usize] = pid as u32;
                }
            }

            // 找到该 Process 的节点 ID 范围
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

        // 3. 构建子池
        let shared_count = self.nodes.len() as u32; // shared nodes keep original index
        let mut shared_nodes = self.nodes;
        let shared_ctrl = self.control_edges;
        let shared_data = self.data_edges;

        let sub_pools: Vec<ProcessSubPool> = process_nodes
            .iter()
            .map(|&(_pnode, pidx)| {
                let pnode_id = pidx;
                // 找出所有归属该 Process 的节点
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
// PoolReader — 统一只读视图（多线程安全）
// ============================================================================

/// 跨所有子池的统一只读视图。
///
/// 无 `&mut self` 方法，可被多线程共享引用。
pub struct PoolReader {
    /// 共享节点（Module, Port, Signal 等），保持原始索引
    shared_nodes: Vec<IRNode>,
    shared_ctrl: Vec<NodeId>,
    shared_data: Vec<NodeId>,
    /// 共享节点数量（id < shared_count 的为共享节点）
    shared_count: u32,

    /// Process 原始节点范围：[(start, end, proc_idx)]
    proc_ranges: Vec<(u32, u32, usize)>,
    /// Process 扩展节点范围：[(ext_base, ext_max)]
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

    /// 查找 node_id 所属的子池。
    /// 返回 `None` 表示共享池，`Some(proc_idx)` 表示对应的 ProcessSubPool。
    #[inline]
    fn resolve(&self, id: NodeId) -> Option<usize> {
        if id.0 < self.shared_count {
            return None; // 共享池
        }
        // 查找原始范围
        for &(start, end, pi) in &self.proc_ranges {
            if id.0 >= start && id.0 < end {
                return Some(pi);
            }
        }
        // 查找扩展范围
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
            // PoolReader 不持有 ProcessSubPool 引用，
            // 调用者需自行从正确的 ProcessSubPool 获取。
            // 这里仅支持共享节点；Process 节点通过 ProcessSubPool.kind() 获取。
            Some(_) => {
                // fallback: 尝试从共享池读取（节点可能已被标记 dead 但仍可读）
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
// ProcessSubPool — 单个 Process 的可变子池
// ============================================================================

/// 单个 Process 的节点子池。
///
/// 拥有该 Process 的所有节点和边，支持优化 Pass 的变异操作。
/// `&mut ProcessSubPool` 保证独占访问，可安全地多线程并行。
pub struct ProcessSubPool {
    /// 本子池对应的 Process 节点 ID（全局命名空间）
    pub process_node_id: NodeId,
    /// 原始节点（从 HIRPool 拆分得到，本地索引）
    nodes: Vec<IRNode>,
    /// 原始控制边（NodeId 值全局）
    control_edges: Vec<NodeId>,
    /// 原始数据边（NodeId 值全局）
    data_edges: Vec<NodeId>,

    /// 该 Process 在全局命名空间的 NodeId 范围：[start_id, end_id)
    pub start_id: u32,
    pub end_id: u32,

    /// 扩展节点基础 ID（优化 Pass 分配的新节点从此开始）
    ext_base: u32,
    /// 运行时分配的新节点
    ext_nodes: Vec<IRNode>,
    ext_ctrl: Vec<NodeId>,
    ext_data: Vec<NodeId>,

    /// 死节点集合（本地索引 → 是否 dead）
    dead_set: FxHashSet<u32>,
}

impl ProcessSubPool {
    /// 将全局 NodeId 转为本池的本地索引。
    /// 对于扩展节点，返回本地索引（基于 ext_base 偏移）。
    /// 对于不属于本池的节点返回 None。
    #[inline]
    pub fn try_local(&self, id: NodeId) -> Option<u32> {
        if id.0 >= self.start_id && id.0 < self.end_id {
            Some(id.0 - self.start_id)
        } else if id.0 >= self.ext_base
            && id.0 < self.ext_base + self.ext_nodes.len() as u32
        {
            Some((id.0 - self.ext_base) + self.nodes.len() as u32)
        } else {
            None
        }
    }

    /// 检查本地索引是否已死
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
    // 读取方法（本池节点）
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
    // 变异方法
    // ========================================================================

    /// 分配新节点（扩展区）。NodeId 全局唯一（基于 ext_base）。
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

    /// 修改 data 边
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

    /// 修改 control 边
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
// 统一查询辅助：跨 PoolReader + ProcessSubPool 查找
// ============================================================================

/// 查询共享池或某个 Process 子池的节点 kind。
/// 先在 ProcessSubPool 中查找，未找到则回退到 PoolReader（共享池）。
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

/// 查询数据边：先查 ProcessSubPool，再查 PoolReader。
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

/// 查询控制边：先查 ProcessSubPool，再查 PoolReader。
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

/// 检查节点是否 dead（先查 ProcessSubPool，再查 PoolReader）
#[inline]
pub fn resolve_is_dead(
    reader: &PoolReader,
    pool: &ProcessSubPool,
    id: NodeId,
) -> bool {
    pool.is_dead(id) || (id.0 < reader.shared_count && reader.is_dead(id))
}

// ============================================================================
// OptPool — 优化 Pass 统一接口（PoolReader + ProcessSubPool）
// ============================================================================

/// 优化 Pass 使用的统一池访问接口。
///
/// 封装了 `&PoolReader`（共享只读）和 `&mut ProcessSubPool`（本 Process 可变），
/// 提供与原始 `HIRPool` 几乎一致的 API，使 Pass 代码无需大规模重写。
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

    // ——— 变异方法 ———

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

    /// 获取本 Process 的根节点 ID（Process 节点本身）
    pub fn num_control_edges(&self) -> usize {
        self.reader.shared_ctrl.len()
    }

    pub fn num_data_edges(&self) -> usize {
        self.reader.shared_data.len()
    }
}

// ============================================================================
// merge: 将拆分后的池合并回单一 HIRPool
// ============================================================================

impl ProcessSubPool {
    /// 消耗 self 并返回原始部件，用于合并。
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
    /// 将拆分后的子池重新合并为单一 `HIRPool`。
    ///
    /// 合并策略：节点按 NodeId 排序放入连续数组，边统一重新编号。
    /// O(N+E) 复杂度，仅在管线末尾执行一次。
    #[allow(clippy::type_complexity)]
    pub fn merge(reader: PoolReader, processes: Vec<ProcessSubPool>) -> Self {
        use rustc_hash::FxHashMap;

        // 1. 收集所有节点：（旧 NodeId, node, control_edges, data_edges）
        let mut all: Vec<(NodeId, IRNode, Vec<NodeId>, Vec<NodeId>)> =
            Vec::new();

        // 共享池中的活跃节点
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

        // Process 原始节点
        for proc in &processes {
            for (li, node) in proc.nodes.iter().enumerate() {
                if node.is_dead {
                    continue;
                }
                let gi = NodeId(proc.start_id + li as u32);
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

        // Process 扩展节点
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

        // 2. 按旧 NodeId 排序（保持插入顺序稳定）
        all.sort_by_key(|(id, _, _, _)| id.0);

        // 3. 构建重映射表
        let mut remap: FxHashMap<NodeId, NodeId> = FxHashMap::default();
        for (new_idx, (old_id, _, _, _)) in all.iter().enumerate() {
            remap.insert(*old_id, NodeId(new_idx as u32));
        }
        // 未在 all 中的节点（如死节点）映射到自身（不应被引用，兜底）
        for i in 0..reader.shared_nodes.len() {
            let id = NodeId(i as u32);
            remap.entry(id).or_insert(id);
        }

        // 4. 构建新池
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
// 测试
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
