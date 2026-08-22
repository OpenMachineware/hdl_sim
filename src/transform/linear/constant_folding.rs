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
