use crate::string_pool::{StringId, StringPool};
use crate::type_pool::TypeId;
use rustc_hash::FxHashMap;
use std::fmt;

// ============================================================================
// SymbolId
// ============================================================================

/// 符号 ID - 全局唯一标识符
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SymbolId(pub u32);

impl SymbolId {
    pub const INVALID: Self = SymbolId(u32::MAX);

    pub fn is_valid(&self) -> bool {
        self.0 != u32::MAX
    }
}

impl fmt::Display for SymbolId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "sym_{}", self.0)
    }
}

// ============================================================================
// SymbolKind - 符号的种类
// ============================================================================

/// 符号的种类（编译早期使用）
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolKind {
    Unknown,
    Variable,
    Parameter,
    Type,
    TypeParam,
    Function,
    Task,
    Module,
    Interface,
    Modport,
    Constant,
    Macro,
    Lifetime,
    Class,
    Port,
    Label,
}

#[derive(Debug)]
pub enum SymbolError {
    Redefinition,
    NotFound,
}

// ============================================================================
// SymbolData - 符号的元数据
// ============================================================================

/// 符号元数据（轻量级，仅包含基本信息）
#[derive(Debug, Clone, Copy)]
pub struct SymbolData {
    pub name_id: StringId,
    pub kind: SymbolKind,
    pub resolved: bool,
    pub type_id: Option<TypeId>,
}

impl SymbolData {
    pub fn new(name_id: StringId, kind: SymbolKind) -> Self {
        SymbolData { name_id, kind, resolved: false, type_id: None }
    }

    pub fn unknown(name_id: StringId) -> Self {
        SymbolData::new(name_id, SymbolKind::Unknown)
    }
}

// ============================================================================
// SymbolPool
// ============================================================================

/// 符号池
///
/// 特性：
/// 1. 符号驻留：相同名称的符号共享 ID
/// 2. 作用域支持：嵌套作用域
/// 3. 快速查找：通过名称或 ID 查找
/// 4. 符号遍历：支持遍历当前作用域所有符号
/// 5. 与 StringPool 集成
pub struct SymbolPool<'a> {
    /// 字符串池（用于获取符号名称）
    strings: &'a mut StringPool<'a>,

    /// 从符号 ID 到数据的映射
    symbols: Vec<SymbolData>,

    /// 从名称到符号 ID 的映射（用于快速查找）
    name_to_id: FxHashMap<StringId, SymbolId>,

    /// 作用域栈（每个作用域包含符号 ID 列表）
    scopes: Vec<Vec<SymbolId>>,

    /// 当前作用域中符号名称到 ID 的映射（用于快速检测重复）
    scope_names: FxHashMap<StringId, SymbolId>,
}

impl<'a> SymbolPool<'a> {
    /// 创建新的符号池
    pub fn new(strings: &'a mut StringPool<'a>) -> Self {
        SymbolPool {
            strings,
            symbols: Vec::with_capacity(1024),
            name_to_id: FxHashMap::default(),
            scopes: vec![Vec::with_capacity(256)], // 全局作用域
            scope_names: FxHashMap::default(),
        }
    }

    // ========================================================================
    // 符号创建
    // ========================================================================

    /// 创建新符号（在当前作用域）
    pub fn create_symbol(&mut self, name: &str, kind: SymbolKind) -> SymbolId {
        let name_id = self.strings.intern(name);
        self.create_symbol_with_id(name_id, kind)
    }

    /// 使用已有的 StringId 创建符号
    pub fn create_symbol_with_id(
        &mut self,
        name_id: StringId,
        kind: SymbolKind,
    ) -> SymbolId {
        // 检查当前作用域是否已存在同名符号
        if let Some(&existing) = self.scope_names.get(&name_id) {
            // 这里可以报告重复符号错误，但先返回已存在的
            return existing;
        }

        let id = SymbolId(self.symbols.len() as u32);
        let data = SymbolData::new(name_id, kind);

        self.symbols.push(data);
        self.name_to_id.insert(name_id, id);

        // 添加到当前作用域
        if let Some(scope) = self.scopes.last_mut() {
            scope.push(id);
            // 重要：同步更新 scope_names
            self.scope_names.insert(name_id, id);
        }

        id
    }

