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

//! SSA destruction (Out-of-SSA)
//!
//! Replaces the Phi instructions in MIR with Copy instructions on the
//! basic-block edges.
//! Used as a preliminary step for C++ code generation -- C++ cannot
//! directly express Phi nodes.
//!
//! Algorithm: standard SSA destruction (simplified Briggs 1998)
//! 1. Collect all Phi nodes
//! 2. For each incoming edge of every Phi, insert a Copy in the
//!    predecessor
//! 3. Resolve parallel copies into sequential copies (introduce
//!    temporaries when handling cyclic dependencies)
//! 4. Delete all Phi instructions

use crate::base::TypeId;
use crate::mir::inst::*;
use rustc_hash::FxHashMap;

/// Perform SSA destruction on a MIR function.
///
/// All Phi instructions are replaced by Copy instructions in the
/// predecessor blocks.
/// `value_count` may increase (when temporaries are introduced).
pub fn destroy_ssa(func: &mut MIRFunction) {
    // Collect all Phi information
    let mut block_phis: FxHashMap<
        BlockId,
        Vec<(ValueId, Vec<(BlockId, ValueId)>, TypeId)>,
    > = FxHashMap::default();

    for block in &func.blocks {
        let phis: Vec<_> = block
            .insts
            .iter()
            .filter_map(|inst| {
                if let MIRInst::Phi { dest, sources, ty } = inst {
                    Some((*dest, sources.clone(), *ty))
                } else {
                    None
                }
            })
            .collect();
        if !phis.is_empty() {
            block_phis.insert(block.id, phis);
        }
    }

    if block_phis.is_empty() {
        return;
    }

    // For each block with Phi, insert copies into the predecessors
    for (_, phis) in &block_phis {
        // Organize by predecessor
        let mut pred_copies: FxHashMap<BlockId, Vec<(ValueId, ValueId)>> =
            FxHashMap::default();

        for (dest, sources, _ty) in phis {
            for (pred_block, src_val) in sources {
                pred_copies
                    .entry(*pred_block)
                    .or_default()
                    .push((*dest, *src_val));
            }
        }

        // Insert copies into each predecessor
        for (pred_id, copies) in &pred_copies {
            let ordered = resolve_parallel_copy(copies, func);

            // Find the insertion position: just before the terminator
            let pred_block = func.get_block_mut(*pred_id);
            let insert_pos = if pred_block.insts.is_empty() {
                0
            } else {
                let last = pred_block.insts.len() - 1;
                if pred_block.insts[last].is_control() {
                    last
                } else {
                    pred_block.insts.len()
                }
            };

            for &(dest, src) in &ordered {
                pred_block
                    .insts
                    .insert(insert_pos, MIRInst::Copy { dest, src });
            }
        }
    }

    // Delete all Phi instructions and remove now-meaningless blocks
    for block in &mut func.blocks {
        block.insts.retain(|inst| !matches!(inst, MIRInst::Phi { .. }));
    }
}

/// Resolve parallel copies into a sequential copy list, introducing
/// temporaries where necessary.
///
/// Uses a simplified Briggs algorithm:
/// - Find copies not involved in a cycle (dest is not used as src by
///   another copy) and emit them directly
/// - For cycles, break them with a temporary variable
fn resolve_parallel_copy(
    copies: &[(ValueId, ValueId)],
    func: &mut MIRFunction,
) -> Vec<(ValueId, ValueId)> {
    // Remove no-op copies where dest == src
    let mut work: Vec<(ValueId, ValueId)> =
        copies.iter().filter(|(d, s)| d != s).copied().collect();

    let mut result = Vec::new();

    while !work.is_empty() {
        // Find a "ready" copy: dest is not used as src by any remaining
        // copy
        let ready_idx = work
            .iter()
            .position(|&(dest, _)| !work.iter().any(|&(_, src)| src == dest));

        if let Some(idx) = ready_idx {
            let (dest, src) = work.swap_remove(idx);
            result.push((dest, src));
        } else {
            // A cyclic dependency exists; introduce a temporary to break it
            // Take the first copy: temp = src
            let (dest, src) = work[0];
            let temp = func.alloc_value();
            func.value_count = func.value_count.max(temp.0 + 1);

            // Substitute with the temporary: temp <- src, dest <- temp
            result.push((temp, src));
            result.push((dest, temp));
            work.remove(0);
        }
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::{FourStateValue, SymbolId, TypeId};

    fn make_func() -> MIRFunction {
        MIRFunction::new(SymbolId(0))
    }

    #[test]
    fn test_destroy_ssa_simple() {
        let mut func = make_func();

        // B0: entry
        let b0 = func.alloc_block();
        // B1: block with Phi
        let b1 = func.alloc_block();

        let v0 = func.alloc_value();
        let v1 = func.alloc_value();
        let v2 = func.alloc_value();

        // B0: v0 = const 1; jump B1
        let inst = MIRInst::Const {
            dest: v0,
            value: FourStateValue::from_u64(1),
            ty: TypeId(0),
        };
        func.get_block_mut(b0).insts.push(inst);
        func.get_block_mut(b0).insts.push(MIRInst::Jump { target: b1 });

        // B1: v2 = phi(v0:B0, v1:B1); ... v1 = add v2, v2; jump B1
        func.get_block_mut(b1).insts.push(MIRInst::Phi {
            dest: v2,
            sources: vec![(b0, v0), (b1, v1)],
            ty: TypeId(0),
        });
        func.get_block_mut(b1).insts.push(MIRInst::BinaryOp {
            dest: v1,
            op: MIRBinaryOp::Add,
            lhs: v2,
            rhs: v2,
            ty: TypeId(0),
        });
        func.get_block_mut(b1).insts.push(MIRInst::Jump { target: b1 });

        destroy_ssa(&mut func);

        // B0 should now have a copy before the jump: v2 = v0
        let b0_block = func.get_block(b0);
        let mut found_copy = false;
        for inst in &b0_block.insts {
            if let MIRInst::Copy { dest, src } = inst {
                if *dest == v2 && *src == v0 {
                    found_copy = true;
                }
            }
        }
        assert!(found_copy, "B0 should have v2 = v0 copy");

        // B1 should no longer have a Phi
        let b1_block = func.get_block(b1);
        let has_phi =
            b1_block.insts.iter().any(|i| matches!(i, MIRInst::Phi { .. }));
        assert!(!has_phi, "B1 should have no Phi after destruction");
    }
}
