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

//! Pipeline - parse → sema → hir → drop(AST)
//!
//! Key order: parse -> sema -> hir -> drop.
//! The AST cannot be dropped immediately after sema (the builder
//! walks the AST); it must wait until HIR construction finishes.
//!
//! Memory model:
//! - arena / strings / symbols / types are local variables that are
//!   moved into an `Arc<GlobalContext>` after HIR construction.
//! - symbols borrows strings (SymbolPool<'a>), so symbols must be
//!   dropped before strings can be moved.
//! - sema_ctx borrows types, so sema_ctx must be dropped before
//!   types can be moved.
//! - Error path: drop sema_ctx + symbols first, then emit diagnostics
//!   with DiagnosticEmitter.

use std::sync::Arc;

use crate::ast::node::AstNode;
use crate::base::global::GlobalContext;
use crate::base::{DroplessArena, StringPool, SymbolId, SymbolPool, TypePool};
use crate::display::DiagnosticEmitter;
use crate::driver::context::{CompileConfig, CompileCtx, OptLevel};
use crate::hir::scanner::ModuleHierarchy;
use crate::hir::{
    HIRBuilder, HIRPool, IRKind, NodeId, OptPool, PoolReader, ProcessSubPool,
};
use crate::lex::LexToken;
use crate::mir::builder::MIRBuilder;
use crate::mir::inst::{BlockId, MIRFunction, MIRModule};
use crate::mir::pool::MIRPool;
use crate::mir::scanner::{CFGInfo, MIRScanner};
use crate::mir::ssa::SSABuilder;
use crate::parser::Parser;
use crate::parser::error::ParserErrorCollector;
use crate::sema::{SemaContext, SemaErrorCollector, SemaVisitor};
use rayon::prelude::*;

/// Pipeline output: HIRPool + shared context.
///
/// `ctx` contains the StringPool / TypePool / SourceDb and is shared
/// read-only by the MIR / LIR layers as an `Arc<GlobalContext>`.
pub struct PipelineResult {
    pub hir_pool: HIRPool,
    pub module_ids: Vec<NodeId>,
    pub ctx: Arc<GlobalContext>,
}

/// Run the full compilation pipeline.
pub fn run(ctx: CompileCtx) -> Result<PipelineResult, String> {
    let CompileCtx { config, mut db } = ctx;

    if let Some(threads) = config.parallel_threads {
        if threads > 0 {
            rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build_global()
                .map_err(|e| format!("failed to create thread pool: {}", e))?;
        }
    }

    let file_id = db.add_disk_file(&config.input_path).map_err(|e| {
        format!("failed to read entry file {:?}: {}", config.input_path, e)
    })?;

    // ----- local pools -----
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
        (units, errors)
    };

    // ================================================================
    // Phase 2: sema
    // ================================================================
    let mut sema_ctx = SemaContext::new(&mut types);
    {
        let mut visitor = SemaVisitor::new(&mut sema_ctx)
            .with_synthesis_mode(config.synthesis_mode);
        visitor.visit_ast(&units);
    }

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
    // Phase 3: hir (build Sea of Nodes, HIRPool needs no ctx)
    // ================================================================
    let mut hir_pool = HIRPool::new();
    let module_ids = {
        let mut builder = HIRBuilder::new(&mut hir_pool, &sema_ctx);
        builder.build_all(&units)
    };

    // ================================================================
    // Phase 4: CFG + SSA (conditional execution)
    // ================================================================
    if config.opt_level != OptLevel::None {
        hir_pool = run_cfg_ssa_passes(hir_pool, &config);
    }

    // ================================================================
    // Phase 5: release AST + sema + symbols
    // ================================================================
    // Snapshot the symbol table before dropping the pool: runtime
    // consumers (interpreter, VCD writer) resolve SymbolId → name via
    // the GlobalContext.
    let mut symbol_names = vec![None; symbols.num_symbols()];
    for (sym, data) in symbols.iter_with_ids() {
        symbol_names[sym.0 as usize] = Some(data.name_id);
    }
    drop(sema_ctx);
    drop(symbols);
    drop(units);
    drop(arena);

    // strings / types / db no longer have borrows, build GlobalContext
    let mut gctx = GlobalContext::new(strings, types, db);
    gctx.set_symbol_names(symbol_names);
    let gctx = Arc::new(gctx);

    Ok(PipelineResult { hir_pool, module_ids, ctx: gctx })
}

