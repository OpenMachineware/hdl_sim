// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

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
