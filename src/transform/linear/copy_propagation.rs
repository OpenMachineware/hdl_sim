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

//! Copy propagation (MIR level)

use crate::mir::MIRModule;
use crate::mir::inst::*;
use rayon::prelude::*;
use rustc_hash::FxHashMap;

#[derive(Debug, Default, Clone)]
pub struct CopyPropagationResult {
    pub propagated: usize,
}

pub fn run(module: &mut MIRModule) -> CopyPropagationResult {
    let propagated: usize = module
        .functions
        .par_iter_mut()
        .map(|func| propagate_function(func))
        .sum();
    CopyPropagationResult { propagated }
}

fn propagate_function(func: &mut MIRFunction) -> usize {
    let mut propagated = 0;
    let mut copy_map: FxHashMap<ValueId, ValueId> = FxHashMap::default();

    // Collect the Copy instructions
    for block in &func.blocks {
        for inst in &block.insts {
            if let MIRInst::Copy { dest, src } = inst {
                copy_map.insert(*dest, *src);
            }
        }
    }

    // Propagate
    for block in &mut func.blocks {
        for inst in &mut block.insts {
            if matches!(inst, MIRInst::Copy { .. }) {
                continue;
            }
            let old = inst.clone();
            replace_in_inst(inst, &copy_map);
            if *inst != old {
                propagated += 1;
            }
        }
    }

    propagated
}

fn replace_in_inst(inst: &mut MIRInst, map: &FxHashMap<ValueId, ValueId>) {
    match inst {
        MIRInst::Copy { src, .. } => {
            while let Some(&next) = map.get(src) {
                *src = next;
            }
        }
        MIRInst::BinaryOp { lhs, rhs, .. } => {
            while let Some(&next) = map.get(lhs) {
                *lhs = next;
            }
            while let Some(&next) = map.get(rhs) {
                *rhs = next;
            }
        }
        MIRInst::UnaryOp { src, .. } => {
            while let Some(&next) = map.get(src) {
                *src = next;
            }
        }
        MIRInst::Conditional { cond, true_val, false_val, .. } => {
            while let Some(&next) = map.get(cond) {
                *cond = next;
            }
            while let Some(&next) = map.get(true_val) {
                *true_val = next;
            }
            while let Some(&next) = map.get(false_val) {
                *false_val = next;
            }
        }
        MIRInst::Slice { src, hi, lo, .. } => {
            while let Some(&next) = map.get(src) {
                *src = next;
            }
            while let Some(&next) = map.get(hi) {
                *hi = next;
            }
            while let Some(&next) = map.get(lo) {
                *lo = next;
            }
        }
        MIRInst::Concatenate { operands, .. } => {
            for op in operands {
                while let Some(&next) = map.get(op) {
                    *op = next;
                }
            }
        }
        MIRInst::Replicate { count, operand, .. } => {
            while let Some(&next) = map.get(count) {
                *count = next;
            }
            while let Some(&next) = map.get(operand) {
                *operand = next;
            }
        }
        MIRInst::Cast { src, .. } => {
            while let Some(&next) = map.get(src) {
                *src = next;
            }
        }
        MIRInst::Store { dest, .. } => {
            while let Some(&next) = map.get(dest) {
                *dest = next;
            }
        }
        MIRInst::Branch { cond, .. } => {
            while let Some(&next) = map.get(cond) {
                *cond = next;
            }
        }
        MIRInst::Switch { expr, .. } => {
            while let Some(&next) = map.get(expr) {
                *expr = next;
            }
        }
        MIRInst::Delay { delay, .. } => {
            while let Some(&next) = map.get(delay) {
                *delay = next;
            }
        }
        MIRInst::Wait { cond, .. } => {
            while let Some(&next) = map.get(cond) {
                *cond = next;
            }
        }
        MIRInst::Call { dest: _, args, .. }
        | MIRInst::SystemCall { dest: _, args, .. } => {
            for arg in args {
                while let Some(&next) = map.get(arg) {
                    *arg = next;
                }
            }
        }
        _ => {}
    }
}
