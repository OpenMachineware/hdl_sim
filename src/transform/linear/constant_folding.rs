// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! Constant folding (MIR level)

use crate::base::FourStateValue;
use crate::mir::MIRModule;
use crate::mir::inst::{self, *};
use rayon::prelude::*;
use rustc_hash::FxHashMap;

#[derive(Debug, Default, Clone)]
pub struct ConstantFoldingResult {
    pub folded: usize,
}

pub fn run(module: &mut MIRModule) -> ConstantFoldingResult {
    let folded: usize =
        module.functions.par_iter_mut().map(|func| fold_function(func)).sum();
    ConstantFoldingResult { folded }
}

fn fold_function(func: &mut MIRFunction) -> usize {
    let mut folded = 0;

    for block in &mut func.blocks {
        // First collect all current constants
        let const_map: FxHashMap<ValueId, FourStateValue> =
            collect_constants(block);

        let mut i = 0;
        while i < block.insts.len() {
            let inst = &block.insts[i];
            let const_result = match inst {
                MIRInst::BinaryOp { op, lhs, rhs, .. } => {
                    let l = const_map.get(lhs).cloned();
                    let r = const_map.get(rhs).cloned();
                    match (l, r) {
                        (Some(lv), Some(rv)) => {
                            Some(inst::eval_binary_fourstate(*op, lv, rv))
                        }
                        _ => None,
                    }
                }
                MIRInst::UnaryOp { op, src, .. } => const_map
                    .get(src)
                    .map(|&v| inst::eval_unary_fourstate(*op, v)),
                _ => None,
            };

            if let Some(val) = const_result {
                let dest = inst.dest().unwrap();
                let ty = match inst {
                    MIRInst::BinaryOp { ty, .. }
                    | MIRInst::UnaryOp { ty, .. } => *ty,
                    _ => crate::base::TypeId(0),
                };
                block.insts[i] = MIRInst::Const { dest, value: val, ty };
                folded += 1;
            }
            i += 1;
        }
    }

    folded
}

fn collect_constants(block: &MIRBlock) -> FxHashMap<ValueId, FourStateValue> {
    let mut map = FxHashMap::default();
    for inst in &block.insts {
        if let MIRInst::Const { dest, value, .. } = inst {
            map.insert(*dest, *value);
        }
    }
    map
}
