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

//! Branch simplification

use crate::base::FourStateValue;
use crate::mir::MIRModule;
use crate::mir::inst::*;
use rayon::prelude::*;

#[derive(Debug, Default, Clone)]
pub struct SimplifyBranchesResult {
    pub simplified: usize,
}

pub fn run(module: &mut MIRModule) -> SimplifyBranchesResult {
    let simplified: usize = module
        .functions
        .par_iter_mut()
        .map(|func| simplify_function(func))
        .sum();
    SimplifyBranchesResult { simplified }
}

fn simplify_function(func: &mut MIRFunction) -> usize {
    let mut simplified = 0;
    let mut replacements: Vec<(usize, ValueId)> = Vec::new();

    // First collect the Branches to check
    for (block_idx, block) in func.blocks.iter().enumerate() {
        if let Some(MIRInst::Branch { cond, .. }) = block.insts.last() {
            replacements.push((block_idx, *cond));
        }
    }

    // Then find the constant and replace it
    for (block_idx, cond) in replacements {
        let cv = find_const_for_value(func, cond);
        let replacement = match cv {
            Some(v) if v.value == 1 && v.xz_mask == 0 => {
                let block = &func.blocks[block_idx];
                if let Some(MIRInst::Branch { true_block, .. }) =
                    block.insts.last()
                {
                    Some(MIRInst::Jump { target: *true_block })
                } else {
                    None
                }
            }
            Some(v) if v.value == 0 && v.xz_mask == 0 => {
                let block = &func.blocks[block_idx];
                if let Some(MIRInst::Branch { false_block, .. }) =
                    block.insts.last()
                {
                    Some(MIRInst::Jump { target: *false_block })
                } else {
                    None
                }
            }
            _ => None,
        };

        if let Some(new_inst) = replacement {
            let last_idx = func.blocks[block_idx].insts.len() - 1;
            func.blocks[block_idx].insts[last_idx] = new_inst;
            simplified += 1;
        }
    }

    simplified
}

fn find_const_for_value(
    func: &MIRFunction,
    vid: ValueId,
) -> Option<FourStateValue> {
    for block in &func.blocks {
        for inst in &block.insts {
            if let MIRInst::Const { dest, value, .. } = inst {
                if *dest == vid {
                    return Some(*value);
                }
            }
        }
    }
    None
}