pub fn run_with_config(
    config: CompileConfig,
) -> Result<PipelineResult, String> {
    run(CompileCtx::with_config(config))
}

/// Run the CFG + SSA pipeline.
pub fn run_cfg_ssa_passes(pool: HIRPool, _config: &CompileConfig) -> HIRPool {
    if pool.is_empty() {
        return pool;
    }

    let (reader, mut processes) = pool.split();
    if processes.is_empty() {
        return HIRPool::merge(reader, processes);
    }

    let mut scanner = MIRScanner::new(&reader);
    let (_hierarchy, cfg_infos) = scanner.scan();
    if cfg_infos.is_empty() {
        return HIRPool::merge(reader, processes);
    }

    let mut proc_to_cfg: Vec<Option<usize>> = vec![None; processes.len()];
    for (ci, cfg) in cfg_infos.iter().enumerate() {
        for (pi, proc) in processes.iter().enumerate() {
            if proc.process_node_id == cfg.process_node {
                proc_to_cfg[pi] = Some(ci);
                break;
            }
        }
    }

    processes.par_iter_mut().enumerate().for_each(|(pi, proc)| {
        let ci = match proc_to_cfg[pi] {
            Some(c) => c,
            None => return,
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
        let _ssa_info = ssa_builder.build_ssa();
    });

    HIRPool::merge(reader, processes)
}

/// Build MIR functions from all processes in parallel.
///
/// Each process is lowered independently (SSA construction + CFG→MIR
/// lowering), so processes are processed on separate threads. The
/// returned functions are ordered to match the original process order
/// so that `MIRModule::add_function` keeps stable indices.
pub fn build_mir_functions(
    reader: &PoolReader,
    processes: &mut [ProcessSubPool],
    cfg_infos: &[CFGInfo],
    ctx: Arc<GlobalContext>,
) -> Vec<MIRFunction> {
    let mut funcs: Vec<(usize, MIRFunction)> = processes
        .par_iter_mut()
        .enumerate()
        .filter_map(|(pi, proc)| {
            let ci = cfg_infos
                .iter()
                .position(|c| c.process_node == proc.process_node_id)?;
            let cfg_info = &cfg_infos[ci];
            let mut opt_pool = OptPool::new(reader, proc);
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
            builder.set_ctx(ctx.clone());
            let proc_name = SymbolId(cfg_info.process_node.0 as u32);
            let func = builder.build_from_cfg(
                &opt_pool,
                cfg_info,
                Some(&ssa_info),
                proc_name,
            );
            Some((pi, func))
        })
        .collect();
    funcs.sort_by_key(|(pi, _)| *pi);
    funcs.into_iter().map(|(_, f)| f).collect()
}

/// Full compilation: source -> MIRPool
pub fn compile_to_mir(ctx: CompileCtx) -> Result<MIRPool, String> {
    let result = run(ctx)?;

    let gctx = result.ctx;
    let pool = result.hir_pool;
    let reader = pool.view();
    let mut scanner = MIRScanner::new(&reader);
    let (hierarchy, cfg_infos) = scanner.scan();

    let mut module = MIRModule::new();
    // Collect signal initializers (e.g. `logic a = 8'h0f`) so the simulator
    // can seed them before the first convergence round.
    collect_signal_inits(&reader, &hierarchy, &mut module);

    if cfg_infos.is_empty() {
        return Ok(MIRPool::new(module, gctx));
    }

    let (reader, mut processes) = pool.split();
    for func in
        build_mir_functions(&reader, &mut processes, &cfg_infos, gctx.clone())
    {
        module.add_function(func);
    }

    Ok(MIRPool::new(module, gctx))
}

/// Walk every signal declaration and lower constant initializers into
/// `MIRModule::init`. Non-constant initializers are left uninitialized (x)
/// for now.
fn collect_signal_inits(
    reader: &PoolReader,
    hierarchy: &ModuleHierarchy,
    module: &mut MIRModule,
) {
    for signal_infos in hierarchy.signals.values() {
        for info in signal_infos {
            let (name, init_node) = match reader.kind(info.node) {
                IRKind::Signal { init: Some(init_node), name, .. } => {
                    (*name, *init_node)
                }
                _ => continue,
            };
            let init = match reader.kind(init_node) {
                IRKind::Const { value, .. } => {
                    crate::mir::builder::const_to_fourstate(value.clone())
                }
                _ => continue,
            };
            module.init.push((name, init));
        }
    }
}
