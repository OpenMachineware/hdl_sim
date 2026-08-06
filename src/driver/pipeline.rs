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
use crate::driver::context::{CompileConfig, CompileCtx};
use crate::lex::LexToken;
use crate::parser::Parser;
use crate::parser::error::ParserErrorCollector;
use crate::sema::{SemaContext, SemaErrorCollector, SemaVisitor};
use crate::vhir::{NodeId, VHIRBuilder, VHIRPool};

/// Pipeline 产物：owned 的 IR 内存池 + 顶层模块节点 ID。
///
/// AST arena 已释放；VHIRPool 及后续 IR 常驻此结构。
/// StringPool / TypePool 由 VHIR 引用（ConstValue::String / TypeId），必须一起存活。
pub struct PipelineResult {
    /// VHIR 节点池（Sea of Nodes）
    pub vhir_pool: VHIRPool,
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
    let mut vhir_pool = VHIRPool::new();
    let module_ids = {
        let mut builder = VHIRBuilder::new(&mut vhir_pool, &sema_ctx);
        let ids = builder.build_all(&units);
        // builder drop，释放对 vhir_pool / sema_ctx 的借用
        ids
    };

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
