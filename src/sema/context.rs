//! Sema 上下文

use crate::base::type_pool::TypePool;
use crate::base::{Span, SymbolId, SyntaxId};
use crate::sema::error::{SemaError, SemaErrorCollector, SemaErrorKind};
use rustc_hash::FxHashMap;

/// Sema 阶段上下文
///
/// 持有所有跨 Visitor 遍历需要持久化的语义信息。
/// Visitor 遍历 AST 时填充这些映射表，遍历结束后 VHIR Builder
/// 通过 syntax_id 查询这些信息，构建 IRNode。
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
    /// VHIR Builder 直接把这个表转成 IRNode 的 edges
    pub references: FxHashMap<SyntaxId, Vec<SyntaxId>>,

    /// Typedef / named type 名字 → 解析后的 TypeId。
    ///
    /// 类型解析阶段（resolve_named）用表查找用户定义类型。
    /// visitor 在 visit_decl 的 Typedef/StructDef/UnionDef/EnumDef
    /// 解析完后把 (name, TypeId) 注册进来。
    /// typedef 名称本身也应通过 visitor declare_symbol 登记到作用域栈做
    /// 未声明检查，但类型查找走的是这里（因为 scope 栈存的是 symbol
    /// 定义信息，resolve_type 需要在 TypeResolver 中查表，走 SemaContext）。
    pub typedefs: FxHashMap<SymbolId, crate::base::type_pool::TypeId>,

    /// 顶层设计单元（module / interface / program / package）名字 → 定义点。
    ///
    /// 用于 `模块重复定义检查`。visitor 在处理 Design Unit 声明前，先查询
    /// 该表；若命中则 emit ModuleAlreadyDefined 错误并跳过该单元的遍历。
    pub defined_design_units: FxHashMap<SymbolId, SyntaxId>,

    /// LocalParam / Parameter 常量名 → 求值结果。
    ///
    /// 用于 `常量折叠`：resolver 的 eval_constant_expression 在遇到
    /// Identifier 时查此表，将符号引用直接替换为其常量值，以便进一步
    /// 推导逻辑向量宽度、generate 条件等。
    pub const_values: FxHashMap<SymbolId, u64>,

    /// 模块名 → 端口列表（端口名 + 方向）。
    ///
    /// 模块定义时填充，模块实例化时用于验证端口连接。
    pub module_ports: FxHashMap<SymbolId, Vec<SymbolId>>,
}

impl<'a> SemaContext<'a> {
    pub fn new(type_pool: &'a mut TypePool) -> Self {
        SemaContext {
            type_pool,
            current_module: None,
            errors: SemaErrorCollector::new(),
            syntax_to_type: FxHashMap::default(),
            syntax_to_def_symbol: FxHashMap::default(),
            symbol_to_def_syntax: FxHashMap::default(),
            references: FxHashMap::default(),
            typedefs: FxHashMap::default(),
            defined_design_units: FxHashMap::default(),
            const_values: FxHashMap::default(),
            module_ports: FxHashMap::default(),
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

    /// 注册一个 typedef/struct/enum/union 名字到 TypeId 的映射。
    /// 后续 resolve_named 用它做名字解析。
    pub fn register_typedef_name(
        &mut self,
        name: SymbolId,
        ty: crate::base::type_pool::TypeId,
    ) {
        self.typedefs.insert(name, ty);
    }

    /// 按名字解析 typedef/struct/enum/union 定义出的类型。
    /// 返回 None 表示名字未定义（调用方决定是否报 TypeNotFound）。
    pub fn resolve_typedef_name(
        &self,
        name: SymbolId,
    ) -> Option<crate::base::type_pool::TypeId> {
        self.typedefs.get(&name).copied()
    }

    /// 尝试注册一个设计单元（module / interface / program / package）的名字。
    /// 若同名单元已注册 → 返回 Err(SyntaxId) 指向原定义位置，调用方应报
    /// ModuleAlreadyDefined；否则返回 Ok(()) 并登记。
    pub fn try_register_design_unit(
        &mut self,
        name: SymbolId,
        new_def_syntax: SyntaxId,
    ) -> Result<(), SyntaxId> {
        if let Some(&prev) = self.defined_design_units.get(&name) {
            return Err(prev);
        }
        self.defined_design_units.insert(name, new_def_syntax);
        Ok(())
    }

    /// 尝试注册一个 localparam/parameter 名字 → 常量值的映射。
    /// 若 name 已存在（重复声明），返回 false，调用方走 SymbolAlreadyDefined。
    pub fn try_register_const_value(
        &mut self,
        name: SymbolId,
        value: u64,
    ) -> bool {
        if self.const_values.contains_key(&name) {
            return false;
        }
        self.const_values.insert(name, value);
        true
    }

    /// 查询已登记的 localparam/parameter 常量值。
    pub fn resolve_const_value(&self, name: SymbolId) -> Option<u64> {
        self.const_values.get(&name).copied()
    }
}
