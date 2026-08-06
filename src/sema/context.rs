//! Sema 上下文

use crate::base::type_pool::TypePool;
use crate::base::{Span, SymbolId, SyntaxId};
use crate::sema::error::{SemaError, SemaErrorCollector, SemaErrorKind};
use rustc_hash::FxHashMap;

/// Sema 阶段上下文
///
/// 持有所有跨 Visitor 遍历需要持久化的语义信息。
/// Visitor 遍历 AST 时填充这些映射表，遍历结束后 VHIR Builder
/// 通过 syntax_id 查询这些信息，构建 VHIRNode。
///
/// 生命周期说明：
/// - `'a` 仅为 `type_pool: &'a mut TypePool` 的借用。TypePool 是 owning
///   结构（无内部生命周期），因此 `'a` 不与 AST arena / StringPool 绑定，
///   可在 `drop(sema_ctx)` 后立即结束，pipeline 即可 move 出 types。
/// - 早期版本曾在此持有 `&'a mut SymbolPool<'a>` / `&'a DroplessArena` /
///   `&'a SourceDb`，但 sema 从不访问它们（visitor 维护自己的作用域栈，
///   resolver 只用 type_pool）。这些死字段会把 `'a` 与 StringPool 的借用
///   统一，锁到函数末尾，导致 pipeline 无法释放 symbols/strings。现已移除。
pub struct SemaContext<'a> {
    /// 类型池（resolver 唯一写入目标）
    pub type_pool: &'a mut TypePool,
    /// 当前模块名称
    pub current_module: Option<SymbolId>,
    /// 错误收集器
    pub errors: SemaErrorCollector,

    // ===== 以下为重构新增：syntax_id → 语义信息映射 =====
    /// AST 语法节点 → 解析后的类型
    /// Visitor 解析完类型后填入，VHIR Builder 消费
    pub syntax_to_type: FxHashMap<SyntaxId, crate::base::type_pool::TypeId>,

    /// AST 语法节点 → 该节点定义的符号名
    /// 用于 VHIR 构建时知道"这个节点定义了谁"
    pub syntax_to_def_symbol: FxHashMap<SyntaxId, SymbolId>,

    /// 符号名 → 定义该符号的 AST 语法节点
    /// 用于 VHIR 构建时知道"这个符号定义在哪"
    pub symbol_to_def_syntax: FxHashMap<SymbolId, SyntaxId>,

    /// 引用边：使用位置的 syntax_id → 定义位置的 syntax_id 列表
    /// VHIR Builder 直接把这个表转成 VHIRNode 的 edges
    pub references: FxHashMap<SyntaxId, Vec<SyntaxId>>,
}

impl<'a> SemaContext<'a> {
    pub fn new(type_pool: &'a mut TypePool) -> Self {
        SemaContext {
            type_pool,
            current_module: None,
            errors: SemaErrorCollector::new(),
            // 新增字段初始化
            syntax_to_type: FxHashMap::default(),
            syntax_to_def_symbol: FxHashMap::default(),
            symbol_to_def_syntax: FxHashMap::default(),
            references: FxHashMap::default(),
        }
    }

    /// 记录一个错误（带 syntax_id）
    pub fn emit_error(
        &mut self,
        syntax_id: SyntaxId,
        span: Span,
        kind: SemaErrorKind,
    ) {
        let err = SemaError::new(syntax_id, kind, span);
        self.errors.push(err);
    }

    /// 记录一个带上下文的错误（带 syntax_id）
    pub fn emit_error_with_context(
        &mut self,
        syntax_id: SyntaxId,
        span: Span,
        kind: SemaErrorKind,
        context: impl FnOnce(SemaError) -> SemaError,
    ) {
        let err = context(SemaError::new(syntax_id, kind, span));
        self.errors.push(err);
    }

    // ========================================================================
    // 便捷查询接口（供 VHIR Builder 使用）
    // ========================================================================

    /// 查询某个 AST 语法节点的类型
    pub fn type_of(
        &self,
        syntax_id: SyntaxId,
    ) -> Option<crate::base::type_pool::TypeId> {
        self.syntax_to_type.get(&syntax_id).copied()
    }

    /// 查询某个符号的定义位置（syntax_id）
    pub fn def_syntax_of(&self, name: SymbolId) -> Option<SyntaxId> {
        self.symbol_to_def_syntax.get(&name).copied()
    }

    /// 查询某个使用位置引用的所有定义节点
    pub fn references_of(
        &self,
        use_syntax_id: SyntaxId,
    ) -> Option<&[SyntaxId]> {
        self.references.get(&use_syntax_id).map(|v| v.as_slice())
    }
}
