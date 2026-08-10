//! SSA 销毁（Out-of-SSA）
//!
//! 将 MIR 中的 Phi 指令替换为基本块边上的 Copy 指令。
//! 用于 C++ 代码生成的前置步骤——C++ 中无法直接表达 Phi 节点。
//!
//! 算法：标准 SSA destruction（Briggs 1998 简化版）
//! 1. 收集所有 Phi 节点
//! 2. 对每个 Phi 的每条入边，在 predecessor 中插入 Copy
//! 3. 解析并行 copy 为顺序 copy（处理循环依赖时引入临时变量）
//! 4. 删除所有 Phi 指令

use crate::base::TypeId;
use crate::mir::inst::*;
use rustc_hash::FxHashMap;

/// 对 MIR 函数执行 SSA 销毁。
///
/// 所有 Phi 指令被替换为 predecessor 块中的 Copy 指令。
/// `value_count` 可能增加（引入临时变量时）。
pub fn destroy_ssa(func: &mut MIRFunction) {
    // 收集所有 Phi 信息
    let mut block_phis: FxHashMap<
        BlockId,
        Vec<(ValueId, Vec<(BlockId, ValueId)>, TypeId)>,
    > = FxHashMap::default();

    for block in &func.blocks {
        let phis: Vec<_> = block
            .insts
            .iter()
            .filter_map(|inst| {
                if let MIRInst::Phi { dest, sources, ty } = inst {
                    Some((*dest, sources.clone(), *ty))
                } else {
                    None
                }
            })
            .collect();
        if !phis.is_empty() {
            block_phis.insert(block.id, phis);
        }
    }

    if block_phis.is_empty() {
        return;
    }

    // 对每个有 Phi 的 block，在 predecessor 中插入 copy
    for (_, phis) in &block_phis {
        // 按 predecessor 组织
        let mut pred_copies: FxHashMap<BlockId, Vec<(ValueId, ValueId)>> =
            FxHashMap::default();

        for (dest, sources, _ty) in phis {
            for (pred_block, src_val) in sources {
                pred_copies
                    .entry(*pred_block)
                    .or_default()
                    .push((*dest, *src_val));
            }
        }

        // 在每个 predecessor 中插入 copy
        for (pred_id, copies) in &pred_copies {
            let ordered = resolve_parallel_copy(copies, func);

            // 找到插入位置：terminator 之前
            let pred_block = func.get_block_mut(*pred_id);
            let insert_pos = if pred_block.insts.is_empty() {
                0
            } else {
                let last = pred_block.insts.len() - 1;
                if pred_block.insts[last].is_control() {
                    last
                } else {
                    pred_block.insts.len()
                }
            };

            for &(dest, src) in &ordered {
                pred_block
                    .insts
                    .insert(insert_pos, MIRInst::Copy { dest, src });
            }
        }
    }

    // 删除所有 Phi 并移除空块后无意义块
    for block in &mut func.blocks {
        block.insts.retain(|inst| !matches!(inst, MIRInst::Phi { .. }));
    }
}

/// 解析并行 copy 为顺序 copy 列表，必要时引入临时变量。
///
/// 使用简化版 Briggs 算法：
/// - 找出不参与循环的 copy（dest 不被其他 copy 用作 src），直接发出
/// - 对循环，用临时变量打破
fn resolve_parallel_copy(
    copies: &[(ValueId, ValueId)],
    func: &mut MIRFunction,
) -> Vec<(ValueId, ValueId)> {
    // 去掉 dest == src 的无操作 copy
    let mut work: Vec<(ValueId, ValueId)> =
        copies.iter().filter(|(d, s)| d != s).copied().collect();

    let mut result = Vec::new();

    while !work.is_empty() {
        // 找"就绪"的 copy：dest 不被任何剩余 copy 用作 src
        let ready_idx = work
            .iter()
            .position(|&(dest, _)| !work.iter().any(|&(_, src)| src == dest));

        if let Some(idx) = ready_idx {
            let (dest, src) = work.swap_remove(idx);
            result.push((dest, src));
        } else {
            // 存在循环依赖，引入临时变量打破
            // 取第一个 copy: temp = src
            let (dest, src) = work[0];
            let temp = func.alloc_value();
            func.value_count = func.value_count.max(temp.0 + 1);

            // 用临时变量替代：temp ← src, dest ← temp
            result.push((temp, src));
            result.push((dest, temp));
            work.remove(0);
        }
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::{FourStateValue, SymbolId, TypeId};

    fn make_func() -> MIRFunction {
        MIRFunction::new(SymbolId(0))
    }

    #[test]
    fn test_destroy_ssa_simple() {
        let mut func = make_func();

        // B0: entry
        let b0 = func.alloc_block();
        // B1: block with Phi
        let b1 = func.alloc_block();

        let v0 = func.alloc_value();
        let v1 = func.alloc_value();
        let v2 = func.alloc_value();

        // B0: v0 = const 1; jump B1
        let inst = MIRInst::Const {
            dest: v0,
            value: FourStateValue::from_u64(1),
            ty: TypeId(0),
        };
        func.get_block_mut(b0).insts.push(inst);
        func.get_block_mut(b0).insts.push(MIRInst::Jump { target: b1 });

        // B1: v2 = phi(v0:B0, v1:B1); ... v1 = add v2, v2; jump B1
        func.get_block_mut(b1).insts.push(MIRInst::Phi {
            dest: v2,
            sources: vec![(b0, v0), (b1, v1)],
            ty: TypeId(0),
        });
        func.get_block_mut(b1).insts.push(MIRInst::BinaryOp {
            dest: v1,
            op: MIRBinaryOp::Add,
            lhs: v2,
            rhs: v2,
            ty: TypeId(0),
        });
        func.get_block_mut(b1).insts.push(MIRInst::Jump { target: b1 });

        destroy_ssa(&mut func);

        // B0 现在应该在 jump 前有 copy: v2 = v0
        let b0_block = func.get_block(b0);
        let mut found_copy = false;
        for inst in &b0_block.insts {
            if let MIRInst::Copy { dest, src } = inst {
                if *dest == v2 && *src == v0 {
                    found_copy = true;
                }
            }
        }
        assert!(found_copy, "B0 should have v2 = v0 copy");

        // B1 不应该还有 Phi
        let b1_block = func.get_block(b1);
        let has_phi =
            b1_block.insts.iter().any(|i| matches!(i, MIRInst::Phi { .. }));
        assert!(!has_phi, "B1 should have no Phi after destruction");
    }
}
