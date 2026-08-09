//! VHIR 测试入口（测试用，非稳定公开 API）
//!
//! 提供内存源 parse→sema→vhir 流水线，返回 IRPool + TypePool + StringPool，
//! 便于集成测试遍历 Sea of Nodes 并断言结构。
//!
//! 与 `sema_check` 的区别：
//! - 在 sema 之后继续构建 VHIR，返回 IRPool 而非注解池
//! - AST arena 在 vhir 构建完成后释放

use crate::ast::node::AstNode;
use crate::base::{DroplessArena, SourceDb, StringPool, SymbolPool, TypePool};
use crate::lex::LexToken;
use crate::parser::Parser;
use crate::parser::error::ParserErrorCollector;
use crate::sema::{SemaContext, SemaErrorCollector, SemaVisitor};
use crate::vhir::{IRPool, NodeId, VHIRBuilder};
use std::path::PathBuf;

/// VHIR 测试输出：IRPool + 顶层模块 + 类型/字符串池。
pub struct VhirTestOutput {
    pub vhir_pool: IRPool,
    pub module_ids: Vec<NodeId>,
    pub types: TypePool,
    pub strings: StringPool,
    parse_errors: Vec<ParserError>,
    sema_errors: Vec<SemaError>,
}

impl VhirTestOutput {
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
        self.vhir_pool.iter().find(|(_, node)| p(&node.kind)).map(|(id, _)| id)
    }

    /// 收集符合 kind 谓词的所有节点
    pub fn find_all(&self, p: impl Fn(&IRKind) -> bool) -> Vec<NodeId> {
        self.vhir_pool
            .iter()
            .filter(|(_, node)| p(&node.kind))
            .map(|(id, _)| id)
            .collect()
    }
}

// 重导出 parser/sema 错误类型
use crate::parser::error::ParserError;
use crate::sema::error::SemaError;
use crate::vhir::IRKind;

/// 内存源跑 parse→sema→vhir，返回结构化结果。
///
/// 测试专用，非稳定公开 API。
pub fn vhir_check(src: &str) -> VhirTestOutput {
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

    // Phase 3: vhir
    let mut vhir_pool = IRPool::new();
    let module_ids = {
        let mut builder = VHIRBuilder::new(&mut vhir_pool, &sema_ctx);
        let ids = builder.build_all(&units);
        ids
    };

    // Phase 4: release AST + sema
    drop(sema_ctx);
    drop(symbols);
    drop(units);
    drop(arena);

    VhirTestOutput {
        vhir_pool,
        module_ids,
        types,
        strings,
        parse_errors: parse_errors.into_errors(),
        sema_errors,
    }
}
