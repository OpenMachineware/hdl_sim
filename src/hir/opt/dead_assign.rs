//! 死赋值消除
//!
//! 如果一个信号在赋值后、下次赋值前从未被读，
//! 则前面的赋值是死赋值，可以删除。

use crate::base::SymbolId;
use crate::hir::opt::{Pass, PassContext, PassResult};
use crate::vhir::{IRKind, NodeId, OptPool};
use rustc_hash::FxHashMap;

pub struct DeadAssignElim;

impl<'a> Pass<'a> for DeadAssignElim {
    fn name(&self) -> &str {
        "dead-assign-elim"
    }

    fn run(
        &mut self,
        pool: &mut OptPool<'a>,
        ctx: &mut PassContext,
    ) -> PassResult {
        let mut result = PassResult::default();

        // 1. 收集每个符号被哪些节点读取（除 Assign lhs 外）
        let mut read_symbols: FxHashMap<SymbolId, usize> = FxHashMap::default();

        for (_bid, nodes) in &ctx.block_nodes {
            for &node in nodes {
                if pool.is_dead(node) {
                    continue;
                }
                let data = pool.data_in(node).to_vec();
                for (i, &child) in data.iter().enumerate() {
                    if i == 0
                        && matches!(pool.kind(node), IRKind::Assign { .. })
                    {
                        continue; // 跳过 Assign 的 lhs
                    }
                    if let IRKind::Ref { symbol, .. } = pool.kind(child) {
                        *read_symbols.entry(*symbol).or_insert(0) += 1;
                    }
                }
            }
        }

        // 2. 连续赋值检测：如果同符号连续赋值且中间无读，则前一赋值为死
        for (_bid, nodes) in &ctx.block_nodes {
            let mut last_assign: FxHashMap<SymbolId, NodeId> =
                FxHashMap::default();

            for &node in nodes {
                if pool.is_dead(node) {
                    continue;
                }
                if !matches!(pool.kind(node), IRKind::Assign { .. }) {
                    continue;
                }
                let data = pool.data_in(node).to_vec();
                if data.len() < 2 {
                    continue;
                }
                let lhs_sym = match pool.kind(data[0]) {
                    IRKind::Ref { symbol, .. } => *symbol,
                    _ => continue,
                };
                if let Some(&prev_assign) = last_assign.get(&lhs_sym) {
                    // 总读取数 = 0 则前一赋值肯定无读
                    let reads =
                        read_symbols.get(&lhs_sym).copied().unwrap_or(0);
                    if reads == 0 {
                        pool.mark_dead(prev_assign);
                        result.dead_nodes += 1;
                        result.changed = true;
                    }
                }
                last_assign.insert(lhs_sym, node);
            }
        }

        result
    }
}
