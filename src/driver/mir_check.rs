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

//! MIR test entry point (for testing, not a stable public API)
//!
//! Provides a complete parse -> sema -> HIR -> MIR pipeline and returns
//! a MIRModule + error information, so integration tests can walk the
//! MIR instructions and assert on structure/behavior.

use crate::base::SymbolId;
use crate::driver::hir_check;
use crate::hir::{NodeId, OptPool};
use crate::mir::builder::MIRBuilder;
use crate::mir::inst::BlockId;
use crate::mir::scanner::MIRScanner;
use crate::mir::ssa::{SSABuilder, SSAInfo};
use crate::mir::{MIRFunction, MIRInst, MIRModule};

// ============================================================================
// MirTestOutput
// ============================================================================

/// MIR test output: MIRModule + error information + convenience
/// query methods.
pub struct MirTestOutput {
    pub module: MIRModule,
    parse_errors: Vec<String>,
    sema_errors: Vec<String>,
}

impl MirTestOutput {
    /// No errors in parse + sema
    pub fn ok(&self) -> bool {
        self.parse_errors.is_empty() && self.sema_errors.is_empty()
    }

    pub fn parse_errors(&self) -> &[String] {
        &self.parse_errors
    }

    pub fn sema_errors(&self) -> &[String] {
        &self.sema_errors
    }

    /// Number of MIR functions
    pub fn func_count(&self) -> usize {
        self.module.functions.len()
    }

    /// Get the MIR function by index
    pub fn get_func(&self, idx: usize) -> Option<&MIRFunction> {
        self.module.functions.get(idx)
    }

    /// The first MIR function
    pub fn first_func(&self) -> Option<&MIRFunction> {
        self.module.functions.first()
    }

    /// Find the first MIR instruction matching the predicate,
    /// returning (func_idx, block_id, inst_idx)
    pub fn find_inst(
        &self,
        p: impl Fn(&MIRInst) -> bool,
    ) -> Option<(usize, BlockId, usize)> {
        for (fi, func) in self.module.functions.iter().enumerate() {
            for block in &func.blocks {
                for (ii, inst) in block.insts.iter().enumerate() {
                    if p(inst) {
                        return Some((fi, block.id, ii));
                    }
                }
            }
        }
        None
    }

    /// Find all MIR instructions matching the predicate
    pub fn find_insts(
        &self,
        p: impl Fn(&MIRInst) -> bool,
    ) -> Vec<(usize, BlockId, usize, MIRInst)> {
        let mut result = Vec::new();
        for (fi, func) in self.module.functions.iter().enumerate() {
            for block in &func.blocks {
                for (ii, inst) in block.insts.iter().enumerate() {
                    if p(inst) {
                        result.push((fi, block.id, ii, inst.clone()));
                    }
                }
            }
        }
        result
    }

    /// Count the number of instructions matching the predicate
    pub fn count_insts(&self, p: impl Fn(&MIRInst) -> bool) -> usize {
        self.module
            .functions
            .iter()
            .flat_map(|f| f.blocks.iter())
            .flat_map(|b| b.insts.iter())
            .filter(|i| p(i))
            .count()
    }

    /// Total number of MIR instructions
    pub fn total_insts(&self) -> usize {
        self.module
            .functions
            .iter()
            .flat_map(|f| f.blocks.iter())
            .map(|b| b.insts.len())
            .sum()
    }

    /// Total number of MIR basic blocks
    pub fn total_blocks(&self) -> usize {
        self.module.functions.iter().map(|f| f.blocks.len()).sum()
    }

    /// Check whether an instruction matching the predicate exists
    pub fn has_inst(&self, p: impl Fn(&MIRInst) -> bool) -> bool {
        self.find_inst(p).is_some()
    }
}

// ============================================================================
// mir_check — full pipeline
// ============================================================================

/// Run the full parse -> sema -> HIR -> MIR pipeline from a source
/// string and return a MirTestOutput.
///
/// By default, MIR optimization is not run (suitable for structure
/// testing). Call `mir_check_opt` when optimized MIR is needed.
///
/// For testing only, not a stable public API.
pub fn mir_check(src: &str) -> MirTestOutput {
    mir_check_inner(src, false)
}

/// Run the full pipeline from a source string and execute MIR
/// optimization.
pub fn mir_check_opt(src: &str) -> MirTestOutput {
    mir_check_inner(src, true)
}

fn mir_check_inner(src: &str, optimize: bool) -> MirTestOutput {
    let hir = hir_check(src);

    let parse_errors: Vec<String> =
        hir.parse_errors().iter().map(|e| format!("{:?}", e)).collect();
    let sema_errors: Vec<String> =
        hir.sema_errors().iter().map(|e| format!("{:?}", e)).collect();

    let pool = hir.hir_pool;

    // Phase 1: CFG scan
    let reader_for_scan = pool.view();
    let mut scanner = MIRScanner::new(&reader_for_scan);
    let (_hierarchy, cfg_infos) = scanner.scan();

    // Phase 2: SSA + MIR lowering
    let (reader, mut proc) = pool.into_test_opt();
    let mut opt_pool = OptPool::new(&reader, &mut proc);

    // Build SSA for each CFG
    let mut ssa_infos: Vec<SSAInfo> = Vec::new();
    for cfg_info in &cfg_infos {
        let block_count = cfg_info.block_count();
        let preds_map = cfg_info.preds_map();
        let get_nodes = |bid: BlockId| -> Option<Vec<NodeId>> {
            cfg_info.get_block(bid).map(|b| b.all_node_ids())
        };

        let mut ssa_builder =
            SSABuilder::new(&mut opt_pool, get_nodes, block_count, preds_map);
        ssa_infos.push(ssa_builder.build_ssa());
    }

    // Build MIR
    let mut builder = MIRBuilder::new();
    let mut module = MIRModule::new();
    for (i, cfg_info) in cfg_infos.iter().enumerate() {
        let proc_name = SymbolId(cfg_info.process_node.0 as u32);
        let ssa_info = ssa_infos.get(i);
        let func =
            builder.build_from_cfg(&opt_pool, cfg_info, ssa_info, proc_name);
        module.add_function(func);
    }

    // MIR optimization (optional)
    if optimize {
        crate::transform::run_mir_passes(&mut module);
    }

    drop(opt_pool);

    MirTestOutput { module, parse_errors, sema_errors }
}
