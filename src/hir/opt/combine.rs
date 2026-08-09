//! 组合优化器
//!
//! 多个优化 Pass 的组合执行

use crate::hir::opt::Pass;
use crate::hir::opt::PassResult;
use crate::hir::opt::cond_const_prop::ConditionalConstantPropagation;
use crate::hir::opt::const_prop::ConstantPropagation;
use crate::hir::opt::copy_prop::CopyPropagation;
use crate::hir::opt::dce::DeadCodeElimination;
use crate::hir::opt::dead_assign::DeadAssignmentElimination;
use crate::hir::opt::licm::LoopInvariantCodeMotion;
use crate::hir::opt::simplify::AlgebraicSimplifier;
use crate::hir::opt::value_numbering::GlobalValueNumbering;
use crate::hir::ssa::SSAInfo;
use crate::vhir::VHIRPool;

pub struct Combiner {
    passes: Vec<Box<dyn Pass>>,
}

impl Combiner {
    pub fn new() -> Self {
        let mut combiner = Combiner { passes: Vec::new() };

        // 按顺序添加 Pass
        combiner.passes.push(Box::new(ConstantPropagation));
        combiner.passes.push(Box::new(CopyPropagation));
        combiner.passes.push(Box::new(AlgebraicSimplifier));
        combiner.passes.push(Box::new(DeadCodeElimination));
        combiner.passes.push(Box::new(DeadAssignmentElimination));
        combiner.passes.push(Box::new(ConditionalConstantPropagation));
        combiner.passes.push(Box::new(GlobalValueNumbering));
        combiner.passes.push(Box::new(LoopInvariantCodeMotion));

        combiner
    }

    pub fn run(
        &mut self,
        pool: &mut VHIRPool,
        ssa_info: &mut SSAInfo,
    ) -> PassResult {
        let mut total_result = PassResult::default();
        let max_iterations = 3;

        for _ in 0..max_iterations {
            let mut changed = false;
            for pass in &mut self.passes {
                let result = pass.run(pool, ssa_info);
                if result.changed {
                    changed = true;
                }
                total_result.accumulate(result);
            }
            if !changed {
                break;
            }
        }

        total_result
    }
}

impl Default for Combiner {
    fn default() -> Self {
        Self::new()
    }
}
