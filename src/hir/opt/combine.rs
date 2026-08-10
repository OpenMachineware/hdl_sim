//! 组合优化器 — 多个 Pass 串联执行

use crate::hir::opt::cond_const_prop::CondConstProp;
use crate::hir::opt::const_prop::ConstProp;
use crate::hir::opt::copy_prop::CopyProp;
use crate::hir::opt::dce::DCEPass;
use crate::hir::opt::dead_assign::DeadAssignElim;
use crate::hir::opt::licm::LicsPass;
use crate::hir::opt::sccp::SCCPPass;
use crate::hir::opt::simplify::SimplifyPass;
use crate::hir::opt::value_numbering::GVNPass;
use crate::hir::opt::{Pass, PassContext, PassResult};
use crate::vhir::OptPool;

/// 组合优化器，存储所有 Pass 的具体实例（避免 trait object 的 lifetime 问题）
pub struct Combiner {
    const_prop: ConstProp,
    simplify: SimplifyPass,
    copy_prop: CopyProp,
    cond_const_prop: CondConstProp,
    sccp: SCCPPass,
    dce: DCEPass,
    dead_assign: DeadAssignElim,
    licm: LicsPass,
    gvn: GVNPass,
}

impl Combiner {
    pub fn new() -> Self {
        Combiner {
            const_prop: ConstProp,
            simplify: SimplifyPass,
            copy_prop: CopyProp,
            cond_const_prop: CondConstProp,
            sccp: SCCPPass,
            dce: DCEPass,
            dead_assign: DeadAssignElim,
            licm: LicsPass,
            gvn: GVNPass,
        }
    }

    pub fn run<'a>(
        &mut self,
        pool: &mut OptPool<'a>,
        ctx: &mut PassContext,
    ) -> PassResult {
        let mut total = PassResult::default();
        let max_iter = 3;

        for _ in 0..max_iter {
            let mut any_changed = false;

            let r = self.const_prop.run(pool, ctx);
            any_changed |= r.changed;
            total.accumulate(r);
            let r = self.simplify.run(pool, ctx);
            any_changed |= r.changed;
            total.accumulate(r);
            let r = self.copy_prop.run(pool, ctx);
            any_changed |= r.changed;
            total.accumulate(r);
            let r = self.sccp.run(pool, ctx);
            any_changed |= r.changed;
            total.accumulate(r);
            let r = self.cond_const_prop.run(pool, ctx);
            any_changed |= r.changed;
            total.accumulate(r);
            let r = self.dce.run(pool, ctx);
            any_changed |= r.changed;
            total.accumulate(r);
            let r = self.dead_assign.run(pool, ctx);
            any_changed |= r.changed;
            total.accumulate(r);
            let r = self.licm.run(pool, ctx);
            any_changed |= r.changed;
            total.accumulate(r);
            let r = self.gvn.run(pool, ctx);
            any_changed |= r.changed;
            total.accumulate(r);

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
