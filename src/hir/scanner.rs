//! HIR 层次结构扫描器
//!
//! 在 VHIR 扫描器基础上，添加 CFG 信息

use crate::hir::BasicBlockId;
use crate::vhir::VHIRPool;
use crate::vhir::node::NodeId;
use crate::vhir::{HierarchyScanner as VHIRScanner, ModuleHierarchy};

pub struct HIRScanner<'a> {
    pool: &'a VHIRPool,
    vhir_scanner: VHIRScanner<'a>,
}

impl<'a> HIRScanner<'a> {
    pub fn new(pool: &'a VHIRPool) -> Self {
        HIRScanner { pool, vhir_scanner: VHIRScanner::new(pool) }
    }

    /// 扫描层次结构 + 为每个 Process 构建 CFG
    pub fn scan(&mut self) -> (ModuleHierarchy, Vec<CFGInfo>) {
        let hierarchy = self.vhir_scanner.scan();
        let mut cfg_infos = Vec::new();

        #[allow(unused_variables)]
        for (module_id, process_nodes) in hierarchy.processes.iter() {
            for &process_node in process_nodes {
                let cfg_info = self.build_cfg_for_process(process_node);
                cfg_infos.push(cfg_info);
            }
        }

        (hierarchy, cfg_infos)
    }

    fn build_cfg_for_process(&mut self, process_node: NodeId) -> CFGInfo {
        use crate::hir::cfg::CFGBuilder;
        let mut builder = CFGBuilder::new(self.pool);
        let entry = builder.build_for_process(process_node);
        // 计算边
        // builder.compute_edges();
        // 注意：compute_edges 需要 &mut self，但 builder 已经 move 了
        // 可以在 CFGBuilder 内部实现 compute_edges，或者重新设计

        CFGInfo {
            process_node,
            entry_block: entry,
            // blocks: builder.blocks().to_vec(),
        }
    }
}

pub struct CFGInfo {
    pub process_node: NodeId,
    pub entry_block: BasicBlockId,
    // pub blocks: Vec<BasicBlock>,
}
