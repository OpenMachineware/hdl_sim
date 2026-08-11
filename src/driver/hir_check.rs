//! HIR 测试入口（测试用，非稳定公开 API）
//!
//! 提供内存源 parse→sema→hir 流水线，返回 HIRPool + TypePool + StringPool，
//! 便于集成测试遍历 Sea of Nodes 并断言结构。
//!
//! 与 `sema_check` 的区别：
//! - 在 sema 之后继续构建 HIR，返回 HIRPool 而非注解池
//! - AST arena 在 hir 构建完成后释放

use crate::ast::node::AstNode;
use crate::base::{DroplessArena, SourceDb, StringPool, SymbolPool, TypePool};
use crate::hir::{HIRBuilder, HIRPool, NodeId};
use crate::lex::LexToken;
use crate::parser::Parser;
use crate::parser::error::ParserErrorCollector;
use crate::sema::{SemaContext, SemaErrorCollector, SemaVisitor};
use std::path::PathBuf;

/// HIR 测试输出：HIRPool + 顶层模块 + 类型/字符串池。
pub struct HirTestOutput {
    pub hir_pool: HIRPool,
    pub module_ids: Vec<NodeId>,
    pub types: TypePool,
    pub strings: StringPool,
    parse_errors: Vec<ParserError>,
    sema_errors: Vec<SemaError>,
}

impl HirTestOutput {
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

    /// 查找符合 kind 谓词的第一个节点
    pub fn find(&self, p: impl Fn(&IRKind) -> bool) -> Option<NodeId> {
        self.hir_pool.iter().find(|(_, node)| p(&node.kind)).map(|(id, _)| id)
    }

    /// 收集符合 kind 谓词的所有节点
    pub fn find_all(&self, p: impl Fn(&IRKind) -> bool) -> Vec<NodeId> {
        self.hir_pool
            .iter()
            .filter(|(_, node)| p(&node.kind))
            .map(|(id, _)| id)
            .collect()
    }
}

// 重导出 parser/sema 错误类型
use crate::hir::IRKind;
use crate::parser::error::ParserError;
use crate::sema::error::SemaError;

/// 内存源跑 parse→sema→hir，返回结构化结果。
///
/// 测试专用，非稳定公开 API。
pub fn hir_check(src: &str) -> HirTestOutput {
    let mut db = SourceDb::new();
    let file_id = db.add_memory_file(PathBuf::from("test.sv"), src.to_string());

    let arena = DroplessArena::new();
    let mut strings = StringPool::new();
    let mut types = TypePool::new();
    let mut symbols = SymbolPool::new(&mut strings);

    // Phase 1: parse
    let (units, parse_errors): (Vec<AstNode>, ParserErrorCollector) = {
        let lt = LexToken::new(&db, file_id, &mut symbols);
        let mut parser = Parser::new(lt, &arena);
        let units = parser.parse();
        let errors = parser.take_errors();
        (units, errors)
    };

    // Phase 2: sema
    let mut sema_ctx = SemaContext::new(&mut types);
    {
        let mut visitor = SemaVisitor::new(&mut sema_ctx);
        visitor.visit_ast(&units);
    }

    let sema_errors: Vec<SemaError> =
        std::mem::replace(&mut sema_ctx.errors, SemaErrorCollector::new())
            .into_errors();

    // Phase 3: hir
    let mut hir_pool = HIRPool::new();
    let module_ids = {
        let mut builder = HIRBuilder::new(&mut hir_pool, &sema_ctx);
        let ids = builder.build_all(&units);
        ids
    };

    // Phase 4: release AST + sema
    drop(sema_ctx);
    drop(symbols);
    drop(units);
    drop(arena);

    HirTestOutput {
        hir_pool,
        module_ids,
        types,
        strings,
        parse_errors: parse_errors.into_errors(),
        sema_errors,
    }
}
