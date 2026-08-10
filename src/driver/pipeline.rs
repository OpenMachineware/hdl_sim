//! Pipeline - parse → sema → hir → drop(AST)
//!
//! 关键顺序：parse → sema → hir → drop。
//! AST 不能在 sema 后立即 drop（builder 要遍历 AST），必须等 hir 构建完。
//!
//! 内存模型：
//! - arena / strings / symbols / types 是局部变量，pipeline 结束 move 出 owned 部分。
//! - symbols 借用 strings（SymbolPool<'a>），故 symbols 必须先 drop 才能 move strings。
//! - sema_ctx 借用 types，故 sema_ctx 必须先 drop 才能 move types。
//! - 错误路径：先 drop sema_ctx + symbols，再用 DiagnosticEmitter 输出（emitter 借用 strings）。

use crate::ast::node::AstNode;
use crate::base::{DroplessArena, StringPool, SymbolId, SymbolPool, TypePool};
use crate::display::DiagnosticEmitter;
use crate::driver::context::{CompileConfig, CompileCtx, OptLevel};
use crate::hir::{HIRBuilder, IRPool, NodeId, OptPool};
use crate::lex::LexToken;
use crate::mir::builder::MIRBuilder;
use crate::mir::inst::{BlockId, MIRModule};
use crate::mir::scanner::MIRScanner;
use crate::mir::ssa::SSABuilder;
use crate::parser::Parser;
use crate::parser::error::ParserErrorCollector;
use crate::sema::{SemaContext, SemaErrorCollector, SemaVisitor};
use rayon::prelude::*;

/// Pipeline 产物：owned 的 IR 内存池 + 顶层模块节点 ID。
///
/// AST arena 已释放；IRPool 及后续 IR 常驻此结构。
/// StringPool / TypePool 由 HIR 引用（ConstValue::String / TypeId），必须一起存活。
pub struct PipelineResult {
    /// HIR 节点池（Sea of Nodes）
    pub hir_pool: IRPool,
    /// 顶层 Module 节点 ID 列表
    pub module_ids: Vec<NodeId>,
    /// 类型池（HIR 节点内联的 TypeId 在此解析）
    pub types: TypePool,
    /// 字符串池（HIR ConstValue::String / SymbolId 名字解析依赖）
    pub strings: StringPool,
}

