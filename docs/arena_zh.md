# `arena` — 高性能 Arena 内存分配器

> 基于 **rustc `TypedArena`** 设计思路，适用于 **仿真 / 编译器 / 游戏引擎** 等需要大量小对象分配的场景。

---

## ✅ 设计目标

- **零碎片化**：所有对象从连续内存块分配
- **O(1) 分配**：大多数情况下只是指针前进
- **自动回收**：Arena 销毁时批量 Drop + 释放
- **类型安全**：`TypedArena<T>` 绑定类型，`DroplessArena` 支持异构分配
- **ZST 安全**：零大小类型不产生任何内存开销

---

# 一、`TypedArena<T>` — 类型化 Arena（推荐）

> 当你**知道要分配的类型 T** 时使用，类型最安全，接口最简洁。

---

## 1. 创建 Arena

```rust
use arena::TypedArena;

let arena = TypedArena::<i32>::new();
```

- 分配 1MB 块
- 自动按 `align_of::<T>()` 对齐
- 线程内使用（非 Sync）

## 2. 分配单个对象

```rust
let x = arena.alloc(42);
assert_eq!(*x, 42);
```

- ✅ 返回 `&mut T`
- ✅ 对象生命周期 = Arena 生命周期
- ✅ 不需要 `Drop`（除非 T 需要）

## 3. 分配切片（Copy 类型）

```rust
let slice = arena.alloc_slice(&[1, 2, 3, 4, 5]);
assert_eq!(slice[2], 3);
```

- ✅ 切片也是 Arena 内内存
- ✅ 修改原地生效
- ⚠️ 仅支持 `T: Copy`


## 4. 从迭代器分配

```rust
let slice = arena.alloc_from_iter(0..100);
assert_eq!(slice.len(), 100);
```

- ✅ 自动预分配（利用 `size_hint`）
- ✅ 支持任意 `IntoIterator`


## 5. 查询已分配数量

```rust
let n = arena.len();
```

- 返回已分配 T 的数量
- ZST 返回 0


## 6. 清空 Arena

```rust
arena.clear();
```

- ✅ 释放所有 chunk（保留第一个）
- ✅ 重置指针
- ✅ 下次分配从干净状态开始

## 7. 支持的类型

| T | 是否支持 | 说明 |
|---|---------|------|
| `i32`, `f64` 等 | ✅ | 最佳性能 |
| `String` | ✅ | 自动 Drop |
| 自定义 struct | ✅ | 有 Drop 也会正确调用 |
| `()` / PhantomData | ✅ | ZST，零开销 |
| 含引用类型 | ⚠️ | 需确保 Arena 活得比引用久 |

---

# 二、`DroplessArena` — 无 Drop Arena（极致性能）

> 当你**分配的都是 `Copy` 类型**，或者**不关心 Drop** 时使用。  
> 比 `TypedArena` 更快，因为跳过了 Drop 遍历。


## 1. 创建

```rust
use arena::DroplessArena;

let arena = DroplessArena::new();
```

## 2. 分配任意 Copy 类型

```rust
let x = arena.alloc::<i32>(42);
assert_eq!(*x, 42);
```

- ✅ 泛型方法，显式指定类型
- ✅ 最快路径

## 3. 分配切片

```rust
let slice = arena.alloc_slice::<i32>(&[1, 2, 3]);
assert_eq!(slice[1], 2);
```

## 4. 分配字符串（零拷贝）

```rust
let s = arena.alloc_str("hello world");
assert_eq!(s, "hello world");
```

- ✅ 字符串存在 Arena 内
- ✅ 生命周期 = Arena 生命周期
- ✅ 比 `String` 更省


## 5. 查询已分配字节数

```rust
let bytes = arena.allocated_bytes();
```

## 6. 清空

```rust
arena.clear();
```

- ✅ 保留一个块复用
- ✅ O(1) 重置

---

# 三、如何选择？（决策树）

```
需要分配的类型固定吗？
├── 是 → 需要 Drop 吗？
│       ├── 是 → TypedArena<T>
│       └── 否 → DroplessArena（更快）
└── 否 → DroplessArena + alloc_str / alloc_slice
```

# 四、生命周期规则（⚠️ 重要）

### ✅ 正确

```rust
let arena = TypedArena::new();
let x = arena.alloc(42);
// x 存活 = arena 存活
```

### ❌ 错误（悬垂引用）

```rust
let x = {
let arena = TypedArena::new();
arena.alloc(42) // ❌ arena 马上被 drop
};
```

> **规则：所有从 Arena 拿到的引用，寿命 ≤ Arena 本身**

---

# 五、线程安全

| Arena | Send | Sync | 推荐用法 |
|-------|------|------|---------|
| `TypedArena<T>` | ❌ | ❌ | 线程本地 / 单线程 |
| `DroplessArena` | ❌ | ❌ | 线程本地 / 单线程 |

> 如需多线程，推荐：
```rust
thread_local! {

    static ARENA: DroplessArena = DroplessArena::new();

}
```

# 六、性能特征

| 操作 | 复杂度 | 说明 |
|-----|--------|------|
| `alloc()` | **O(1)** | 大多数情况只是指针前进 |
| `alloc_slice()` | **O(n)** | n = 元素个数（copy） |
| `clear()` | **O(1)** | 不遍历对象 |
| `Drop` | **O(n)** | 仅 TypedArena + needs_drop |
| 内存碎片 | **0** | 连续块分配 |

# 七、与标准库对比

| 方案 | 分配速度 | 碎片 | Drop | 适用场景 |
|-----|---------|------|------|---------|
| `Box::new()` | 慢 | 高 | ✅ | 通用 |
| `Vec::push()` | 中 | 低 | ✅ | 同质序列 |
| `TypedArena` | **极快** | **零** | ✅ | 大量小对象 |
| `DroplessArena` | **最快** | **零** | ❌ | 临时数据 / Copy |

# 八、示例：完整用法
```rust
use arena::{TypedArena, DroplessArena};

// TypedArena：类型安全
let arena = TypedArena::<String>::new();
let s = arena.alloc(String::from("hello"));
println!("{}", s);

// DroplessArena：极致性能
let arena = DroplessArena::new();
let x = arena.alloc::<f64>(3.14);
let s = arena.alloc_str("fast");
println!("{} {}", x, s);
```

# 九、内部实现要点（对外不暴露）

- 1MB 块分配（`CHUNK_SIZE`）
- 缓存行对齐（`MAX_ALIGN = 64`）
- `RefCell` 内部可变性（单线程安全）
- ZST 返回 `NonNull::dangling()`，不分配
- Drop 时批量遍历 + `drop_in_place`
- 已满块移入 `full_chunks`，延迟释放


# 十、总结

> **`TypedArena<T>`**：类型安全，自动 Drop，适合大多数场景  
> **`DroplessArena`**：极致性能，适合 Copy 类型和字符串
>
> **两者都是黑盒分配器**：用户只关心 `alloc()`，不关心内存怎么管。
