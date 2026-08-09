//! 组合优化器 — 多个 Pass 串联执行

use crate::hir::opt::cond_const_prop::CondConstProp;
use crate::hir::opt::const_prop::ConstProp;
use crate::hir::opt::copy_prop::CopyProp;
use crate::hir::opt::dce::DCEPass;
use crate::hir::opt::dead_assign::DeadAssignElim;
use crate::hir::opt::licm::LicsPass;
use crate::hir::opt::simplify::SimplifyPass;
use crate::hir::opt::value_numbering::GVNPass;
use crate::hir::opt::{Pass, PassContext, PassResult};
use crate::vhir::IRPool;

pub struct Combiner {
    passes: Vec<Box<dyn Pass>>,
}

impl Combiner {
    pub fn new() -> Self {
        let mut combiner = Combiner { passes: Vec::new() };
        // 按优化顺序排列
        combiner.passes.push(Box::new(ConstProp));
        combiner.passes.push(Box::new(SimplifyPass));
        combiner.passes.push(Box::new(CopyProp));
        combiner.passes.push(Box::new(CondConstProp));
        combiner.passes.push(Box::new(DCEPass));
        combiner.passes.push(Box::new(DeadAssignElim));
        combiner.passes.push(Box::new(LicsPass));
        combiner.passes.push(Box::new(GVNPass));
        combiner
    }

    pub fn run(&mut self, pool: &mut IRPool, ctx: &PassContext) -> PassResult {
        let mut total = PassResult::default();
        let max_iter = 3;

        for _ in 0..max_iter {
            let mut any_changed = false;
            for pass in &mut self.passes {
                let r = pass.run(pool, ctx);
                if r.changed {
                    any_changed = true;
                }
                total.accumulate(r);
            }
            if !any_changed {
                break;
            }
        }

        total
    }
}

impl Default for Combiner {
    fn default() -> Self {
        Self::new()
    }
}
