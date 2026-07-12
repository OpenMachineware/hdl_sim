# StringPool — 字符串驻留池（Interning Pool）

> 基于 `DroplessArena` 的高性能字符串驻留池，适用于编译器、仿真器、静态分析工具等需要大量重复字符串的场景。

---

## 设计目标

- **字符串驻留（Interning）**：相同内容的字符串只存一份
- **O(1) 比较**：通过 `StringId` 比较，而非字符串内容
- **零拷贝访问**：`get()` 返回 `&str`，直接指向 Arena 内存
- **内存紧凑**：所有字符串连续存储，无碎片
- **可预测性能**：无运行时内存回收（依赖 Arena 生命周期）

---

# 一、核心概念

## StringId

`StringId` 是一个轻量级句柄，**不拥有数据**，仅用于索引。

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StringId(pub u32);
```

- ✅ 栈分配
- ✅ 可作为 HashMap / HashSet 的 Key
- ✅ 比较、拷贝成本极低
- ❌ 不保证稳定（Arena 重建后失效）

### 特殊值

```rust
pub const INVALID: StringId = StringId(u32::MAX);
```

用于占位、默认值或错误返回。

---

# 二、基本用法

```rust
use hdlsim::base::arena::DroplessArena;
use hdlsim::base::string_pool::StringPool;

let arena = DroplessArena::new();
let mut pool = StringPool::new(&arena);

// 驻留字符串
let hello = pool.intern("hello");
let world = pool.intern("world");
let also_hello = pool.intern("hello");

// 相同内容 → 相同 ID
assert_eq!(hello, also_hello);

// 通过 ID 取回字符串
assert_eq!(pool.get(hello), "hello");

