//! Sema 上下文

use crate::base::type_pool::TypePool;
use crate::base::{DroplessArena, FileRepo, Span, SymbolId, SymbolPool};
use crate::sema::error::{SemaError, SemaErrorCollector, SemaErrorKind};

/// Sema 阶段上下文
pub struct SemaContext<'a> {
    /// 类型池
    pub type_pool: &'a mut TypePool<'a>,
    /// 符号池
    pub symbol_pool: &'a mut SymbolPool<'a>,
    /// Arena（用于 AST，Sema 阶段不分配新节点）
    pub arena: &'a DroplessArena,
    /// 文件仓库
    pub file_repo: &'a FileRepo,
    /// 当前模块名称
    pub current_module: Option<SymbolId>,
    /// 错误收集器
    pub errors: SemaErrorCollector,
}

impl<'a> SemaContext<'a> {
    pub fn new(
        type_pool: &'a mut TypePool<'a>,
        symbol_pool: &'a mut SymbolPool<'a>,
        arena: &'a DroplessArena,
        file_repo: &'a FileRepo,
    ) -> Self {
        SemaContext {
            type_pool,
            symbol_pool,
            arena,
            file_repo,
            current_module: None,
            errors: SemaErrorCollector::new(),
        }
    }

    /// 记录一个错误
    pub fn emit_error(&mut self, span: Span, kind: SemaErrorKind) {
        let err = SemaError::new(kind, span);
        self.errors.push(err);
    }

    /// 记录一个带上下文的错误
    pub fn emit_error_with_context(
        &mut self,
        span: Span,
        kind: SemaErrorKind,
        context: impl FnOnce(SemaError) -> SemaError,
    ) {
        let err = context(SemaError::new(kind, span));
        self.errors.push(err);
    }
}
