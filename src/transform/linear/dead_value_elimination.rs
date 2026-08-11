// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! Dead value elimination

use crate::mir::MIRModule;
use crate::mir::inst::*;
use rayon::prelude::*;
use rustc_hash::FxHashSet;

#[derive(Debug, Default, Clone)]
pub struct DeadValueEliminationResult {
    pub removed: usize,
}

pub fn run(module: &mut MIRModule) -> DeadValueEliminationResult {
    let removed: usize = module
        .functions
        .par_iter_mut()
        .map(|func| eliminate_dead_values(func))
        .sum();
    DeadValueEliminationResult { removed }
}

fn eliminate_dead_values(func: &mut MIRFunction) -> usize {
    let mut removed = 0;
    let mut work = true;

    while work {
        work = false;

        let mut used_vals: FxHashSet<ValueId> = FxHashSet::default();
        for block in &func.blocks {
            for inst in &block.insts {
                for &v in inst_value_operands(inst).iter() {
                    used_vals.insert(v);
                }
            }
        }

        for block in &mut func.blocks {
            let new_insts: Vec<MIRInst> = block
                .insts
                .iter()
                .filter(|inst| {
                    if matches!(inst, MIRInst::Phi { .. }) {
                        return true; // Phi handled separately
                    }
                    match inst.dest() {
                        Some(dest) if !used_vals.contains(&dest) => {
                            removed += 1;
                            work = true;
                            false
                        }
                        _ => true,
                    }
                })
                .cloned()
                .collect();
            block.insts = new_insts;
        }
    }

    removed
}

fn inst_value_operands(inst: &MIRInst) -> Vec<ValueId> {
    let mut ops = Vec::new();
    match inst {
        MIRInst::BinaryOp { lhs, rhs, .. } => {
            ops.push(*lhs);
            ops.push(*rhs);
        }
        MIRInst::UnaryOp { src, .. } => ops.push(*src),
        MIRInst::Conditional { cond, true_val, false_val, .. } => {
            ops.push(*cond);
            ops.push(*true_val);
            ops.push(*false_val);
        }
        MIRInst::Copy { src, .. } => ops.push(*src),
        MIRInst::Slice { src, hi, lo, .. } => {
            ops.push(*src);
            ops.push(*hi);
            ops.push(*lo);
        }
        MIRInst::Concatenate { operands, .. } => ops.extend(operands),
        MIRInst::Replicate { count, operand, .. } => {
            ops.push(*count);
            ops.push(*operand);
        }
        MIRInst::Cast { src, .. } => ops.push(*src),
        MIRInst::Store { dest, .. } => ops.push(*dest),
        MIRInst::Branch { cond, .. } => ops.push(*cond),
        MIRInst::Switch { expr, .. } => ops.push(*expr),
        MIRInst::Delay { delay, .. } => ops.push(*delay),
        MIRInst::Wait { cond, .. } => ops.push(*cond),
        MIRInst::Phi { sources, .. } => {
            ops.extend(sources.iter().map(|&(_, v)| v))
        }
        MIRInst::Call { args, .. } | MIRInst::SystemCall { args, .. } => {
            ops.extend(args)
        }
        _ => {}
    }
    ops
}
