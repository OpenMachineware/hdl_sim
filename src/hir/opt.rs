// src/hir/opt.rs

//! HIR 优化 Pass 管理

pub mod combine;
pub mod cond_const_prop;
pub mod const_prop;
pub mod copy_prop;
pub mod dce;
pub mod dead_assign;
pub mod licm;
pub mod simplify;
pub mod value_numbering;

pub use combine::Combiner;
pub use cond_const_prop::ConditionalConstantPropagation;
pub use const_prop::ConstantPropagation;
pub use copy_prop::CopyPropagation;
pub use dce::DeadCodeElimination;
pub use dead_assign::DeadAssignmentElimination;
pub use licm::LoopInvariantCodeMotion;
pub use simplify::AlgebraicSimplifier;
pub use value_numbering::GlobalValueNumbering;

use crate::hir::ssa::SSAInfo;
use crate::vhir::VHIRPool;

pub trait Pass {
    fn name(&self) -> &'static str;
    fn run(
        &mut self,
        pool: &mut VHIRPool,
        ssa_info: &mut SSAInfo,
    ) -> PassResult;
}

#[derive(Debug, Clone, Default)]
pub struct PassResult {
    pub nodes_removed: usize,
    pub nodes_added: usize,
    pub edges_redirected: usize,
    pub changed: bool,
}

impl PassResult {
    pub fn accumulate(&mut self, other: PassResult) {
        self.nodes_removed += other.nodes_removed;
        self.nodes_added += other.nodes_added;
        self.edges_redirected += other.edges_redirected;
        self.changed = self.changed || other.changed;
    }
}

#[derive(Debug, Clone, Default)]
pub struct OptimizationStats {
    pub total_nodes_removed: usize,
    pub total_nodes_added: usize,
    pub total_edges_redirected: usize,
    pub passes_run: usize,
}

impl OptimizationStats {
    pub fn accumulate(&mut self, result: PassResult) {
        self.total_nodes_removed += result.nodes_removed;
        self.total_nodes_added += result.nodes_added;
        self.total_edges_redirected += result.edges_redirected;
        self.passes_run += 1;
    }

    pub fn is_empty(&self) -> bool {
        self.total_nodes_removed == 0
            && self.total_nodes_added == 0
            && self.total_edges_redirected == 0
    }
}
