//! VHIR 内存池（Sea of Nodes 风格）
//!
//! 设计：
//! - 节点存储在 `Vec<IRNode>` 中，NodeId 是其下标（无 unsafe、无 RefCell）。
//! - 所有控制边和数据边存于两个全局 `Vec<NodeId>`（control_edges / data_edges）。
//! - 每个节点持有两个 `EdgeRange`，分别指向 control_edges / data_edges 中的
//!   连续区间 [offset, offset+len)。
//! - 节点一旦分配不可移动语义：NodeId 仅作下标使用，从不取 `&mut IRNode`
//!   之外的长生命周期引用；变换通过新增节点 + 重定向边实现。
//!
//! 性能：查询 O(1)（Vec 下标），分配 O(1) 摊销，遍历边是连续内存 slice。

use crate::vhir::node::{EdgeRange, IRKind, IRNode, NodeId};

/// VHIR 节点池
///
/// 拥有所有 VHIR 节点与边。可整体 move（不绑定 Arena 生命周期）。
#[derive(Clone)]
pub struct IRPool {
    /// 节点表（NodeId = 下标）
    nodes: Vec<IRNode>,
    /// 全局控制边池
    control_edges: Vec<NodeId>,
    /// 全局数据边池
    data_edges: Vec<NodeId>,
}

impl IRPool {
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn new() -> Self {
        IRPool {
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

    // ========================================================================
    // 节点分配
    // ========================================================================

    /// 分配一个新节点。
    ///
    /// - `control_in`：控制流前驱（如过程体、Block 子语句、Fork 各分支）
    /// - `data_in`：数据流前驱（操作数、结构子节点）
    ///
    /// 返回新节点 NodeId（= 当前 nodes.len() 之前）。
    pub fn alloc_node(
        &mut self,
        kind: IRKind,
        control_in: &[NodeId],
        data_in: &[NodeId],
    ) -> NodeId {
        // 写入全局控制边池
        let ctrl_range = EdgeRange {
            offset: self.control_edges.len() as u32,
            len: control_in.len() as u16,
        };
        self.control_edges.extend_from_slice(control_in);

        // 写入全局数据边池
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

    // ========================================================================
    // 节点查询
    // ========================================================================

    /// 获取节点引用
    #[inline]
    pub fn node(&self, id: NodeId) -> &IRNode {
        &self.nodes[id.0 as usize]
    }

    /// 获取节点 kind 引用
    #[inline]
    pub fn kind(&self, id: NodeId) -> &IRKind {
        &self.nodes[id.0 as usize].kind
    }

    /// 节点总数
    #[inline]
    pub fn num_nodes(&self) -> usize {
        self.nodes.len()
    }

    /// 控制边数
    #[inline]
    pub fn num_control_edges(&self) -> usize {
        self.control_edges.len()
    }

    /// 数据边数
    #[inline]
    pub fn num_data_edges(&self) -> usize {
        self.data_edges.len()
    }

    // ========================================================================
    // 边查询
    // ========================================================================

    /// 节点的控制边切片
    #[inline]
    pub fn control_in(&self, id: NodeId) -> &[NodeId] {
        let r = self.nodes[id.0 as usize].control_in;
        &self.control_edges
            [r.offset as usize..(r.offset + r.len as u32) as usize]
    }

    /// 节点的数据边切片
    #[inline]
    pub fn data_in(&self, id: NodeId) -> &[NodeId] {
        let r = self.nodes[id.0 as usize].data_in;
        &self.data_edges[r.offset as usize..(r.offset + r.len as u32) as usize]
    }

    /// 节点的控制边数量
    #[inline]
    pub fn control_in_len(&self, id: NodeId) -> usize {
        self.nodes[id.0 as usize].control_in.len as usize
    }

    /// 节点的数据边数量
    #[inline]
    pub fn data_in_len(&self, id: NodeId) -> usize {
        self.nodes[id.0 as usize].data_in.len as usize
    }

    // ========================================================================
    // 遍历
    // ========================================================================

    /// 遍历所有 (NodeId, &IRNode)
    pub fn iter(&self) -> impl Iterator<Item = (NodeId, &IRNode)> + '_ {
        self.nodes.iter().enumerate().map(|(i, n)| (NodeId(i as u32), n))
    }

    /// 遍历所有节点 kind
    pub fn iter_kinds(&self) -> impl Iterator<Item = &IRKind> + '_ {
        self.nodes.iter().map(|n| &n.kind)
    }

    /// 遍历所有节点 ID
    pub fn iter_ids(&self) -> impl Iterator<Item = NodeId> + '_ {
        (0..self.nodes.len() as u32).map(NodeId)
    }
}

