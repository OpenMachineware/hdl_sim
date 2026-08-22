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

//! MIR hierarchy scanner
//!
//! Builds a CFG for each Process on top of the HIR scanner.

use crate::hir::PoolReader;
use crate::hir::node::NodeId;
use crate::hir::{HierarchyScanner as HIRScanner, ModuleHierarchy};
use crate::mir::cfg::{CFGBuilder, CfgBlock};
use crate::mir::inst::BlockId;

pub struct MIRScanner<'a> {
    pool: &'a PoolReader,
    hir_scanner: HIRScanner<'a>,
}

impl<'a> MIRScanner<'a> {
    pub fn new(pool: &'a PoolReader) -> Self {
        MIRScanner { pool, hir_scanner: HIRScanner::new(pool) }
    }

    /// Scan the hierarchy and build a CFG for each Process
    pub fn scan(&mut self) -> (ModuleHierarchy, Vec<CFGInfo>) {
        let hierarchy = self.hir_scanner.scan();
        let mut cfg_infos = Vec::new();

        for (_module_id, process_nodes) in hierarchy.processes.iter() {
            for &process_node in process_nodes {
                let cfg_info = self.build_cfg_for_process(process_node);
                cfg_infos.push(cfg_info);
            }
        }

        (hierarchy, cfg_infos)
    }

    fn build_cfg_for_process(&mut self, process_node: NodeId) -> CFGInfo {
        let mut builder = CFGBuilder::new(self.pool);
        let (entry, blocks) = builder.build_for_process(process_node);

        CFGInfo { process_node, entry_block: entry, blocks }
    }
}

#[derive(Debug, Clone)]
pub struct CFGInfo {
    pub process_node: NodeId,
    pub entry_block: BlockId,
    /// Contains all basic blocks (preds/succs computed at build time)
    pub blocks: Vec<CfgBlock>,
}

impl CFGInfo {
    pub fn get_block(&self, id: BlockId) -> Option<&CfgBlock> {
        self.blocks.get(id.0 as usize)
    }

    pub fn block_count(&self) -> u32 {
        self.blocks.len() as u32
    }

    /// Build a predecessor map
    pub fn preds_map(&self) -> rustc_hash::FxHashMap<BlockId, Vec<BlockId>> {
        let mut map = rustc_hash::FxHashMap::default();
        for block in &self.blocks {
            map.insert(block.id, block.preds.clone());
        }
        map
    }
}
