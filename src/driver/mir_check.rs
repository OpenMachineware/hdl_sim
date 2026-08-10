//! MIR 测试入口（测试用，非稳定公开 API）
//!
//! 提供完整 parse→sema→HIR→MIR 流水线，返回 MIRModule + 错误信息，
//! 便于集成测试遍历 MIR 指令并断言结构/行为。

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

/// MIR 测试输出：MIRModule + 错误信息 + 便捷查询方法。
pub struct MirTestOutput {
    pub module: MIRModule,
    parse_errors: Vec<String>,
    sema_errors: Vec<String>,
}

impl MirTestOutput {
    /// parse + sema 全无错
    pub fn ok(&self) -> bool {
        self.parse_errors.is_empty() && self.sema_errors.is_empty()
    }

    pub fn parse_errors(&self) -> &[String] {
        &self.parse_errors
    }

    pub fn sema_errors(&self) -> &[String] {
        &self.sema_errors
    }

    /// MIR 函数数量
    pub fn func_count(&self) -> usize {
        self.module.functions.len()
    }

    /// 按索引获取 MIR 函数
    pub fn get_func(&self, idx: usize) -> Option<&MIRFunction> {
        self.module.functions.get(idx)
    }

    /// 第一个 MIR 函数
    pub fn first_func(&self) -> Option<&MIRFunction> {
        self.module.functions.first()
    }

    /// 查找第一个匹配谓词的 MIR 指令，返回 (func_idx, block_id, inst_idx)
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

    /// 查找所有匹配谓词的 MIR 指令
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

    /// 统计匹配谓词的指令数量
    pub fn count_insts(&self, p: impl Fn(&MIRInst) -> bool) -> usize {
        self.module
            .functions
            .iter()
            .flat_map(|f| f.blocks.iter())
            .flat_map(|b| b.insts.iter())
            .filter(|i| p(i))
            .count()
    }

    /// 所有 MIR 指令总数
    pub fn total_insts(&self) -> usize {
        self.module
            .functions
            .iter()
            .flat_map(|f| f.blocks.iter())
            .map(|b| b.insts.len())
            .sum()
    }

    /// 所有 MIR 基本块总数
    pub fn total_blocks(&self) -> usize {
        self.module.functions.iter().map(|f| f.blocks.len()).sum()
    }

    /// 检查是否存在匹配谓词的指令
    pub fn has_inst(&self, p: impl Fn(&MIRInst) -> bool) -> bool {
        self.find_inst(p).is_some()
    }
}

// ============================================================================
// mir_check — 完整流水线
// ============================================================================

/// 从源码字符串运行完整 parse→sema→HIR→MIR 流水线，返回 MirTestOutput。
///
/// 默认不运行 MIR 优化（适合结构测试）。
/// 需要优化后的 MIR 时调用 `mir_check_opt`。
///
/// 测试专用，非稳定公开 API。
pub fn mir_check(src: &str) -> MirTestOutput {
    mir_check_inner(src, false)
}

/// 从源码字符串运行完整流水线并执行 MIR 优化。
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

    // Phase 1: CFG 扫描
    let reader_for_scan = pool.view();
    let mut scanner = MIRScanner::new(&reader_for_scan);
    let (_hierarchy, cfg_infos) = scanner.scan();

    // Phase 2: SSA + MIR 降级
    let (reader, mut proc) = pool.into_test_opt();
    let mut opt_pool = OptPool::new(&reader, &mut proc);

    // 为每个 CFG 构建 SSA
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

    // 构建 MIR
    let mut builder = MIRBuilder::new();
    let mut module = MIRModule::new();
    for (i, cfg_info) in cfg_infos.iter().enumerate() {
        let proc_name = SymbolId(cfg_info.process_node.0 as u32);
        let ssa_info = ssa_infos.get(i);
        let func =
            builder.build_from_cfg(&opt_pool, cfg_info, ssa_info, proc_name);
        module.add_function(func);
    }

    // MIR 优化（可选）
    if optimize {
        crate::transform::run_mir_passes(&mut module);
    }

    drop(opt_pool);

    MirTestOutput { module, parse_errors, sema_errors }
}