/// 运行完整编译流水线。
///
/// 成功返回 PipelineResult；失败（lex/parser/sema 任一有错）返回 Err，
/// 错误已通过 DiagnosticEmitter 输出到 stderr。
pub fn run(ctx: CompileCtx) -> Result<PipelineResult, String> {
    let CompileCtx { config, mut db } = ctx;

    // 配置并行线程数
    if let Some(threads) = config.parallel_threads {
        if threads > 0 {
            rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build_global()
                .map_err(|e| format!("无法创建线程池: {}", e))?;
        }
    }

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
    let mut sema_ctx = SemaContext::new(&mut types);
    {
        let mut visitor = SemaVisitor::new(&mut sema_ctx);
        visitor.visit_ast(&units);
    }

    // 错误检查：任一阶段有错即中止
    let has_parser_errors = !parser_errors.is_empty();
    let has_sema_errors = sema_ctx.errors.has_error();
    if has_parser_errors || has_sema_errors {
        let sema_errors =
            std::mem::replace(&mut sema_ctx.errors, SemaErrorCollector::new());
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
    // Phase 3: hir（吃注解池，构建 Sea of Nodes）
    // ================================================================
    let mut hir_pool = IRPool::new();
    let module_ids = {
        let mut builder = HIRBuilder::new(&mut hir_pool, &sema_ctx);
        let ids = builder.build_all(&units);
        ids
    };

    // ================================================================
    // Phase 3.5: CFG + SSA（MIR 前置），条件性执行
    // ================================================================
    if config.opt_level != OptLevel::None {
        hir_pool = run_cfg_ssa_passes(hir_pool, &config);
    }

    // ================================================================
    // Phase 4: 释放 AST + sema
    // ================================================================
    drop(sema_ctx);
    drop(symbols);
    drop(units);
    drop(arena);

    // ===== move 出 owned 部分 =====
    Ok(PipelineResult { hir_pool, module_ids, types, strings })
}

/// 便捷入口：从配置运行。
pub fn run_with_config(
    config: CompileConfig,
) -> Result<PipelineResult, String> {
    run(CompileCtx::with_config(config))
}

/// 运行 CFG + SSA 管线（MIR 的前置步骤）
///
/// 为每个 Process 构建 CFG 和 SSA，不进行 HIR 层优化。
/// 优化统一在 MIR 层完成。
pub fn run_cfg_ssa_passes(pool: IRPool, _config: &CompileConfig) -> IRPool {
    if pool.is_empty() {
        return pool;
    }

    // ================================================================
    // Step 1: 拆分子池
    // ================================================================
    let (reader, mut processes) = pool.split();

    if processes.is_empty() {
        return IRPool::merge(reader, processes);
    }

    // ================================================================
    // Step 2: 扫描层次结构 + 构建 CFG
    // ================================================================
    let mut scanner = MIRScanner::new(&reader);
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
    // Step 3: 并行 SSA 构建
    // ================================================================
    processes.par_iter_mut().enumerate().for_each(|(pi, proc)| {
        let ci = match proc_to_cfg[pi] {
            Some(c) => c,
            None => return,
        };
        let cfg_info = &cfg_infos[ci];
        let mut opt_pool = OptPool::new(&reader, proc);
        let preds_map = cfg_info.preds_map();

        // 构建 SSA
        let get_nodes = |bid: BlockId| -> Option<Vec<NodeId>> {
            cfg_info.get_block(bid).map(|b| b.all_node_ids())
        };
        let mut ssa_builder = SSABuilder::new(
            &mut opt_pool,
            get_nodes,
            cfg_info.block_count(),
            preds_map,
        );
        let _ssa_info = ssa_builder.build_ssa();
        // SSA 结果已写入 OptPool 内的 HIR 节点
    });

    // ================================================================
    // Step 4: 合并回单一 IRPool
    // ================================================================
    IRPool::merge(reader, processes)
}

/// 完整编译：源码 → MIR 模块
///
/// 包含 parse → sema → HIR → CFG → SSA → MIR 全流程。
/// 用于并行仿真场景：每个输入文件编译为独立的 MIR 模块。
pub fn compile_to_mir(ctx: CompileCtx) -> Result<MIRModule, String> {
    let result = run(ctx)?;

    let pool = result.hir_pool;
    let reader = pool.view();
    let mut scanner = MIRScanner::new(&reader);
    let (_hierarchy, cfg_infos) = scanner.scan();

    let mut module = MIRModule::new();

    if cfg_infos.is_empty() {
        return Ok(module);
    }

    let (reader, mut processes) = pool.split();

    for proc in processes.iter_mut() {
        let ci = match cfg_infos
            .iter()
            .position(|c| c.process_node == proc.process_node_id)
        {
            Some(c) => c,
            None => continue,
        };
        let cfg_info = &cfg_infos[ci];
        let mut opt_pool = OptPool::new(&reader, proc);

        let preds_map = cfg_info.preds_map();
        let get_nodes = |bid: BlockId| -> Option<Vec<NodeId>> {
            cfg_info.get_block(bid).map(|b| b.all_node_ids())
        };
        let mut ssa_builder = SSABuilder::new(
            &mut opt_pool,
            get_nodes,
            cfg_info.block_count(),
            preds_map,
        );
        let ssa_info = ssa_builder.build_ssa();

        let mut builder = MIRBuilder::new();
        let proc_name = SymbolId(cfg_info.process_node.0);
        let func = builder.build_from_cfg(
            &opt_pool,
            cfg_info,
            Some(&ssa_info),
            proc_name,
        );
        module.add_function(func);
    }

    Ok(module)
}
