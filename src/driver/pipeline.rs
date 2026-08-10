//! Pipeline - parse → sema → vhir → drop(AST)
//!
//! 关键顺序：parse → sema → vhir → drop。
//! AST 不能在 sema 后立即 drop（builder 要遍历 AST），必须等 vhir 构建完。
//!
//! 内存模型：
//! - arena / strings / symbols / types 是局部变量，pipeline 结束 move 出 owned 部分。
//! - symbols 借用 strings（SymbolPool<'a>），故 symbols 必须先 drop 才能 move strings。
//! - sema_ctx 借用 types，故 sema_ctx 必须先 drop 才能 move types。
//! - 错误路径：先 drop sema_ctx + symbols，再用 DiagnosticEmitter 输出（emitter 借用 strings）。

use crate::ast::node::AstNode;
use crate::base::{DroplessArena, StringPool, SymbolPool, TypePool};
use crate::display::DiagnosticEmitter;
use crate::driver::context::{CompileConfig, CompileCtx, OptLevel};
use crate::hir::HIRScanner;
use crate::hir::opt::{Combiner, PassContext, PassResult};
use crate::hir::ssa::SSABuilder;
use crate::lex::LexToken;
use crate::parser::Parser;
use crate::parser::error::ParserErrorCollector;
use crate::sema::{SemaContext, SemaErrorCollector, SemaVisitor};
use crate::vhir::{IRPool, NodeId, OptPool, VHIRBuilder};
use rayon::prelude::*;

/// Pipeline 产物：owned 的 IR 内存池 + 顶层模块节点 ID。
///
/// AST arena 已释放；IRPool 及后续 IR 常驻此结构。
/// StringPool / TypePool 由 VHIR 引用（ConstValue::String / TypeId），必须一起存活。
pub struct PipelineResult {
    /// VHIR 节点池（Sea of Nodes）
    pub vhir_pool: IRPool,
    /// 顶层 Module 节点 ID 列表
    pub module_ids: Vec<NodeId>,
    /// 类型池（VHIR 节点内联的 TypeId 在此解析）
    pub types: TypePool,
    /// 字符串池（VHIR ConstValue::String / SymbolId 名字解析依赖）
    pub strings: StringPool,
}

/// 运行完整编译流水线。
///
/// 成功返回 PipelineResult；失败（lex/parser/sema 任一有错）返回 Err，
/// 错误已通过 DiagnosticEmitter 输出到 stderr。
pub fn run(ctx: CompileCtx) -> Result<PipelineResult, String> {
    let CompileCtx { config, mut db } = ctx;
    let file_id = db.add_disk_file(&config.input_path).map_err(|e| {
        format!("无法读取入口文件 {:?}: {}", config.input_path, e)
    })?;

    // ----- 局部持有的 arena / pools -----
    let arena = DroplessArena::new();
    let mut strings = StringPool::new();
    let mut types = TypePool::new();
    let mut symbols = SymbolPool::new(&mut strings);

    // ================================================================
    // Phase 1: parse
    // ================================================================
    let (units, parser_errors): (Vec<AstNode>, ParserErrorCollector) = {
        let lt = LexToken::new(&db, file_id, &mut symbols);
        let mut parser = Parser::new(lt, &arena);
        let units = parser.parse();
        let errors = parser.take_errors();
        // parser / lt 在此 drop，释放对 symbols / db 的借用
        (units, errors)
    };

    // ================================================================
    // Phase 2: sema（填注解池）
    // ================================================================
    // SemaContext 现在只借 &mut types（见 context.rs 的生命周期说明），
    // 不再借 symbols/arena/repo，故 drop(sema_ctx) 后 symbols 即可自由释放。
    let mut sema_ctx = SemaContext::new(&mut types);
    {
        let mut visitor = SemaVisitor::new(&mut sema_ctx);
        visitor.visit_ast(&units);
    }

    // 错误检查：任一阶段有错即中止（v1 不做错误恢复）
    let has_parser_errors = !parser_errors.is_empty();
    let has_sema_errors = sema_ctx.errors.has_error();
    if has_parser_errors || has_sema_errors {
        // 提取 sema 错误（SemaErrorCollector 无 Default，用 replace）
        let sema_errors =
            std::mem::replace(&mut sema_ctx.errors, SemaErrorCollector::new());
        // 释放 sema_ctx（解除对 types 的借用）；symbols 未被 sema_ctx 借用，
        // 可直接 drop 以解除对 strings 的借用，供 emitter 使用。
        drop(sema_ctx);
        drop(symbols);

        let mut emitter = DiagnosticEmitter::new(&db, &strings);
        emitter.emit_parser_errors_collector(&parser_errors);
        emitter.emit_sema_errors_collector(&sema_errors);
        emitter.emit_summary();

        return Err(format!(
            "compilation failed: {} parser error(s), {} sema error(s)",
            parser_errors.len(),
            sema_errors.len()
        ));
    }

    // ================================================================
    // Phase 3: vhir（吃注解池，构建 Sea of Nodes）
    // ================================================================
    let mut vhir_pool = IRPool::new();
    let module_ids = {
        let mut builder = VHIRBuilder::new(&mut vhir_pool, &sema_ctx);
        let ids = builder.build_all(&units);
        // builder drop，释放对 vhir_pool / sema_ctx 的借用
        ids
    };

    // ================================================================
    // Phase 3.5: HIR (CFG + SSA + 优化)，条件性执行
    // ================================================================
    if config.opt_level != OptLevel::None {
        vhir_pool = run_hir_passes(vhir_pool, &config);
    }

    // ================================================================
    // Phase 4: 释放 AST + sema（AST arena 整体释放）
    // ================================================================
    // 顺序：sema_ctx（解除 &mut types）→ symbols（解除 &mut strings）
    //       → units / arena（AST 内存池整体释放）
    drop(sema_ctx);
    drop(symbols);
    drop(units); // 显式：不再需要 AST
    drop(arena); // AST 内存池释放

    // ===== move 出 owned 部分 =====
    Ok(PipelineResult { vhir_pool, module_ids, types, strings })
}

