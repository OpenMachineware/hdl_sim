# SymbolPool — 作用域感知的符号表（编译器前端核心）

> 基于 `StringPool` 的高性能符号表，适用于编译器、仿真器、静态分析工具等需要**作用域、遮蔽、快速符号解析**的场景。

---

## 设计哲学

> **作用域 ≠ 存在性**

- `scopes` 决定“谁能看见谁”
- `name_to_id` 只记录“历史上出现过哪些符号”
- 两者永不混淆

这是 rustc 级别的符号表设计。

---

# 一、核心概念

## SymbolId

轻量级、可复制的符号句柄。

```rust
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SymbolId(pub u32);
```

- ✅ 栈分配
- ✅ O(1) 比较
- ✅ 可作为 `HashMap / HashSet` 的 Key
- ❌ 不拥有数据
- ❌ 不保证跨 Arena 稳定

### 特殊值

```rust
pub const INVALID: SymbolId = SymbolId(u32::MAX);
```

用于占位、默认值或错误返回。

---

## SymbolKind

符号的语义分类（编译早期使用）。

```rust
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolKind {
    Unknown,     // 尚未确定
    Variable,
    Function,
    Type,
    Module,
    Constant,
    Macro,
    Lifetime,
    Label,
}
```

---

## SymbolData

符号的元数据（轻量、只读）。

```rust
#[derive(Debug, Clone, Copy)]
pub struct SymbolData {
    pub name_id: StringId,   // 名称（指向 StringPool）
    pub kind: SymbolKind,    // 符号种类
    pub resolved: bool,      // 是否已解析
}
```

---

# 二、SymbolPool 是什么？

`SymbolPool` 是一个：

- ✅ **驻留式**：相同名称的符号在同一作用域内只分配一次
- ✅ **作用域感知**：支持嵌套作用域与遮蔽（shadowing）
- ✅ **高性能**：基于 `FxHashMap` 与 `StringPool`
- ✅ **无 GC**：生命周期完全绑定 Arena

---

# 三、内部结构（黑盒视角）

> 以下结构对外不可见，仅用于理解行为。

```text
SymbolPool
├── StringPool  ← 字符串存储（Arena 内）
├── symbols     → Vec<SymbolData>        （符号数据，永不删除）
├── name_to_id  → FxHashMap<StringId, SymbolId> （全局索引，永不删除）
├── scopes      → Vec<Vec<SymbolId>>     （作用域栈）
└── scope_names → FxHashMap<StringId, SymbolId> （当前作用域快速映射）
```

### 关键语义

| 结构 | 生命周期 | 作用 |
|----|----|----|
| `symbols` | 永久 | 存储符号数据 |
| `name_to_id` | 永久 | 全局存在性 |
| `scopes` | 动态 | 作用域结构 |
| `scope_names` | 动态 | 当前作用域查找 |

---

# 四、基本用法

```rust
use hdlsim::base::arena::DroplessArena;
use hdlsim::base::string_pool::StringPool;
use hdlsim::base::symbol_pool::{SymbolPool, SymbolKind};

let arena = DroplessArena::new();
let mut strings = StringPool::new(&arena);
let mut symbols = SymbolPool::new(&mut strings);

// 创建符号
let x = symbols.create_symbol("x", SymbolKind::Variable);
let y = symbols.create_symbol("y", SymbolKind::Function);

// 查询
assert_eq!(symbols.get_name(x), "x");
assert_eq!(symbols.lookup("x"), Some(x));

// 修改状态
symbols.set_kind(x, SymbolKind::Constant);
symbols.mark_resolved(x);

// 遍历
for (id, data) in symbols.iter_with_ids() {
    println!("{} -> {:?}", symbols.get_name(id), data.kind);
}
```

---

# 五、作用域 API

## 进入 / 退出作用域

```rust
symbols.push_scope();   // 进入新作用域
symbols.pop_scope();    // 退出当前作用域
```

- ⚠️ 全局作用域不可退出
- `pop_scope()` 返回被弹出的符号列表

---

## 遮蔽（Shadowing）

```rust
let outer = symbols.create_symbol("x", SymbolKind::Variable);
symbols.push_scope();
let inner = symbols.create_symbol("x", SymbolKind::Constant);

assert_ne!(outer, inner);
assert_eq!(symbols.lookup("x"), Some(inner)); // 内层优先

symbols.pop_scope();
assert_eq!(symbols.lookup("x"), Some(outer)); // 恢复外层
```

---

## 当前作用域查找

```rust
symbols.push_scope();
symbols.create_symbol("x", SymbolKind::Variable);

assert!(symbols.lookup_current_scope("x").is_some());
symbols.pop_scope();
assert!(symbols.lookup_current_scope("x").is_none());
```

---

# 六、符号操作

## 创建

```rust
fn create_symbol(&mut self, name: &str, kind: SymbolKind) -> SymbolId
fn create_symbol_with_id(&mut self, name_id: StringId, kind: SymbolKind) -> SymbolId
fn create_unknown_symbol(&mut self, name: &str) -> SymbolId
```

