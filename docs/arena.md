# `arena` — High-Performance Arena Allocator

> Based on the **rustc `TypedArena`** design, suitable for **simulators /
> compilers / game engines** where many small objects are allocated.

---

## Design Goals

- **Zero fragmentation**: all objects allocated from contiguous chunks
- **O(1) allocation**: most cases are just pointer bumping
- **Automatic reclamation**: bulk Drop + dealloc on arena destruction
- **Type-safe**: `TypedArena<T>` binds to a type; `DroplessArena` supports
  heterogeneous allocation
- **ZST-safe**: zero-sized types incur no memory overhead

---

# 1. `TypedArena<T>` — Typed Arena (Recommended)

> Use when you **know the type T** being allocated — the most type-safe
> option with the cleanest API.

---

## 1. Creating an Arena

```rust
use arena::TypedArena;

let arena = TypedArena::<i32>::new();
```

- Allocates 1 MB chunks
- Auto-aligned to `align_of::<T>()`
- Single-threaded (non-Sync)

## 2. Allocating a Single Object

```rust
let x = arena.alloc(42);
assert_eq!(*x, 42);
```

- Returns `&mut T`
- Object lifetime = Arena lifetime
- No `Drop` needed (unless T requires it)

## 3. Allocating a Slice (Copy Types)

```rust
let slice = arena.alloc_slice(&[1, 2, 3, 4, 5]);
assert_eq!(slice[2], 3);
```

- Slice memory also lives in the arena
- In-place mutation works
- Only `T: Copy` is supported

## 4. Allocating from an Iterator

```rust
let slice = arena.alloc_from_iter(0..100);
assert_eq!(slice.len(), 100);
```

- Pre-allocates using `size_hint`
- Accepts any `IntoIterator`

## 5. Querying Allocated Count

```rust
let n = arena.len();
```

- Returns the number of allocated Ts
- Returns 0 for ZSTs

## 6. Clearing the Arena

```rust
arena.clear();
```

- Frees all chunks (keeps the first one)
- Resets the pointer
- Next allocation starts from a clean state

## 7. Supported Types

| T | Supported | Notes |
|---|-----------|-------|
| `i32`, `f64`, etc. | Yes | Best performance |
| `String` | Yes | Drop called automatically |
| Custom struct | Yes | Drop is called correctly |
| `()` / PhantomData | Yes | ZST, zero overhead |
| Types with references | Careful | Arena must outlive the reference |

---

# 2. `DroplessArena` — Drop-Free Arena (Maximum Performance)

> Use when **all allocated types are `Copy`** or you **don't care about
> Drop**.
> Faster than `TypedArena` because it skips the Drop traversal.

## 1. Creating

```rust
use arena::DroplessArena;

let arena = DroplessArena::new();
```

## 2. Allocating Any Copy Type

```rust
let x = arena.alloc::<i32>(42);
assert_eq!(*x, 42);
```

- Generic method, explicitly specify the type
- Fastest path

## 3. Allocating a Slice

```rust
let slice = arena.alloc_slice::<i32>(&[1, 2, 3]);
assert_eq!(slice[1], 2);
```

## 4. Allocating a String (Zero-Copy)

```rust
let s = arena.alloc_str("hello world");
assert_eq!(s, "hello world");
```

- String stored in the arena
- Lifetime = Arena lifetime
- Cheaper than `String`

## 5. Querying Allocated Bytes

```rust
let bytes = arena.allocated_bytes();
```

## 6. Clearing

```rust
arena.clear();
```

- Keeps one chunk for reuse
- O(1) reset

---

# 3. How to Choose? (Decision Tree)

```
Is the allocation type fixed?
├── Yes → Does it need Drop?
│       ├── Yes → TypedArena<T>
│       └── No  → DroplessArena (faster)
└── No  → DroplessArena + alloc_str / alloc_slice
```

# 4. Lifetime Rules (⚠️ Important)

### ✅ Correct

```rust
let arena = TypedArena::new();
let x = arena.alloc(42);
// x is alive as long as arena is alive
```

### ❌ Wrong (dangling reference)

```rust
let x = {
    let arena = TypedArena::new();
    arena.alloc(42) // ❌ arena is dropped immediately
};
```

> **Rule: all references from an arena have lifetime ≤ the arena itself.**

---

# 5. Thread Safety

| Arena | Send | Sync | Recommended Use |
|-------|------|------|-----------------|
| `TypedArena<T>` | No | No | Thread-local / single-threaded |
| `DroplessArena` | No | No | Thread-local / single-threaded |

> For multi-threading, consider:
```rust
thread_local! {
    static ARENA: DroplessArena = DroplessArena::new();
}
```

# 6. Performance Characteristics

| Operation | Complexity | Notes |
|-----------|------------|-------|
| `alloc()` | **O(1)** | Usually just pointer bumping |
| `alloc_slice()` | **O(n)** | n = element count (copy) |
| `clear()` | **O(1)** | Does not traverse objects |
| `Drop` | **O(n)** | Only TypedArena + needs_drop |
| Fragmentation | **0** | Contiguous chunk allocation |

# 7. Comparison with std

| Approach | Speed | Fragmentation | Drop | Use Case |
|----------|-------|---------------|------|----------|
| `Box::new()` | Slow | High | Yes | General purpose |
| `Vec::push()` | Medium | Low | Yes | Homogeneous sequences |
| `TypedArena` | **Very fast** | **Zero** | Yes | Many small objects |
| `DroplessArena` | **Fastest** | **Zero** | No | Temp data / Copy |

# 8. Example: Complete Usage

```rust
use arena::{TypedArena, DroplessArena};

// TypedArena: type-safe
let arena = TypedArena::<String>::new();
let s = arena.alloc(String::from("hello"));
println!("{}", s);

// DroplessArena: maximum performance
let arena = DroplessArena::new();
let x = arena.alloc::<f64>(3.14);
let s = arena.alloc_str("fast");
println!("{} {}", x, s);
```

# 9. Internal Implementation Notes (not exposed)

- 1 MB chunk size (`CHUNK_SIZE`)
- Cache-line aligned (`MAX_ALIGN = 64`)
- `RefCell` interior mutability (single-thread safe)
- ZST returns `NonNull::dangling()`, no allocation
- Drop does bulk traversal + `drop_in_place`
- Full chunks moved to `full_chunks`, deferred deallocation

# 10. Summary

> **`TypedArena<T>`**: type-safe, automatic Drop, suitable for most
> cases.
> **`DroplessArena`**: maximum performance, suitable for Copy types and
> strings.
>
> **Both are black-box allocators**: the user only cares about `alloc()`,
> not how memory is managed.
