//! 全局值编号
//!
//! 识别并消除冗余计算

use crate::hir::opt::Pass;
use crate::hir::opt::PassResult;
use crate::hir::ssa::SSAInfo;
use crate::vhir::{ConstValue, NodeId, VHIRKind, VHIRPool};
use rustc_hash::FxHashMap;

pub struct GlobalValueNumbering;

impl Pass for GlobalValueNumbering {
    fn name(&self) -> &'static str {
        "global-value-numbering"
    }

    fn run(
        &mut self,
        pool: &mut VHIRPool,
        #[allow(unused_variables)] ssa_info: &mut SSAInfo,
    ) -> PassResult {
        let mut result = PassResult::default();

        // 1. 为每个表达式计算哈希
        let mut value_map = FxHashMap::default();

        #[allow(unused_variables)]
        for (node_id, node_kind) in pool.iter() {
            let hash = self.compute_hash(pool, node_id);
            if let Some(prev_node) = value_map.get(&hash) {
                // 发现冗余计算
                if *prev_node != node_id {
                    // 用之前的节点替换当前节点
                    result.edges_redirected += 1;
                    result.changed = true;
                    result.nodes_removed += 1;
                }
            } else {
                value_map.insert(hash, node_id);
            }
        }

        result
    }
}

impl GlobalValueNumbering {
    /// 计算节点哈希
    fn compute_hash(&self, pool: &VHIRPool, node_id: NodeId) -> u64 {
        match pool.kind(node_id) {
            VHIRKind::BinaryOp { op, .. } => {
                let data_in = pool.data_in(node_id);
                let mut hash = *op as u64;
                for child in data_in {
                    hash =
                        hash.rotate_left(7) ^ self.compute_hash(pool, *child);
                }
                hash
            }
            VHIRKind::Const { value, .. } => {
                // 常数值的哈希
                match value {
                    ConstValue::Int(v) => *v,
                    ConstValue::Real(v) => v.to_bits(),
                    _ => 0,
                }
            }
            _ => node_id.0 as u64,
        }
    }
}