- 同一作用域内重复名称 → 返回已有 ID
- 自动 intern 字符串

---

## 查询

```rust
fn lookup(&mut self, name: &str) -> Option<SymbolId>
fn lookup_by_id(&self, name_id: StringId) -> Option<SymbolId>
fn lookup_current_scope(&mut self, name: &str) -> Option<SymbolId>

fn get(&self, id: SymbolId) -> Option<&SymbolData>
fn get_name(&self, id: SymbolId) -> &str
fn get_name_id(&self, id: SymbolId) -> Option<StringId>
```

### `lookup` 的查找顺序（重要）

1. 当前作用域（`scope_names`）
2. 祖先作用域（从内到外）
3. **不 fallback 到全局映射**

---

## 修改

```rust
fn set_kind(&mut self, id: SymbolId, kind: SymbolKind)
fn mark_resolved(&mut self, id: SymbolId)
fn is_resolved(&self, id: SymbolId) -> bool
```

---

## 重命名（⚠️ 语义敏感）

```rust
fn rename(&mut self, id: SymbolId, new_name: &str) -> bool
```

### 语义规则

- ✅ 修改 `SymbolData`
- ✅ 更新 `name_to_id`
- ✅ 更新 `scope_names`
- ❌ **不改变符号所属作用域**
- ❌ **不更新 `scopes` 中的顺序**

> 重命名主要用于：
> - 规范化名称
> - 宏展开后的符号调整
>
> 不适合用于“移动符号到其他作用域”。

---

# 七、遍历与统计

```rust
fn num_symbols(&self) -> usize
fn iter(&self) -> impl Iterator<Item = &SymbolData>
fn iter_with_ids(&self) -> impl Iterator<Item = (SymbolId, &SymbolData)>
fn current_scope_symbols(&self) -> &[SymbolId]
fn symbols_by_kind(&self, kind: SymbolKind) -> Vec<SymbolId>
```

---

# 八、性能特征

| 操作 | 复杂度 | 说明 |
|----|----|----|
| `create_symbol` | O(1) | 命中缓存 |
| `lookup` | O(depth) | depth = 作用域深度 |
| `lookup_current_scope` | O(1) | 哈希查找 |
| `get_name` | O(1) | 直接索引 |
| `push_scope` / `pop_scope` | O(n) | n = 当前作用域符号数 |
| `rename` | O(1) | 哈希更新 |

---

# 九、限制与注意事项

### ❌ 不支持的操作

- 删除单个符号
- 移动符号到其他作用域
- 跨 Arena 使用 `SymbolId`
- 多线程并发访问

### ⚠️ 生命周期约束

```rust
SymbolPool<'a> {
    strings: &'a mut StringPool<'a>,
}
```

- `SymbolPool` 不能比 `StringPool` 活得久
- `StringPool` 不能比 `DroplessArena` 活得久

### ⚠️ `pop_scope` 的语义

- 符号数据**不会删除**
- 仅作用域可见性发生变化
- 旧 `SymbolId` 仍然有效，但可能无法被 `lookup` 找到

---

# 十、设计取舍说明（写给贡献者）

### 为什么 `name_to_id` 永不删除？

- 简化实现
- 支持“符号存在性”查询
- 避免遮蔽导致的符号丢失
- 与 rustc 行为一致

### 为什么 `rename` 不更新 `scopes`？

- `scopes` 只记录“有哪些符号”
- 不记录“符号叫什么”
- 名称变更不影响作用域归属

### 为什么不用 `Arc<str>`？

- 避免引用计数开销
- Arena 模型更适合批量分配
- 生命周期由单一 Arena 控制

---

# 十一、留给社区的空间

本实现**刻意未做**：

- 并发访问（lock-free）
- 持久化 / 快照
- 增量编译支持
- 更复杂的宏作用域规则

> 符号表是编译器的心脏之一。  
> 先正确，再快，再精巧。

---

# 十二、示例：完整工作流

```rust
let arena = DroplessArena::new();
let mut strings = StringPool::new(&arena);
let mut symbols = SymbolPool::new(&mut strings);

// 全局作用域
let g = symbols.create_symbol("global", SymbolKind::Variable);

symbols.push_scope();

// 内层遮蔽
let l = symbols.create_symbol("global", SymbolKind::Constant);
assert_ne!(g, l);

// 查找
assert_eq!(symbols.lookup("global"), Some(l));

// 退出作用域
symbols.pop_scope();
assert_eq!(symbols.lookup("global"), Some(g));

// 统计
println!("total symbols: {}", symbols.num_symbols());
```

---

# 十三、总结

> `SymbolPool` 是一个**简单、正确、可预测**的作用域符号表。  
> 它不试图解决所有问题，但在“编译器前端 / 仿真器”场景下表现可靠。  
> 剩余的性能与功能空间，留给社区。
