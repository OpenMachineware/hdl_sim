//! VHIR 内存池
//!
//! 独立于 AST 的 DroplessArena，用于分配 VHIR 节点

use crate::base::{DroplessArena, Span};
use crate::vhir::node::{NodeId, VHIRKind, VHIRNode};
use std::cell::RefCell;

/// VHIR 节点池
pub struct VHIRPool {
    /// Arena 分配器（所有 VHIR 节点在此分配）
    arena: DroplessArena,
    /// 节点存储（所有分配后的节点引用）
    nodes: RefCell<Vec<&'static VHIRNode>>,
    /// 下一个节点 ID
    next_id: RefCell<u32>,
}

impl VHIRPool {
    pub fn new() -> Self {
        VHIRPool {
            arena: DroplessArena::new(),
            nodes: RefCell::new(Vec::with_capacity(1024)),
            next_id: RefCell::new(0),
        }
    }

    /// 分配一个新节点
    pub fn alloc_node(
        &self,
        kind: VHIRKind,
        edges: Vec<NodeId>,
        span: Span,
    ) -> NodeId {
        let mut next = self.next_id.borrow_mut(); // RefCell 内部可变性
        let id = NodeId(*next);
        *next += 1;
        // 提前释放 borrow，避免下面 push 时多重 borrow（虽然 RefCell 允许，但好习惯）
        drop(next);
        let node = VHIRNode { id, kind, edges, span, ty: None };
        // 分配在 Arena 中
        let node_ref: &'static VHIRNode =
            unsafe { std::mem::transmute(self.arena.alloc(node)) };
        self.nodes.borrow_mut().push(node_ref);
        id
    }

    /// 分配一个新节点（带边）
    pub fn alloc_node_with_edges(
        &self,
        kind: VHIRKind,
        span: crate::base::Span,
        edges: Vec<NodeId>,
    ) -> NodeId {
        let id = self.alloc_id();
        let node = VHIRNode::new(id, kind, span).with_edges(edges);
        let node_ref: &'static VHIRNode =
            unsafe { std::mem::transmute(self.arena.alloc(node)) };
        self.nodes.borrow_mut().push(node_ref);
        id
    }

    /// 获取节点引用
    pub fn get_node(&self, id: NodeId) -> Option<&'static VHIRNode> {
        if id.0 as usize >= self.nodes.borrow().len() {
            return None;
        }
        Some(self.nodes.borrow()[id.0 as usize])
    }

    /// 获取节点数量
    pub fn num_nodes(&self) -> usize {
        self.nodes.borrow().len()
    }

    /// 分配下一个 ID
    fn alloc_id(&self) -> NodeId {
        let mut next = self.next_id.borrow_mut();
        let id = NodeId(*next);
        *next += 1;
        id
    }

    /// 获取 Arena 引用（用于调试）
    pub fn arena(&self) -> &DroplessArena {
        &self.arena
    }
}

impl Default for VHIRPool {
    fn default() -> Self {
        Self::new()
    }
}