/// 便捷入口：从配置运行。
pub fn run_with_config(
    config: CompileConfig,
) -> Result<PipelineResult, String> {
    run(CompileCtx::with_config(config))
}

/// 运行 HIR 优化流水线（CFG + SSA + 优化 + UnSSA）
///
/// 内部流程：
/// 1. 拆分 IRPool 为 PoolReader + Vec<ProcessSubPool>
/// 2. 扫描层次结构，为每个 Process 构建 CFG
/// 3. 对每个 Process **并行** 执行 SSA 构建 + 优化
/// 4. 合并回单一 IRPool（重编号）
pub fn run_hir_passes(pool: IRPool, config: &CompileConfig) -> IRPool {
    if pool.is_empty() {
        return pool;
    }

    // ================================================================
    // Step 1: 拆分子池
    // ================================================================
    let (reader, mut processes) = pool.split();

    if processes.is_empty() {
        // 没有 Process → 无需优化，直接合并
        return IRPool::merge(reader, processes);
    }

    // ================================================================
    // Step 2: 扫描层次结构（只读 PoolReader）
    // ================================================================
    let mut scanner = HIRScanner::new(&reader);
    let (_hierarchy, cfg_infos) = scanner.scan();

    if cfg_infos.is_empty() {
        return IRPool::merge(reader, processes);
    }

    // 构建 Process NodeId → CFGInfo 索引的映射
    let mut proc_to_cfg: Vec<Option<usize>> = vec![None; processes.len()];
    for (ci, cfg) in cfg_infos.iter().enumerate() {
        for (pi, proc) in processes.iter().enumerate() {
            if proc.process_node_id == cfg.process_node {
                proc_to_cfg[pi] = Some(ci);
                break;
            }
        }
    }

    // ================================================================
    // Step 3: 并行 SSA + 优化
    // ================================================================
    let _total_opt_result: PassResult = processes
        .par_iter_mut()
        .enumerate()
        .filter_map(|(pi, proc)| {
            let ci = proc_to_cfg[pi]?;
            let cfg_info = &cfg_infos[ci];
            let mut opt_pool = OptPool::new(&reader, proc);
            let preds_map = cfg_info.preds_map();
            let preds_map_saved = preds_map.clone();

            // 3a. 构建 block_nodes 映射
            let block_nodes: Vec<_> = cfg_info
                .blocks
                .iter()
                .map(|b| (b.id, b.all_node_ids()))
                .collect();

            // 3b. 构建 SSA
            let ssa_info = {
                let get_nodes =
                    |bid: crate::hir::cfg::BasicBlockId| -> Option<Vec<NodeId>> {
                        cfg_info.get_block(bid).map(|b| b.all_node_ids())
                    };
                let mut ssa_builder = SSABuilder::new(
                    &mut opt_pool,
                    get_nodes,
                    cfg_info.block_count(),
                    preds_map,
                );
                ssa_builder.build_ssa()
            };

            // 3c. 运行优化
            if config.opt_level > OptLevel::None {
                let mut ctx = PassContext {
                    block_nodes: block_nodes.clone(),
                    preds_map: preds_map_saved,
                    ssa_info: Some(&ssa_info),
                };
                let mut combiner = Combiner::new();
                Some(combiner.run(&mut opt_pool, &mut ctx))
            } else {
                None
            }
        })
        .fold(PassResult::default, |acc, r| {
            let mut a = acc;
            a.accumulate(r);
            a
        })
        .reduce(PassResult::default, |a, b| {
            let mut r = a;
            r.accumulate(b);
            r
        });

    // ================================================================
    // Step 4: 合并回单一 IRPool
    // ================================================================
    IRPool::merge(reader, processes)
}