    /// 创建未确定类型的符号
    pub fn create_unknown_symbol(&mut self, name: &str) -> SymbolId {
        self.create_symbol(name, SymbolKind::Unknown)
    }

    /// 字符串驻留：如果字符串已存在则返回已有SymbolId，否则创建新符号
    pub fn intern(&mut self, name: &str, kind: SymbolKind) -> SymbolId {
        if let Some(id) = self.lookup_no_intern(name) {
            id // 已有同名符号，直接返回
        } else {
            self.create_symbol(name, kind) // 不存在，创建新符号
        }
    }

    // ------------------------------------------------------------
    // 定义类型名字（typedef）
    // ------------------------------------------------------------
    pub fn define_type(
        &mut self,
        name_id: StringId,
        ty: TypeId,
    ) -> Result<SymbolId, SymbolError> {
        // 当前作用域查重（用你已有的 lookup_current_scope）
        if self.lookup_current_scope(self.strings.get(name_id)).is_some() {
            return Err(SymbolError::Redefinition);
        }

        let sym = self.create_symbol_with_id(name_id, SymbolKind::Type);
        if let Some(data) = self.symbols.get_mut(sym.0 as usize) {
            data.type_id = Some(ty);
        }
        Ok(sym)
    }

    // ------------------------------------------------------------
    // 查找类型名字
    // ------------------------------------------------------------
    pub fn lookup_type(&mut self, name_id: StringId) -> Option<TypeId> {
        let name = self.strings.get(name_id);
        self.lookup(name)
            .and_then(|sym| self.symbols.get(sym.0 as usize))
            .and_then(|data| data.type_id)
    }

    // ------------------------------------------------------------
    // 获取符号绑定的类型（elaborate 用）
    // ------------------------------------------------------------
    pub fn get_type(&self, sym: SymbolId) -> Option<TypeId> {
        self.symbols.get(sym.0 as usize).and_then(|data| data.type_id)
    }

    // ------------------------------------------------------------
    // 类型参数
    // ------------------------------------------------------------
    pub fn define_type_param(
        &mut self,
        name_id: StringId,
        default: Option<TypeId>,
    ) -> SymbolId {
        let sym = self.create_symbol_with_id(name_id, SymbolKind::TypeParam);
        if let Some(ty) = default {
            if let Some(data) = self.symbols.get_mut(sym.0 as usize) {
                data.type_id = Some(ty);
            }
        }
        sym
    }

    // ========================================================================
    // 符号查找
    // ========================================================================

    /// 通过名称查找符号（在当前作用域及祖先作用域）
    pub fn lookup(&mut self, name: &str) -> Option<SymbolId> {
        let name_id = self.strings.intern(name);
        self.lookup_by_id(name_id)
    }

    /// 纯查找（不 intern）
    pub fn lookup_no_intern(&self, name: &str) -> Option<SymbolId> {
        // 需要 StringPool 提供 get_id 方法
        let name_id = self.strings.get_id(name)?;
        self.lookup_by_id(name_id)
    }

    /// 通过 StringId 查找符号
    pub fn lookup_by_id(&self, name_id: StringId) -> Option<SymbolId> {
        // 先从当前作用域的快速映射中查找
        if let Some(&id) = self.scope_names.get(&name_id) {
            return Some(id);
        }

        // 如果当前作用域没找到，遍历祖先作用域（从内到外）
        for scope in self.scopes.iter().rev().skip(1) {
            for &id in scope {
                if let Some(data) = self.symbols.get(id.0 as usize) {
                    if data.name_id == name_id {
                        return Some(id);
                    }
                }
            }
        }

        None
    }

    /// 在当前作用域内查找（不包括祖先）
    pub fn lookup_current_scope(&mut self, name: &str) -> Option<SymbolId> {
        let name_id = self.strings.intern(name);
        // 直接使用 scope_names，它已经维护了当前作用域的映射
        self.scope_names.get(&name_id).copied()
    }

