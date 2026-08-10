//! 线性指令列表层级优化 Pass
//!
//! 当前 MIR 全程保持 SSA 形式（含 Phi 指令）。
//!
//! TODO: 当 MIR 接入实际代码生成（C++/Verilog）时，需要在优化之后、
//! 代码生成之前插入 Out-of-SSA pass（标准算法：SSA destruction / Briggs 算法），
//! 将 Phi 指令替换为基本块边上的 copy 指令。

pub mod constant_folding;
pub mod copy_propagation;
pub mod dead_phi_elimination;
pub mod dead_value_elimination;
pub mod instruction_merging;
pub mod simplify_branches;

use crate::mir::MIRModule;

/// 线性 Pass 统计
#[derive(Debug, Default, Clone)]
pub struct LinearPassStats {
    pub folded: usize,
    pub propagated: usize,
    pub simplified: usize,
    pub removed: usize,
    pub merged: usize,
    pub dead_values: usize,
    pub changed: bool,
}

impl LinearPassStats {
    pub fn has_any(&self) -> bool {
        self.folded > 0
            || self.propagated > 0
            || self.simplified > 0
            || self.removed > 0
            || self.merged > 0
            || self.dead_values > 0
    }
}

/// 运行所有线性指令列表层级优化（迭代直至收敛）
pub fn run_all(module: &mut MIRModule) -> LinearPassStats {
    let mut result = LinearPassStats::default();
    let max_iterations = 3;

    for _ in 0..max_iterations {
        let mut changed = false;

        let r = constant_folding::run(module);
        if r.folded > 0 {
            changed = true;
        }
        result.folded += r.folded;

        let r = copy_propagation::run(module);
        if r.propagated > 0 {
            changed = true;
        }
        result.propagated += r.propagated;

        let r = simplify_branches::run(module);
        if r.simplified > 0 {
            changed = true;
        }
        result.simplified += r.simplified;

        let r = dead_phi_elimination::run(module);
        if r.removed > 0 {
            changed = true;
        }
        result.removed += r.removed;

        let r = instruction_merging::run(module);
        if r.merged > 0 {
            changed = true;
        }
        result.merged += r.merged;

        let r = dead_value_elimination::run(module);
        if r.removed > 0 {
            changed = true;
            result.dead_values += r.removed;
        }

        if !changed {
            break;
        }
    }

    result.changed = result.has_any();
    result
}