// ============================================================================
// 变异方法（优化 pass 使用，破坏不可变语义但便于逐步重写）
// ============================================================================

impl IRPool {
    /// 修改单个 data 边的目标
    pub fn set_data_in_at(&mut self, id: NodeId, idx: usize, target: NodeId) {
        let r = self.nodes[id.0 as usize].data_in;
        self.data_edges[(r.offset as usize) + idx] = target;
    }

    /// 修改单个 control 边的目标
    pub fn set_control_in_at(
        &mut self,
        id: NodeId,
        idx: usize,
        target: NodeId,
    ) {
        let r = self.nodes[id.0 as usize].control_in;
        self.control_edges[(r.offset as usize) + idx] = target;
    }

    /// 修改节点的 data 边数组（长度不变，仅改指向）
    pub fn replace_all_data_in(&mut self, id: NodeId, new_targets: &[NodeId]) {
        let r = self.nodes[id.0 as usize].data_in;
        let start = r.offset as usize;
        let end = start + r.len as usize;
        assert_eq!(
            end - start,
            new_targets.len(),
            "replace_all_data_in: length mismatch"
        );
        self.data_edges[start..end].copy_from_slice(new_targets);
    }

    /// 修改节点的 control 边数组（长度不变，仅改指向）
    pub fn replace_all_control_in(
        &mut self,
        id: NodeId,
        new_targets: &[NodeId],
    ) {
        let r = self.nodes[id.0 as usize].control_in;
        let start = r.offset as usize;
        let end = start + r.len as usize;
        assert_eq!(
            end - start,
            new_targets.len(),
            "replace_all_control_in: length mismatch"
        );
        self.control_edges[start..end].copy_from_slice(new_targets);
    }

    /// 用全新的边创建新节点，返回新 NodeId。
    /// 数据边原本指向 old 的都用 new 替换
    pub fn clone_node_with_data(
        &mut self,
        id: NodeId,
        new_data: &[NodeId],
    ) -> NodeId {
        let ctrl = self.control_in(id).to_vec();
        self.alloc_node(self.kind(id).clone(), &ctrl, new_data)
    }

    /// 标记节点为 dead
    pub fn mark_dead(&mut self, id: NodeId) {
        self.nodes[id.0 as usize].is_dead = true;
    }

    /// 检查节点是否 dead
    pub fn is_dead(&self, id: NodeId) -> bool {
        self.nodes[id.0 as usize].is_dead
    }
}

impl Default for IRPool {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::SymbolId;
    use crate::vhir::node::LangTag;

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
        let mut pool = IRPool::new();
        let n0 = pool.alloc_node(dummy_module(SymbolId(0)), &[], &[]);
        let n1 = pool.alloc_node(dummy_module(SymbolId(1)), &[], &[]);

        assert_eq!(n0, NodeId(0));
        assert_eq!(n1, NodeId(1));
        assert_eq!(pool.num_nodes(), 2);
        assert!(matches!(pool.kind(n0), IRKind::Module { .. }));
    }

    #[test]
    fn test_edges() {
        let mut pool = IRPool::new();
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
        let mut pool = IRPool::new();
        let n = pool.alloc_node(dummy_module(SymbolId(0)), &[], &[]);
        assert!(pool.control_in(n).is_empty());
        assert!(pool.data_in(n).is_empty());
    }

    #[test]
    fn test_iter() {
        let mut pool = IRPool::new();
        pool.alloc_node(dummy_module(SymbolId(0)), &[], &[]);
        pool.alloc_node(dummy_module(SymbolId(1)), &[], &[]);

        let ids: Vec<NodeId> = pool.iter_ids().collect();
        assert_eq!(ids, vec![NodeId(0), NodeId(1)]);
        assert_eq!(pool.iter().count(), 2);
    }
}