    /// 获取符号数据
    pub fn get(&self, id: SymbolId) -> Option<&SymbolData> {
        self.symbols.get(id.0 as usize)
    }

    /// 获取符号名称
    pub fn get_name(&self, id: SymbolId) -> &'a str {
        self.symbols
            .get(id.0 as usize)
            .and_then(|data| Some(self.strings.get(data.name_id)))
            .unwrap_or("")
    }

    /// 获取符号的名称 ID
    pub fn get_name_id(&self, id: SymbolId) -> Option<StringId> {
        self.symbols.get(id.0 as usize).map(|data| data.name_id)
    }

    pub fn set_type(&mut self, sym: SymbolId, ty: TypeId) {
        if let Some(data) = self.symbols.get_mut(sym.0 as usize) {
            data.type_id = Some(ty);
            data.resolved = true;
        }
    }

    // ========================================================================
    // 作用域管理
    // ========================================================================

    /// 进入新作用域
    pub fn push_scope(&mut self) {
        self.scopes.push(Vec::with_capacity(64));
        // 重要：进入新作用域时，清空当前作用域的快速映射
        // 因为新作用域是空的
        self.scope_names.clear();
        // 注意：新作用域还没有符号，所以 scope_names 应该是空的
        // 但是之前的 scope_names 可能还保留着旧作用域的符号，所以需要清空
    }

    /// 离开当前作用域（返回上一级）
    pub fn pop_scope(&mut self) -> Option<Vec<SymbolId>> {
        if self.scopes.len() <= 1 {
            return None; // 不能离开全局作用域
        }

        let scope = self.scopes.pop()?;

        // 重建当前作用域的 scope_names
        self.rebuild_scope_names();

        Some(scope)
    }

    /// 重建当前作用域的快速映射
    fn rebuild_scope_names(&mut self) {
        self.scope_names.clear();
        if let Some(scope) = self.scopes.last() {
            for &id in scope {
                if let Some(data) = self.symbols.get(id.0 as usize) {
                    self.scope_names.insert(data.name_id, id);
                }
            }
        }
    }

    /// 获取当前作用域深度
    pub fn scope_depth(&self) -> usize {
        self.scopes.len()
    }

    /// 获取当前作用域中的所有符号
    pub fn current_scope_symbols(&self) -> &[SymbolId] {
        self.scopes.last().map(|s| s.as_slice()).unwrap_or(&[])
    }

    // ========================================================================
    // 符号操作
    // ========================================================================

    /// 设置符号的 kind
    pub fn set_kind(&mut self, id: SymbolId, kind: SymbolKind) {
        if let Some(data) = self.symbols.get_mut(id.0 as usize) {
            data.kind = kind;
        }
    }

    /// 标记符号为已解析
    pub fn mark_resolved(&mut self, id: SymbolId) {
        if let Some(data) = self.symbols.get_mut(id.0 as usize) {
            data.resolved = true;
        }
    }

    /// 检查符号是否已解析
    pub fn is_resolved(&self, id: SymbolId) -> bool {
        self.symbols
            .get(id.0 as usize)
            .map(|data| data.resolved)
            .unwrap_or(false)
    }

    /// 重命名符号（谨慎使用）
    pub fn rename(&mut self, id: SymbolId, new_name: &str) -> bool {
        let new_name_id = self.strings.intern(new_name);

        if self.name_to_id.contains_key(&new_name_id) {
            return false;
        }

        if let Some(data) = self.symbols.get_mut(id.0 as usize) {
            let old_name_id = data.name_id;
            data.name_id = new_name_id;

            self.name_to_id.remove(&old_name_id);
            self.name_to_id.insert(new_name_id, id);

            // 只更新当前作用域的快速映射
            self.scope_names.remove(&old_name_id);
            self.scope_names.insert(new_name_id, id);

            true
        } else {
            false
        }
    }

    // ========================================================================
    // 遍历和统计
    // ========================================================================

    /// 获取所有符号的数量
    pub fn num_symbols(&self) -> usize {
        self.symbols.len()
    }

    /// 遍历所有符号的迭代器
    pub fn iter(&self) -> impl Iterator<Item = &SymbolData> + '_ {
        self.symbols.iter()
    }

    /// 遍历所有 (ID, 数据) 对的迭代器
    pub fn iter_with_ids(
        &self,
    ) -> impl Iterator<Item = (SymbolId, &SymbolData)> + '_ {
        self.symbols
            .iter()
            .enumerate()
            .map(|(id, data)| (SymbolId(id as u32), data))
    }

    /// 按种类过滤符号
    pub fn symbols_by_kind(&self, kind: SymbolKind) -> Vec<SymbolId> {
        self.symbols
            .iter()
            .enumerate()
            .filter_map(|(id, data)| {
                if data.kind == kind { Some(SymbolId(id as u32)) } else { None }
            })
            .collect()
    }

    /// 获取内部的 StringPool 引用（用于创建 StringId）
    pub fn strings(&mut self) -> &mut StringPool<'a> {
        self.strings
    }
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arena::DroplessArena;

    #[test]
    fn test_basic_symbol_creation() {
        let arena = DroplessArena::new();
        let mut strings = StringPool::new(&arena);
        let mut symbols = SymbolPool::new(&mut strings);

        let x = symbols.create_symbol("x", SymbolKind::Variable);
        let y = symbols.create_symbol("y", SymbolKind::Variable);
        let z = symbols.create_symbol("z", SymbolKind::Variable);

        assert_eq!(symbols.num_symbols(), 3);
        assert_eq!(symbols.get_name(x), "x");
        assert_eq!(symbols.get_name(y), "y");
        assert_eq!(symbols.get_name(z), "z");
    }

    #[test]
    fn test_symbol_deduplication() {
        let arena = DroplessArena::new();
        let mut strings = StringPool::new(&arena);
        let mut symbols = SymbolPool::new(&mut strings);

        let x1 = symbols.create_symbol("x", SymbolKind::Variable);
        let x2 = symbols.create_symbol("x", SymbolKind::Variable);

        assert_eq!(x1, x2);
        assert_eq!(symbols.num_symbols(), 1);
    }

    #[test]
    fn test_lookup() {
        let arena = DroplessArena::new();
        let mut strings = StringPool::new(&arena);
        let mut symbols = SymbolPool::new(&mut strings);

        let x = symbols.create_symbol("x", SymbolKind::Variable);
        symbols.create_symbol("y", SymbolKind::Variable);

        assert_eq!(symbols.lookup("x"), Some(x));
        assert_eq!(symbols.lookup("z"), None);
    }

    #[test]
    fn test_scope_management() {
        let arena = DroplessArena::new();
        let mut strings = StringPool::new(&arena);
        let mut symbols = SymbolPool::new(&mut strings);

        // 全局作用域创建符号 x
        let global_x = symbols.create_symbol("x", SymbolKind::Variable);

        // 进入新作用域
        symbols.push_scope();
        // 在当前作用域创建同名的 x（遮蔽）
        let local_x = symbols.create_symbol("x", SymbolKind::Variable);
        let local_y = symbols.create_symbol("y", SymbolKind::Variable);

        // 当前作用域查找：应该找到 local_x
        assert_eq!(symbols.lookup_current_scope("x"), Some(local_x));
        assert_eq!(symbols.lookup_current_scope("y"), Some(local_y));
        // 验证当前作用域查找不会返回 global_x
        assert_ne!(symbols.lookup_current_scope("x"), Some(global_x));

        // 完整查找（包括祖先）：应该优先返回 local_x
        assert_eq!(symbols.lookup("x"), Some(local_x));
        assert_ne!(global_x, local_x);

        // 离开作用域
        let popped = symbols.pop_scope().unwrap();
        assert_eq!(popped.len(), 2); // local_x 和 local_y

        // 现在查找 x 应该回到全局
        assert_eq!(symbols.lookup("x"), Some(global_x));
        assert_eq!(symbols.lookup("y"), None);
    }

    #[test]
    fn test_symbol_kind_and_resolution() {
        let arena = DroplessArena::new();
        let mut strings = StringPool::new(&arena);
        let mut symbols = SymbolPool::new(&mut strings);

        let x = symbols.create_symbol("x", SymbolKind::Unknown);

        assert_eq!(symbols.get(x).unwrap().kind, SymbolKind::Unknown);
        assert!(!symbols.is_resolved(x));

        symbols.set_kind(x, SymbolKind::Variable);
        symbols.mark_resolved(x);

        assert_eq!(symbols.get(x).unwrap().kind, SymbolKind::Variable);
        assert!(symbols.is_resolved(x));
    }

    #[test]
    fn test_rename() {
        let arena = DroplessArena::new();
        let mut strings = StringPool::new(&arena);
        let mut symbols = SymbolPool::new(&mut strings);

        let x = symbols.create_symbol("old_name", SymbolKind::Variable);

        // 重命名成功
        assert!(symbols.rename(x, "new_name"));
        assert_eq!(symbols.get_name(x), "new_name");

        // 重命名失败（名称已被占用）
        symbols.create_symbol("taken", SymbolKind::Variable);
        assert!(!symbols.rename(x, "taken"));
    }

    #[test]
    fn test_symbols_by_kind() {
        let arena = DroplessArena::new();
        let mut strings = StringPool::new(&arena);
        let mut symbols = SymbolPool::new(&mut strings);

        symbols.create_symbol("var1", SymbolKind::Variable);
        symbols.create_symbol("func1", SymbolKind::Function);
        symbols.create_symbol("var2", SymbolKind::Variable);
        symbols.create_symbol("type1", SymbolKind::Type);

        let vars = symbols.symbols_by_kind(SymbolKind::Variable);
        let funcs = symbols.symbols_by_kind(SymbolKind::Function);

        assert_eq!(vars.len(), 2);
        assert_eq!(funcs.len(), 1);
    }

    #[test]
    fn test_nested_scopes() {
        let arena = DroplessArena::new();
        let mut strings = StringPool::new(&arena);
        let mut symbols = SymbolPool::new(&mut strings);

        // 全局作用域
        let global_a = symbols.create_symbol("a", SymbolKind::Variable);

        // 作用域1
        symbols.push_scope();
        let scope1_b = symbols.create_symbol("b", SymbolKind::Variable);

        // 作用域2
        symbols.push_scope();
        let scope2_c = symbols.create_symbol("c", SymbolKind::Variable);

        assert_eq!(symbols.scope_depth(), 3);

        // 从最内层查找：应该找到所有符号
        assert_eq!(symbols.lookup("c"), Some(scope2_c));
        assert_eq!(symbols.lookup("b"), Some(scope1_b));
        assert_eq!(symbols.lookup("a"), Some(global_a));

        // 离开作用域2
        let popped = symbols.pop_scope().unwrap();
        assert_eq!(popped.len(), 1); // 只有 c

        assert_eq!(symbols.scope_depth(), 2);

        // c 应该不可见了
        assert_eq!(symbols.lookup("c"), None);
        // b 和 a 仍然可见
        assert_eq!(symbols.lookup("b"), Some(scope1_b));
        assert_eq!(symbols.lookup("a"), Some(global_a));

        // 离开作用域1
        let popped2 = symbols.pop_scope().unwrap();
        assert_eq!(popped2.len(), 1); // 只有 b

        assert_eq!(symbols.scope_depth(), 1);

        // b 和 c 都不可见，只有 a
        assert_eq!(symbols.lookup("b"), None);
        assert_eq!(symbols.lookup("c"), None);
        assert_eq!(symbols.lookup("a"), Some(global_a));
    }
}

// ============================================================================
// 辅助宏（可选）
// ============================================================================

/// 创建符号的便捷宏（用于快速原型）
#[macro_export]
macro_rules! sym {
    ($pool:expr, $name:literal) => {
        $pool.create_symbol($name, SymbolKind::Unknown)
    };
    ($pool:expr, $name:literal, $kind:expr) => {
        $pool.create_symbol($name, $kind)
    };
}

// 使用示例：
// let x = sym!(symbols, "x");
// let y = sym!(symbols, "y", SymbolKind::Variable);
