// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! Instruction merging

use crate::mir::MIRModule;
use crate::mir::inst::*;
use rayon::prelude::*;

#[derive(Debug, Default, Clone)]
pub struct InstructionMergingResult {
    pub merged: usize,
}

pub fn run(module: &mut MIRModule) -> InstructionMergingResult {
    let merged: usize =
        module.functions.par_iter_mut().map(|func| merge_function(func)).sum();
    InstructionMergingResult { merged }
}

fn merge_function(func: &mut MIRFunction) -> usize {
    let mut merged = 0;

    for block in &mut func.blocks {
        let mut i = 0;
        while i + 1 < block.insts.len() {
            let can_merge = matches!(
                (&block.insts[i], &block.insts[i + 1]),
                (MIRInst::Copy { .. }, MIRInst::Copy { .. })
            );

            if can_merge {
                if let MIRInst::Copy { dest: _d1, src: s1 } = block.insts[i] {
                    if let MIRInst::Copy { dest: d2, .. } = block.insts[i + 1] {
                        block.insts[i + 1] =
                            MIRInst::Copy { dest: d2, src: s1 };
                        merged += 1;
                    }
                }
            }
            i += 1;
        }
    }

    merged
}
