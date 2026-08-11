//! Sema 测试入口（测试/诊断用，非稳定公开 API）
//!
//! 提供内存源 parse→sema 流水线，drain 出结构化错误和注解池，
//! 便于集成测试断言 sema 结果。不进 hir/drop 阶段。
//!
//! 与 `pipeline::run` 的区别：
//! - 接受内存源 `&str`，不落盘
//! - 不进 hir 构建，不释放 AST
//! - 返回 `SemaTestOutput`（含错误 + 注解池），而非 `PipelineResult`
//! - 生产入口 `run` 保持不变，测试走独立入口

use crate::ast::node::AstNode;
use crate::base::{DroplessArena, SourceDb, StringPool, SymbolPool, TypePool};
use crate::lex::LexToken;
use crate::parser::Parser;
use crate::parser::error::ParserErrorCollector;
use crate::sema::error::{SemaError, SemaErrorKind};
use crate::sema::{SemaContext, SemaErrorCollector, SemaVisitor};
use rustc_hash::FxHashMap;
use std::path::PathBuf;

use crate::base::{SymbolId, SyntaxId, TypeId};

/// Sema 测试输出：结构化错误 + 注解池
///
/// 字段私有，通过方法访问，避免把 `FxHashMap` 泄漏成公开类型。
pub struct SemaTestOutput {
    parse_errors: Vec<ParserError>,
    sema_errors: Vec<SemaError>,
    types: TypePool,
    #[allow(dead_code)]
    strings: StringPool,
    syntax_to_type: FxHashMap<SyntaxId, TypeId>,
    symbol_to_def_syntax: FxHashMap<SymbolId, SyntaxId>,
    #[allow(dead_code)]
    references: FxHashMap<SyntaxId, Vec<SyntaxId>>,
}

impl SemaTestOutput {
    /// parse + sema 全无错
    pub fn ok(&self) -> bool {
        self.parse_errors.is_empty() && self.sema_errors.is_empty()
    }

    pub fn parse_errors(&self) -> &[ParserError] {
        &self.parse_errors
    }

    pub fn sema_errors(&self) -> &[SemaError] {
        &self.sema_errors
    }

    /// 是否存在满足谓词的 sema 错误
    pub fn has_sema_error(&self, p: impl Fn(&SemaErrorKind) -> bool) -> bool {
        self.sema_errors.iter().any(|e| p(&e.kind))
    }

    /// 便捷：是否有 UndeclaredIdent 错误
    pub fn has_undeclared(&self) -> bool {
        self.has_sema_error(|k| {
            matches!(k, SemaErrorKind::UndeclaredIdent { .. })
        })
    }

    /// 便捷：是否有 NotSynthesizable 错误
    pub fn has_not_synthesizable(&self) -> bool {
        self.has_sema_error(|k| {
            matches!(k, SemaErrorKind::NotSynthesizable { .. })
        })
    }

    /// 获取所有 NotSynthesizable 错误的 construct 名称
    pub fn not_synthesizable_constructs(&self) -> Vec<String> {
        self.sema_errors
            .iter()
            .filter_map(|e| {
                if let SemaErrorKind::NotSynthesizable { construct, .. } =
                    &e.kind
                {
                    Some(construct.clone())
                } else {
                    None
                }
            })
            .collect()
    }

    /// 已解析类型的节点数（syntax_to_type 表大小）
    pub fn num_types_resolved(&self) -> usize {
        self.syntax_to_type.len()
    }

    /// 已声明符号数（symbol_to_def_syntax 表大小）
    pub fn num_symbols(&self) -> usize {
        self.symbol_to_def_syntax.len()
    }

    /// 类型池引用（用于断言内置类型等）
    pub fn type_pool(&self) -> &TypePool {
        &self.types
    }
}

// ParserError 重导出，便于测试用 `hdlsim::driver::sema_check::ParserError`
pub use crate::parser::error::ParserError;

/// 内存源跑 parse→sema，返回结构化结果（不进 hir/drop）。
///
/// 测试/诊断用，非稳定公开 API。
pub fn sema_check(src: &str) -> SemaTestOutput {
    let mut db = SourceDb::new();
    let file_id = db.add_memory_file(PathBuf::from("test.sv"), src.to_string());

    // 局部持有的 arena / pools（同 pipeline.rs 模式）
    let arena = DroplessArena::new();
    let mut strings = StringPool::new();
    let mut types = TypePool::new();
    let mut symbols = SymbolPool::new(&mut strings);

    // ================================================================
    // Phase 1: parse
    // ================================================================
    let (units, parse_errors): (Vec<AstNode>, ParserErrorCollector) = {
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

    // drain 注解池（take 避免 &mut 冲突）
    let sema_errors: Vec<SemaError> =
        std::mem::replace(&mut sema_ctx.errors, SemaErrorCollector::new())
            .into_errors();
    let syntax_to_type = std::mem::take(&mut sema_ctx.syntax_to_type);
    let symbol_to_def_syntax =
        std::mem::take(&mut sema_ctx.symbol_to_def_syntax);
    let references = std::mem::take(&mut sema_ctx.references);

    // 释放 sema_ctx（解除 &mut types）→ symbols（解除 &mut strings）
    // → units / arena（AST 内存池释放）
    drop(sema_ctx);
    drop(symbols);
    drop(units);
    drop(arena);

    SemaTestOutput {
        parse_errors: parse_errors.into_errors(),
        sema_errors,
        types,
        strings,
        syntax_to_type,
        symbol_to_def_syntax,
        references,
    }
}

/// 综合模式下的 sema 检查（parse→sema，启用不可综合语句报错）。
///
/// 与 `sema_check` 的区别：sema visitor 设置为 synthesis_mode=true。
pub fn sema_check_synth(src: &str) -> SemaTestOutput {
    let mut db = SourceDb::new();
    let file_id = db.add_memory_file(PathBuf::from("test.sv"), src.to_string());

    let arena = DroplessArena::new();
    let mut strings = StringPool::new();
    let mut types = TypePool::new();
    let mut symbols = SymbolPool::new(&mut strings);

    let (units, parse_errors): (Vec<AstNode>, ParserErrorCollector) = {
        let lt = LexToken::new(&db, file_id, &mut symbols);
        let mut parser = Parser::new(lt, &arena);
        let units = parser.parse();
        let errors = parser.take_errors();
        (units, errors)
    };

    let mut sema_ctx = SemaContext::new(&mut types);
    {
        let mut visitor =
            SemaVisitor::new(&mut sema_ctx).with_synthesis_mode(true);
        visitor.visit_ast(&units);
    }

    let sema_errors: Vec<SemaError> =
        std::mem::replace(&mut sema_ctx.errors, SemaErrorCollector::new())
            .into_errors();
    let syntax_to_type = std::mem::take(&mut sema_ctx.syntax_to_type);
    let symbol_to_def_syntax =
        std::mem::take(&mut sema_ctx.symbol_to_def_syntax);
    let references = std::mem::take(&mut sema_ctx.references);

    drop(sema_ctx);
    drop(symbols);
    drop(units);
    drop(arena);

    SemaTestOutput {
        parse_errors: parse_errors.into_errors(),
        sema_errors,
        types,
        strings,
        syntax_to_type,
        symbol_to_def_syntax,
        references,
    }
}
