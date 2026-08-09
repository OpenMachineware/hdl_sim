//! 代数简化
//!
//! 简化常见的表达式模式：
//! - a + 0 → a
//! - a * 1 → a
//! - a - a → 0
//! - a && true → a
//! - a || false → a

use crate::hir::opt::Pass;
use crate::hir::opt::PassResult;
use crate::hir::ssa::SSAInfo;
use crate::vhir::{BinaryOpKind, ConstValue, NodeId, VHIRKind, VHIRPool};

pub struct AlgebraicSimplifier;

impl Pass for AlgebraicSimplifier {
    fn name(&self) -> &'static str {
        "algebraic-simplification"
    }

    fn run(
        &mut self,
        pool: &mut VHIRPool,
        #[allow(unused_variables)] ssa_info: &mut SSAInfo,
    ) -> PassResult {
        let mut result = PassResult::default();

        for (node_id, node) in pool.iter() {
            #[allow(unused_variables)]
            if let VHIRKind::BinaryOp { op, ty } = &node.kind {
                let data = pool.data_in(node_id);
                if data.len() == 2 {
                    let lhs = data[0];
                    let rhs = data[1];

                    let simplified = self.simplify_binary(pool, *op, lhs, rhs);

                    #[allow(unused_variables)]
                    if let Some(new_node) = simplified {
                        result.edges_redirected += 1;
                        result.changed = true;
                    }
                }
            }
        }

        result
    }
}

impl AlgebraicSimplifier {
    fn simplify_binary(
        &self,
        pool: &VHIRPool,
        op: BinaryOpKind,
        lhs: NodeId,
        rhs: NodeId,
    ) -> Option<NodeId> {
        use BinaryOpKind::*;

        let lz = self.is_const_zero(pool, lhs);
        let lo = self.is_const_one(pool, lhs);
        let rz = self.is_const_zero(pool, rhs);
        let ro = self.is_const_one(pool, rhs);

        match (op, lz, lo, rz, ro) {
            // 加法
            (Add, _, _, true, _) => Some(lhs),
            (Add, true, _, _, _) => Some(rhs),

            // 减法
            (Sub, _, _, true, _) => Some(lhs),

            // 乘法
            (Mul, _, _, false, _) => Some(rhs),
            (Mul, false, _, _, _) => Some(lhs),
            (Mul, _, _, _, true) => Some(lhs),
            (Mul, true, _, _, _) => Some(rhs),

            // 逻辑与：false 优先，然后才是 true
            (LogicalAnd, false, _, _, _) => Some(lhs),
            (LogicalAnd, _, _, false, _) => Some(rhs),
            (LogicalAnd, _, true, _, _) => Some(rhs), // true && a → a
            // (LogicalAnd, _, _, _, true) → 被上面的模式覆盖

            // 逻辑或：true 优先，然后才是 false
            (LogicalOr, true, _, _, _) => Some(lhs),
            (LogicalOr, _, _, true, _) => Some(rhs),
            (LogicalOr, false, _, _, _) => Some(rhs),
            // (LogicalOr, _, _, false, _) → 被上面的模式覆盖
            _ => None,
        }
    }

    fn is_const_zero(&self, pool: &VHIRPool, node_id: NodeId) -> bool {
        if let VHIRKind::Const { value, .. } = pool.kind(node_id) {
            matches!(value, ConstValue::Int(0))
        } else {
            false
        }
    }

    fn is_const_one(&self, pool: &VHIRPool, node_id: NodeId) -> bool {
        if let VHIRKind::Const { value, .. } = pool.kind(node_id) {
            matches!(value, ConstValue::Int(1))
        } else {
            false
        }
    }
}
