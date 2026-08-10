//! 常量传播
//!
//! 将已知常量的使用点替换为常量值。

use crate::base::{SymbolId, TypeId};
use crate::hir::opt::{Pass, PassContext, PassResult};
use crate::vhir::{ConstValue, IRKind, NodeId, OptPool};
use rustc_hash::{FxHashMap, FxHashSet};

pub struct ConstProp;

impl<'a> Pass<'a> for ConstProp {
    fn name(&self) -> &str {
        "constant-propagation"
    }

    fn run(
        &mut self,
        pool: &mut OptPool<'a>,
        ctx: &mut PassContext,
    ) -> PassResult {
        let mut result = PassResult::default();

        // 符号 → 常量值 的映射
        let mut sym_const: FxHashMap<SymbolId, ConstValue> =
            FxHashMap::default();

        // 1. 收集：扫描 Assign(lhs=Ref, rhs=Const) 建立符号→常量映射
        //    迭代到不动点以支持链式赋值：a=42; b=a → b=42
        let mut changed = true;
        while changed {
            changed = false;
            for (_bid, nodes) in &ctx.block_nodes {
                for &node in nodes {
                    if pool.is_dead(node) {
                        continue;
                    }
                    if let IRKind::Assign { .. } = pool.kind(node) {
                        let data = pool.data_in(node).to_vec();
                        if data.len() >= 2 {
                            if let IRKind::Ref { symbol: lhs_sym, .. } =
                                pool.kind(data[0])
                            {
                                if let Some(cv) =
                                    resolve_const(pool, data[1], &sym_const)
                                {
                                    if sym_const
                                        .insert(*lhs_sym, cv.clone())
                                        .is_none()
                                    {
                                        changed = true;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        if sym_const.is_empty() {
            return result;
        }

        // 2. 递归扫描 data_in 子树，收集需要替换的 Ref 节点
        let mut replacements: Vec<(NodeId, usize, ConstValue, TypeId)> =
            Vec::new();
        let mut seen = FxHashSet::default();
        for (_bid, nodes) in &ctx.block_nodes {
            for &node in nodes {
                collect_replacements(
                    pool,
                    node,
                    &sym_const,
                    &mut replacements,
                    &mut seen,
                );
            }
        }

        // 3. 应用替换
        for (node, idx, cv, ty) in &replacements {
            let const_node = pool.alloc_node(
                IRKind::Const { value: cv.clone(), ty: *ty },
                &[],
                &[],
            );
            pool.set_data_in_at(*node, *idx, const_node);
        }

        if !replacements.is_empty() {
            result.changed = true;
            result.propagated = replacements.len();
        }

        result
    }
}

/// 试着把 RHS 节点解析为一个常量值
fn resolve_const(
    pool: &OptPool,
    rhs: NodeId,
    sym_const: &FxHashMap<SymbolId, ConstValue>,
) -> Option<ConstValue> {
    if pool.is_dead(rhs) {
        return None;
    }
    match pool.kind(rhs) {
        IRKind::Const { value, .. } => Some(value.clone()),
        IRKind::Ref { symbol, .. } => sym_const.get(symbol).cloned(),
        _ => None,
    }
}

/// 递归扫描 data_in 子树，收集所有可替换的 Ref 节点
fn collect_replacements(
    pool: &OptPool,
    node: NodeId,
    sym_const: &FxHashMap<SymbolId, ConstValue>,
    replacements: &mut Vec<(NodeId, usize, ConstValue, TypeId)>,
    seen: &mut FxHashSet<NodeId>,
) {
    if !seen.insert(node) || pool.is_dead(node) {
        return;
    }
    let is_assign = matches!(pool.kind(node), IRKind::Assign { .. });
    let data = pool.data_in(node).to_vec();
    for (i, &child) in data.iter().enumerate() {
        if let IRKind::Ref { symbol, ty } = pool.kind(child) {
            if let Some(cv) = sym_const.get(symbol) {
                // 不替换 Assign 的 lhs
                if !(i == 0 && is_assign) {
                    replacements.push((node, i, cv.clone(), *ty));
                }
            }
        }
        // 递归进入 data_in 子节点（如 BinaryOp 内部的 Ref）
        collect_replacements(pool, child, sym_const, replacements, seen);
    }
}
