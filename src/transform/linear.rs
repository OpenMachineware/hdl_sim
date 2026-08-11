// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! Linear instruction-list-level optimization passes
//!
//! Currently MIR stays in SSA form throughout (including Phi instructions).
//!
//! TODO: when MIR is wired into actual code generation (C++/Verilog), an
//! Out-of-SSA pass (standard algorithm: SSA destruction / Briggs
//! algorithm) needs to be inserted after optimization and before code
//! generation, replacing the Phi instructions with copy instructions on
//! the basic-block edges.

pub mod constant_folding;
pub mod copy_propagation;
pub mod dead_phi_elimination;
pub mod dead_value_elimination;
pub mod instruction_merging;
pub mod simplify_branches;

use crate::mir::MIRModule;

/// Linear pass statistics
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

/// Run all linear instruction-list-level optimizations (iterate until
/// convergence)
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