// O(1) 存在性检查
assert!(pool.contains("hello"));
```

---

# 三、API 参考（黑盒视角）

## 创建

```rust
pub fn new(arena: &'a DroplessArena) -> Self
```

- 绑定一个 Arena，所有字符串数据将存储在其中
- Arena 的生命周期必须 ≥ StringPool

---

## 驻留（Intern）

### 从 `&str`

```rust
pub fn intern(&mut self, s: &str) -> StringId
```

- 若字符串已存在，返回已有 ID
- 否则在 Arena 中分配副本并返回新 ID

### 从 `String`（消费所有权）

```rust
pub fn intern_string(&mut self, s: String) -> StringId
```

- 行为与 `intern` 相同
- 在确认字符串不存在时可略微减少一次 borrow check

---

## 查询

```rust
pub fn get(&self, id: StringId) -> &'a str
```

- 返回字符串内容
- ⚠️ 传入无效 ID 会 panic（用于调试期捕获错误）

```rust
pub fn try_get(&self, id: StringId) -> Option<&'a str>
```

- 安全版本，返回 `None` 而不是 panic

```rust
pub fn get_or_empty(&self, id: StringId) -> &'a str
```

- 无效 ID 返回 `""`
- 适合日志、调试输出

```rust
pub fn contains(&self, s: &str) -> bool
```

- 检查字符串是否已被驻留

---

## 元数据

```rust
pub fn len(&self, id: StringId) -> usize
pub fn is_empty(&self, id: StringId) -> bool
pub fn num_strings(&self) -> usize
pub fn total_bytes(&self) -> usize
```

- 用于统计、监控、调试
- `total_bytes()` 不包括 HashMap 开销

---

## 迭代

```rust
pub fn iter(&self) -> impl Iterator<Item = &'a str> + '_
```

- 遍历所有驻留的字符串

```rust
pub fn iter_with_ids(&self) -> impl Iterator<Item = (StringId, &'a str)> + '_
```

- 同时遍历 ID 和字符串
- 顺序即插入顺序

---

## 清空

```rust
pub fn clear(&mut self)
```

⚠️ **重要语义**

- 清空内部映射表和 ID 列表
- **不会释放 Arena 中的内存**
- 所有旧 `StringId` 立即失效
- 再次 `intern` 会重新从 ID 0 开始

> 这是设计选择，不是缺陷。  
> 若需真正释放内存，请重建 Arena 和 StringPool。

---

# 四、性能特征

| 操作 | 复杂度 | 说明 |
|-----|--------|------|
| `intern`（命中） | O(1) | HashMap 查找 |
| `intern`（未命中） | O(n) | n = 字符串长度（拷贝） |
| `get` | O(1) | 直接索引 |
| `contains` | O(1) | HashMap 查找 |
| `clear` | O(n) | n = 字符串数量（仅清表） |

### 内存占用

- 每个字符串：len(bytes) + 少量元数据
- 每个 ID：4 bytes
- HashMap：约 2~3 倍 key/value 开销（FxHashMap）

---

# 五、与其他方案的对比

| 方案 | 驻留 | 比较成本 | 内存碎片 | 生命周期管理 |
|-----|------|---------|---------|-------------|
| `String` | ❌ | O(n) | 高 | 自动 Drop |
| `Rc<str>` | ❌ | O(1) | 中 | 引用计数 |
| `StringInterner` 库 | ✅ | O(1) | 低 | 独立管理 |
| **`StringPool`** | ✅ | **O(1)** | **零** | **Arena 绑定** |

---

# 六、限制与注意事项

### ❌ 不支持字符串修改

所有返回的 `&str` 均为不可变引用。

### ❌ 不支持移除单个字符串

只能整体 `clear()`。

### ❌ 非线程安全

`StringPool` 不是 `Sync`，但可在 `thread_local!` 中使用：

```rust
thread_local! {
    static STRING_POOL: RefCell<StringPool<'static>> = {
        let arena = Box::leak(Box::new(DroplessArena::new()));
        RefCell::new(StringPool::new(arena))
    };
}
```

### ⚠️ Arena 生命周期

`StringPool` 不能比其绑定的 `DroplessArena` 活得久。

---

# 七、设计取舍说明（写给贡献者）

1. **为什么用 `FxHashMap`？**
    - 性能优先
    - 字符串 key 的 hash 质量足够
    - 避免全局 hasher 竞争

2. **为什么不用 `Arc<str>`？**
    - 引用计数运行时开销
    - 无法避免内存碎片
    - Arena 模型更适合批量分配场景

3. **为什么 `clear()` 不释放内存？**
    - Arena 的设计哲学：批量释放
    - 单字符串释放破坏局部性
    - 简化实现，避免 unsafe 复杂度

4. **为什么允许 `StringId` 重用？**
    - 简化 ID 管理
    - 配合 `clear()` 的语义
    - 调用者需遵守“旧 ID 失效”约定

---

# 八、留给社区的空间

本实现**刻意未做以下优化**，欢迎贡献：

- 字符串字典压缩（RLE / LZ）
- UTF-8 前缀树（Trie）
- 并发访问支持（lock-free）
- 持久化 / 快照
- 更精细的内存统计

> 过早优化是万恶之源。  
> 先正确，再快，再精巧。

---

# 九、示例：完整工作流

```rust
let arena = DroplessArena::new();
let mut pool = StringPool::new(&arena);

// 批量驻留
let ids: Vec<StringId> = (0..1000)
    .map(|i| pool.intern(&format!("s_{}", i)))
    .collect();

// 随机访问
let sample = pool.get(ids[42]);
assert_eq!(sample, "s_42");

// 统计
println!("strings: {}", pool.num_strings());
println!("bytes: {}", pool.total_bytes());

// 重置（不释放 Arena）
pool.clear();
assert_eq!(pool.num_strings(), 0);
```

---

# 十、总结

> `StringPool` 是一个**简单、正确、可预测**的字符串驻留池。  
> 它不试图解决所有问题，但在“批量字符串 + 短生命周期”场景下表现优异。  
> 剩余的性能空间，留给社区。
