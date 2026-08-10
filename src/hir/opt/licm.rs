//! 循环不变代码外提 (Loop-Invariant Code Motion)
//!
//! 在 sea-of-nodes IR 中，通过 Loop 节点定位循环体，
//! 遍历体中的计算节点，把操作数全部来自循环外的纯计算
//! 复制到循环前并替换循环内的引用。

use crate::hir::opt::{Pass, PassContext, PassResult};
use crate::vhir::{IRKind, LoopKind, NodeId, OptPool};
use rustc_hash::FxHashSet;

pub struct LicsPass;

// ============================================================
// 找到所有 Loop 节点
// ============================================================

fn collect_loop_nodes(pool: &OptPool) -> Vec<(NodeId, LoopKind)> {
    let mut loops = Vec::new();
    for n in pool.iter_ids() {
        if let IRKind::Loop { kind, .. } = pool.kind(n) {
            loops.push((n, *kind));
        }
    }
    loops
}

// ============================================================
// 收集循环体内的节点
// ============================================================

/// 收集循环体中所有节点（通过 data_in/control_in 递归）
fn collect_loop_body_nodes(
    pool: &OptPool,
    loop_nodes: &[(NodeId, LoopKind)],
) -> FxHashSet<NodeId> {
    let mut body = FxHashSet::default();
    for &(loop_node, _kind) in loop_nodes {
        body.insert(loop_node);
        let data = pool.data_in(loop_node).to_vec();
        for &d in &data {
            collect_reachable(pool, d, &mut body);
        }
    }
    body
}

fn collect_reachable(
    pool: &OptPool,
    root: NodeId,
    visited: &mut FxHashSet<NodeId>,
) {
    if !visited.insert(root) {
        return;
    }
    for &d in pool.data_in(root) {
        collect_reachable(pool, d, visited);
    }
    for &c in pool.control_in(root) {
        collect_reachable(pool, c, visited);
    }
}

// ============================================================
// 循环不变量判断
// ============================================================

/// 可外提的纯计算节点
fn is_hoistable_kind(kind: &IRKind) -> bool {
    matches!(
        kind,
        IRKind::BinaryOp { .. }
            | IRKind::UnaryOp { .. }
            | IRKind::Conditional { .. }
            | IRKind::Concatenate { .. }
            | IRKind::Replicate { .. }
            | IRKind::Slice { .. }
            | IRKind::Cast { .. }
    )
}

/// 收集循环体内被赋值的变量（SymbolId 集合）
fn collect_modified_vars(
    pool: &OptPool,
    loop_body: &FxHashSet<NodeId>,
) -> FxHashSet<u32> {
    let mut modified = FxHashSet::default();
    for &n in loop_body {
        if matches!(pool.kind(n), IRKind::Assign { .. }) {
            // Assign 的 data_in[0] 是目标 Ref 节点
            let data = pool.data_in(n);
            if !data.is_empty() {
                let target_node = data[0];
                if let IRKind::Ref { symbol, .. } = pool.kind(target_node) {
                    modified.insert(symbol.0);
                }
            }
        }
    }
    modified
}

/// 如果节点的所有 data_in 操作数不来自循环体内，则为不变量。
fn is_invariant(
    node: NodeId,
    pool: &OptPool,
    loop_body: &FxHashSet<NodeId>,
    modified_vars: &FxHashSet<u32>,
) -> bool {
    if !is_hoistable_kind(pool.kind(node)) {
        return false;
    }

    for &data in pool.data_in(node) {
        let dk = pool.kind(data);

        // Const 始终视为外部
        if matches!(dk, IRKind::Const { .. }) {
            continue;
        }

        // Ref: 如果引用的变量在循环内被修改，则不是不变量
        if let IRKind::Ref { symbol, .. } = pool.kind(data) {
            if modified_vars.contains(&symbol.0) {
                return false;
            }
            continue;
        }

        // 跳过控制流标记节点
        if matches!(
            dk,
            IRKind::Assign { .. }
                | IRKind::If { .. }
                | IRKind::Block
                | IRKind::Loop { .. }
        ) {
            continue;
        }

        if loop_body.contains(&data) {
            return false;
        }
    }

    true
}

// ============================================================
// LICM Pass
// ============================================================

impl<'a> Pass<'a> for LicsPass {
    fn name(&self) -> &str {
        "licm"
    }

    fn run(
        &mut self,
        pool: &mut OptPool<'a>,
        _ctx: &mut PassContext,
    ) -> PassResult {
        let mut result = PassResult::default();

        let loops = collect_loop_nodes(pool);
        if loops.is_empty() {
            return result;
        }

        let loop_body = collect_loop_body_nodes(pool, &loops);

        // 收集循环内被赋值的变量
        let modified_vars = collect_modified_vars(pool, &loop_body);

        // 找出循环内的不变量
        let invariants: Vec<NodeId> = pool
            .iter_ids()
            .filter(|&n| {
                loop_body.contains(&n)
                    && is_invariant(n, pool, &loop_body, &modified_vars)
            })
            .collect();

        if invariants.is_empty() {
            return result;
        }

        // 外提：为每个不变量创建循环外的副本，并替换循环内引用
        for &n in &invariants {
            let kind = pool.kind(n).clone();
            let data_ops = pool.data_in(n).to_vec();
            let ctrl_ops: Vec<NodeId> = pool
                .control_in(n)
                .to_vec()
                .into_iter()
                .filter(|&c| !loop_body.contains(&c))
                .collect();

            let new_n = pool.alloc_node(kind, &ctrl_ops, &data_ops);

            // 扫描所有节点，把循环体内对 n 的引用替换为 new_n
            replace_all_uses(pool, n, new_n, &loop_body);

            pool.mark_dead(n);
            result.moved += 1;
        }

        if result.moved > 0 {
            result.changed = true;
        }

        result
    }
}

// ============================================================
// 边替换辅助函数
// ============================================================

fn replace_all_uses(
    pool: &mut OptPool,
    old: NodeId,
    new: NodeId,
    _loop_body: &FxHashSet<NodeId>,
) {
    // 收集所有需要修改的节点 ID（避免借用冲突）
    let all_ids: Vec<NodeId> = pool.iter_ids().collect();

    for m in all_ids {
        if m == old || m == new {
            continue;
        }

        // data_in 替换
        {
            let edges = pool.data_in(m).to_vec();
            for (i, &e) in edges.iter().enumerate() {
                if e == old {
                    pool.set_data_in_at(m, i, new);
                }
            }
        }

        // control_in 替换
        {
            let edges = pool.control_in(m).to_vec();
            for (i, &e) in edges.iter().enumerate() {
                if e == old {
                    pool.set_control_in_at(m, i, new);
                }
            }
        }
    }
}
