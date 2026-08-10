//! 拷贝传播
//!
//! x = y 之后，所有 x 的使用替换为 y

use crate::base::SymbolId;
use crate::hir::opt::{Pass, PassContext, PassResult};
use crate::vhir::{IRKind, NodeId, OptPool};
use rustc_hash::FxHashMap;

pub struct CopyProp;

impl<'a> Pass<'a> for CopyProp {
    fn name(&self) -> &str {
        "copy-propagation"
    }

    fn run(
        &mut self,
        pool: &mut OptPool<'a>,
        ctx: &mut PassContext,
    ) -> PassResult {
        let mut result = PassResult::default();

        // 符号级别的拷贝映射：SymbolId(lhs) → SymbolId(rhs)
        let mut copy_map: FxHashMap<SymbolId, SymbolId> = FxHashMap::default();
        // 每个符号的"规范"Ref 节点（用于替换时找到目标 Ref 节点）
        let mut ref_nodes: FxHashMap<SymbolId, NodeId> = FxHashMap::default();

        // 1. 收集拷贝关系和规范 Ref 节点
        for (_bid, nodes) in &ctx.block_nodes {
            for &node in nodes {
                if pool.is_dead(node) {
                    continue;
                }
                // 收集 block_nodes 本身的 Ref 节点
                if let IRKind::Ref { symbol, .. } = pool.kind(node) {
                    ref_nodes.entry(*symbol).or_insert(node);
                }
                // 收集 data_in 子节点中的 Ref 节点（不同位置的同名变量是不同的 NodeId）
                for &child in pool.data_in(node) {
                    if pool.is_dead(child) {
                        continue;
                    }
                    if let IRKind::Ref { symbol, .. } = pool.kind(child) {
                        ref_nodes.entry(*symbol).or_insert(child);
                    }
                }
                // 收集拷贝关系: x = y → 建立 symbol(x) → symbol(y)
                if let IRKind::Assign { .. } = pool.kind(node) {
                    let data = pool.data_in(node).to_vec();
                    if data.len() >= 2 {
                        if let (
                            IRKind::Ref { symbol: lhs_sym, .. },
                            IRKind::Ref { symbol: rhs_sym, .. },
                        ) = (pool.kind(data[0]), pool.kind(data[1]))
                        {
                            if lhs_sym != rhs_sym {
                                copy_map.insert(*lhs_sym, *rhs_sym);
                            }
                        }
                    }
                }
            }
        }

        if copy_map.is_empty() {
            return result;
        }

        // 2. 计算传递闭包: a→b, b→c ⇒ a→c
        loop {
            let mut changed = false;
            let keys: Vec<SymbolId> = copy_map.keys().copied().collect();
            for k in keys {
                if let Some(&v) = copy_map.get(&k) {
                    if let Some(&w) = copy_map.get(&v) {
                        if copy_map.get(&k) != Some(&w) {
                            copy_map.insert(k, w);
                            changed = true;
                        }
                    }
                }
            }
            if !changed {
                break;
            }
        }

        // 3. 应用拷贝传播：所有 Ref(sym) 的使用替换为 Ref(target_sym)
        let mut count = 0;
        for (_bid, nodes) in &ctx.block_nodes {
            for &node in nodes {
                if pool.is_dead(node) {
                    continue;
                }
                let data = pool.data_in(node).to_vec();
                for (i, &child) in data.iter().enumerate() {
                    if let IRKind::Ref { symbol, .. } = pool.kind(child) {
                        if let Some(&target_sym) = copy_map.get(&symbol) {
                            // 不替换 assign 的 lhs
                            if i == 0
                                && matches!(
                                    pool.kind(node),
                                    IRKind::Assign { .. }
                                )
                            {
                                continue;
                            }
                            if let Some(&canonical) = ref_nodes.get(&target_sym)
                            {
                                pool.set_data_in_at(node, i, canonical);
                                count += 1;
                            }
                        }
                    }
                }
            }
        }

        if count > 0 {
            result.changed = true;
            result.propagated = count;
        }

        result
    }
}
