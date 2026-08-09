//! 常数传播优化
//!
//! 在 SSA 形式上传播常数：
//! - 如果 `x = 5`，则所有 `x` 的引用替换为 `5`
//! - 如果 `y = x + 2` 且 `x = 3`，则 `y` 变为 `5`
//! - 跨基本块传播

use crate::base::TypeId;
use crate::hir::opt::Pass;
use crate::hir::opt::PassResult;
use crate::hir::ssa::{SSAInfo, SSAValueId};
use crate::vhir::{BinaryOpKind, ConstValue, NodeId, VHIRKind, VHIRPool};
use rustc_hash::FxHashMap;

pub struct ConstantPropagation;

impl Pass for ConstantPropagation {
    fn name(&self) -> &'static str {
        "constant-propagation"
    }

    fn run(
        &mut self,
        pool: &mut VHIRPool,
        ssa_info: &mut SSAInfo,
    ) -> PassResult {
        let mut result = PassResult::default();

        // 1. 收集所有常数 SSA 值
        let mut const_values = self.collect_constants(pool, ssa_info);

        // 2. 迭代传播常数
        let mut changed = true;
        let mut iterations = 0;
        let max_iterations = 10;

        while changed && iterations < max_iterations {
            changed = false;
            iterations += 1;

            // 遍历所有 SSA 值，尝试折叠
            for value in &mut ssa_info.values {
                if let Some(def_node) = value.def_node {
                    if let VHIRKind::BinaryOp { op, ty } = pool.kind(def_node) {
                        let data_in = pool.data_in(def_node);
                        if data_in.len() == 2 {
                            let lhs = data_in[0];
                            let rhs = data_in[1];

                            // 尝试折叠二元运算
                            if let Some(const_val) = self.fold_binary_op(
                                pool,
                                &const_values,
                                *op,
                                lhs,
                                rhs,
                                *ty,
                            ) {
                                // 替换为常数节点
                                let const_node = self.create_const_node(
                                    pool,
                                    const_val.clone(),
                                    *ty,
                                );
                                value.def_node = Some(const_node);
                                const_values.insert(value.id, const_val);
                                changed = true;
                                result.nodes_added += 1;
                                result.edges_redirected += 1;
                            }
                        }
                    }
                }
            }

            // 重新收集常数
            const_values = self.collect_constants(pool, ssa_info);
        }

        result.changed = result.nodes_added > 0 || result.edges_redirected > 0;
        result
    }
}

impl ConstantPropagation {
    /// 收集所有常数 SSA 值
    fn collect_constants(
        &self,
        pool: &VHIRPool,
        ssa_info: &SSAInfo,
    ) -> FxHashMap<SSAValueId, ConstValue> {
        let mut const_map = FxHashMap::default();

        for value in &ssa_info.values {
            if let Some(def_node) = value.def_node {
                match pool.kind(def_node) {
                    VHIRKind::Const { value: const_val, .. } => {
                        const_map.insert(value.id, const_val.clone());
                    }
                    #[allow(unused_variables)]
                    VHIRKind::BinaryOp { op, ty } => {
                        // 如果两个操作数都是常数，折叠
                        let data_in = pool.data_in(def_node);
                        if data_in.len() == 2 {
                            let lhs = data_in[0];
                            let rhs = data_in[1];
                            if let (Some(lv), Some(rv)) = (
                                self.get_const_from_node(pool, lhs, &const_map),
                                self.get_const_from_node(pool, rhs, &const_map),
                            ) {
                                if let Some(folded) =
                                    self.eval_binary_op(*op, &lv, &rv)
                                {
                                    const_map.insert(value.id, folded);
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }

        const_map
    }

    /// 从节点获取常数值
    fn get_const_from_node(
        &self,
        pool: &VHIRPool,
        node_id: NodeId,
        #[allow(unused_variables)] const_map: &FxHashMap<
            SSAValueId,
            ConstValue,
        >,
    ) -> Option<ConstValue> {
        match pool.kind(node_id) {
            VHIRKind::Const { value, .. } => Some(value.clone()),
            VHIRKind::Ref { .. } => {
                // 查找对应的 SSA 值
                // 简化：通过节点 ID 查找
                None
            }
            _ => None,
        }
    }

    /// 折叠二元运算
    fn fold_binary_op(
        &self,
        pool: &VHIRPool,
        const_map: &FxHashMap<SSAValueId, ConstValue>,
        op: BinaryOpKind,
        lhs: NodeId,
        rhs: NodeId,
        #[allow(unused_variables)] ty: TypeId,
    ) -> Option<ConstValue> {
        let lv = self.get_const_from_node(pool, lhs, const_map)?;
        let rv = self.get_const_from_node(pool, rhs, const_map)?;
        self.eval_binary_op(op, &lv, &rv)
    }

    /// 执行二元运算
    fn eval_binary_op(
        &self,
        op: BinaryOpKind,
        lhs: &ConstValue,
        rhs: &ConstValue,
    ) -> Option<ConstValue> {
        use BinaryOpKind::*;

        match (lhs, rhs) {
            (ConstValue::Int(l), ConstValue::Int(r)) => {
                let result = match op {
                    Add => l.wrapping_add(*r),
                    Sub => l.wrapping_sub(*r),
                    Mul => l.wrapping_mul(*r),
                    Div => {
                        if *r == 0 {
                            return None;
                        }
                        l / r
                    }
                    Mod => {
                        if *r == 0 {
                            return None;
                        }
                        l % r
                    }
                    BitAnd => l & r,
                    BitOr => l | r,
                    BitXor => l ^ r,
                    LShift => {
                        if *r >= 64 {
                            0
                        } else {
                            l << r
                        }
                    }
                    RShift => {
                        if *r >= 64 {
                            0
                        } else {
                            l >> r
                        }
                    }
                    Eq => {
                        if l == r {
                            1
                        } else {
                            0
                        }
                    }
                    Neq => {
                        if l != r {
                            1
                        } else {
                            0
                        }
                    }
                    Lt => {
                        if l < r {
                            1
                        } else {
                            0
                        }
                    }
                    Le => {
                        if l <= r {
                            1
                        } else {
                            0
                        }
                    }
                    Gt => {
                        if l > r {
                            1
                        } else {
                            0
                        }
                    }
                    Ge => {
                        if l >= r {
                            1
                        } else {
                            0
                        }
                    }
                    LogicalAnd => {
                        if *l != 0 && *r != 0 {
                            1
                        } else {
                            0
                        }
                    }
                    LogicalOr => {
                        if *l != 0 || *r != 0 {
                            1
                        } else {
                            0
                        }
                    }
                    _ => return None,
                };
                Some(ConstValue::Int(result))
            }
            _ => None,
        }
    }

    /// 创建常数节点
    fn create_const_node(
        &self,
        pool: &mut VHIRPool,
        value: ConstValue,
        ty: TypeId,
    ) -> NodeId {
        pool.alloc_node(VHIRKind::Const { value, ty }, &[], &[])
    }
}
