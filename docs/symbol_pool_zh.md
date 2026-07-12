# SymbolPool 黑盒契约（纯名字 / 作用域视角）

> **本文档不涉及类型结构、TypePool、typedef。**
>
> **SymbolPool 只回答三个问题：**
>
> - 这个名字是否存在？
> - 它在哪个作用域？
> - 它对应什么 SymbolKind？

---

## 一、设计不变式（Immutable）

1. SymbolPool 只管理**名字、作用域、符号种类**
2. SymbolPool 不管理类型结构
3. SymbolPool 不管理 typedef / alias
4. 作用域栈一旦进入 / 退出，严格对称
5. 同名符号在同一作用域 ⇒ 错误
6. 外层符号在内层默认可见（除非遮蔽）
7. 所有查询 API 集合永久不变
8. 后续模块（parse / elaborate）只调用，不修改内部拓扑

---

## 二、SymbolId

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SymbolId(pub u32);
```

### 语义

- ✅ 轻量级、可复制
- ✅ O(1) 比较
- ✅ 可作为 `HashMap / HashSet` 的 Key
- ❌ 不拥有数据
- ❌ 不保证跨 Arena 稳定

### 特殊值

```rust
pub const INVALID: SymbolId = SymbolId(u32::MAX);
```

---

## 三、SymbolKind（全量，不删）

```rust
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
```

> **Type / TypeParam 已预留，但不在此阶段使用**
>
> **当前仅作为种类标记，不绑定 TypeId**

---

## 四、SymbolData（当前最终态）

```rust
pub struct SymbolData {
    pub name_id: StringId,
    pub kind: SymbolKind,
    pub resolved: bool,
}
```

> **不含 `type_id`**
>
> **TypePool 相关扩展留到“回头改 SymbolPool”阶段再做**

---

## 五、SymbolPool 内部结构（当前最终态）

```rust
pub struct SymbolPool<'a> {
    strings: &'a mut StringPool<'a>,

    symbols: Vec<SymbolData>,
    name_to_id: FxHashMap<StringId, SymbolId>,

    scopes: Vec<Vec<SymbolId>>,
    scope_names: FxHashMap<StringId, SymbolId>,
}
```

### 字段语义

| 字段 | 职责 |
|----|----|
| `strings` | 字符串驻留（只借，不拥有） |
| `symbols` | 符号线性存储 |
| `name_to_id` | 全局名字 → 符号（辅助） |
| `scopes` | 作用域栈 |
| `scope_names` | 当前作用域名字 → 符号 |

---

## 六、创建 API（全集）

```rust
impl<'a> SymbolPool<'a> {
    pub fn new(strings: &'a mut StringPool<'a>) -> Self;

    // ---- 名字级符号创建 ----
    pub fn create_symbol(&mut self, name: &str, kind: SymbolKind) -> SymbolId;
    pub fn create_symbol_with_id(
        &mut self,
        name_id: StringId,
        kind: SymbolKind,
    ) -> SymbolId;

    pub fn create_unknown_symbol(&mut self, name: &str) -> SymbolId;
}
```

> **`create_symbol` 内部调用 `strings.intern`**
>
> **`create_symbol_with_id` 用于已 intern 的 StringId**

---

## 七、作用域 API（全集）

```rust
impl<'a> SymbolPool<'a> {
    pub fn enter_scope(&mut self);
    pub fn exit_scope(&mut self);

    pub fn lookup_current_scope(&mut self, name: &str) -> Option<SymbolId>;
}
```

### 语义

- `enter_scope`：推一个新作用域
- `exit_scope`：弹出当前作用域，清理 `scope_names`
- `lookup_current_scope`：只查当前作用域（不向上）

---

## 八、查询 API（全集）

```rust
impl<'a> SymbolPool<'a> {
    pub fn lookup(&mut self, name: &str) -> Option<SymbolId>;
    pub fn get_kind(&self, sym: SymbolId) -> SymbolKind;
    pub fn get_name(&self, sym: SymbolId) -> StringId;
    pub fn is_resolved(&self, sym: SymbolId) -> bool;
}
```

> **`lookup` 按作用域链向上查找**
>
> **`lookup_current_scope` 只查当前层**

---

## 九、性能特征

| 操作 | 复杂度 |
|----|----|
| `create_symbol` | O(1) |
| `enter_scope` | O(1) |
| `exit_scope` | O(n_scope) |
| `lookup` | O(深度) |
| 内存布局 | 连续、缓存友好 |

---

## 十、禁止事项（架构红线）

- ❌ 禁止在 SymbolPool 中引入类型结构
- ❌ 禁止在 SymbolPool 中引入 typedef 语义
- ❌ 禁止在 SymbolPool 中缓存 TypeId
- ❌ 禁止破坏作用域对称性（enter/exit）
- ❌ 禁止删除/复用 SymbolId

---

## 十一、与 TypePool 的关系（当前阶段）

```
StringPool  ← 字符串
    │ StringId
SymbolPool ← 名字 / 作用域 / SymbolKind
    │ SymbolId
TypePool   ← 物理类型（独立，不相交）
```

> **SymbolPool 不知道 TypePool**
>
> **TypePool 只借 SymbolPool 生命周期**
>
> **两者通过 `SymbolId / TypeId` 在外部组合，不在内部耦合**

---

## 十二、一句话总结

> **SymbolPool 是 SystemVerilog 前端名字系统的“真理源”。**
>
> **它只管“这个名字存不存在、在哪层、是什么东西”。**
>
> **类型的事，它一概不知；TypePool 的事，以后再说。**
