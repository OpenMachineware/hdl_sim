// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu & HDLSim Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later
//
// This file is part of hdl_sim.
//
// hdl_sim is free software: you can redistribute it and/or modify
// it under the terms of the GNU Affero General Public License as
// published by the Free Software Foundation, either version 3 of
// the License, or (at your option) any later version.
//
// hdl_sim is also available under a commercial license.
// See COMMERCIAL-LICENSE.md for details.
// For commercial licensing inquiries, please contact the author.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
// GNU Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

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
