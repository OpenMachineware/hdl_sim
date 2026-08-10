//! HIR 层次结构扫描器
//!
//! 在 VHIR 扫描器基础上，为每个 Process 构建 CFG。

use crate::hir::BasicBlock;
use crate::hir::BasicBlockId;
use crate::hir::cfg::CFGBuilder;
use crate::vhir::PoolReader;
use crate::vhir::node::NodeId;
use crate::vhir::{HierarchyScanner as VHIRScanner, ModuleHierarchy};

pub struct HIRScanner<'a> {
    pool: &'a PoolReader,
    vhir_scanner: VHIRScanner<'a>,
}

impl<'a> HIRScanner<'a> {
    pub fn new(pool: &'a PoolReader) -> Self {
        HIRScanner { pool, vhir_scanner: VHIRScanner::new(pool) }
    }

    /// 扫描层次结构 + 为每个 Process 构建 CFG
    pub fn scan(&mut self) -> (ModuleHierarchy, Vec<CFGInfo>) {
        let hierarchy = self.vhir_scanner.scan();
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
    pub entry_block: BasicBlockId,
    /// 包含所有基本块（构建时已计算 preds/succs）
    pub blocks: Vec<BasicBlock>,
}

impl CFGInfo {
    pub fn get_block(&self, id: BasicBlockId) -> Option<&BasicBlock> {
        self.blocks.get(id.0 as usize)
    }

    pub fn block_count(&self) -> u32 {
        self.blocks.len() as u32
    }

    /// 构建前驱映射
    pub fn preds_map(
        &self,
    ) -> rustc_hash::FxHashMap<BasicBlockId, Vec<BasicBlockId>> {
        let mut map = rustc_hash::FxHashMap::default();
        for block in &self.blocks {
            map.insert(block.id, block.preds.clone());
        }
        map
    }
}
