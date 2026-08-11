# StringPool — String Interning Pool

> A high-performance string interning pool built on `DroplessArena`,
> suitable for compilers, simulators, static analysis tools, and other
> scenarios with many repeated strings.

---

## Design Goals

- **String interning**: identical content is stored only once
- **O(1) comparison**: compare via `StringId`, not string content
- **Zero-copy access**: `get()` returns `&str`, pointing directly into
  arena memory
- **Memory compact**: all strings stored contiguously, zero
  fragmentation
- **Predictable performance**: no runtime memory reclamation
  (relies on arena lifetime)

---

# 1. Core Concepts

## StringId

`StringId` is a lightweight handle that **does not own data**, used
only for indexing.

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StringId(pub u32);
```

- ✅ Stack-allocated
- ✅ Usable as HashMap / HashSet key
- ✅ Extremely cheap comparison and copying
- ❌ Not stable (invalid after arena rebuild)

### Special Value

```rust
pub const INVALID: StringId = StringId(u32::MAX);
```

Used as a placeholder, default value, or error return.

---

# 2. Basic Usage

```rust
use hdlsim::base::arena::DroplessArena;
use hdlsim::base::string_pool::StringPool;

let arena = DroplessArena::new();
let mut pool = StringPool::new(&arena);

// Intern strings
let hello = pool.intern("hello");
let world = pool.intern("world");
let also_hello = pool.intern("hello");

// Same content → same ID
assert_eq!(hello, also_hello);

// Retrieve string by ID
assert_eq!(pool.get(hello), "hello");

// O(1) existence check
assert!(pool.contains("hello"));
```

---

# 3. API Reference (Black-Box View)

## Creation

```rust
pub fn new(arena: &'a DroplessArena) -> Self
```

- Binds to an arena; all string data is stored there
- Arena lifetime must be ≥ StringPool

---

## Interning

### From `&str`

```rust
pub fn intern(&mut self, s: &str) -> StringId
```

- If the string already exists, returns the existing ID
- Otherwise allocates a copy in the arena and returns a new ID

### From `String` (consuming ownership)

```rust
pub fn intern_string(&mut self, s: String) -> StringId
```

- Same behaviour as `intern`
- Can slightly reduce one borrow check when the string is confirmed
  not to exist

---

## Querying

```rust
pub fn get(&self, id: StringId) -> &'a str
```

- Returns the string content
- ⚠️ Passing an invalid ID will panic (for debugging)

```rust
pub fn try_get(&self, id: StringId) -> Option<&'a str>
```

- Safe version, returns `None` instead of panicking

```rust
pub fn get_or_empty(&self, id: StringId) -> &'a str
```

- Returns `""` for invalid IDs
- Suitable for logging and debug output

```rust
pub fn contains(&self, s: &str) -> bool
```

- Checks whether a string has already been interned

---

## Metadata

```rust
pub fn len(&self, id: StringId) -> usize
pub fn is_empty(&self, id: StringId) -> bool
pub fn num_strings(&self) -> usize
pub fn total_bytes(&self) -> usize
```

- For statistics, monitoring, and debugging
- `total_bytes()` excludes HashMap overhead

---

## Iteration

```rust
pub fn iter(&self) -> impl Iterator<Item = &'a str> + '_
```

- Iterates over all interned strings

```rust
pub fn iter_with_ids(&self) -> impl Iterator<Item = (StringId, &'a str)> + '_
```

- Iterates over both IDs and strings
- Order is insertion order

---

## Clearing

```rust
pub fn clear(&mut self)
```

⚠️ **Important semantics**

- Clears the internal map table and ID list
- **Does not free memory in the arena**
- All old `StringId`s are immediately invalidated
- Subsequent `intern` calls restart from ID 0

> This is a design choice, not a bug.
> To truly release memory, rebuild both the Arena and StringPool.

---

# 4. Performance Characteristics

| Operation | Complexity | Notes |
|-----------|------------|-------|
| `intern` (hit) | O(1) | HashMap lookup |
| `intern` (miss) | O(n) | n = string length (copy) |
| `get` | O(1) | Direct index |
| `contains` | O(1) | HashMap lookup |
| `clear` | O(n) | n = string count (table clear only) |

### Memory Footprint

- Per string: len(bytes) + a small amount of metadata
- Per ID: 4 bytes
- HashMap: ~2-3× key/value overhead (FxHashMap)

---

# 5. Comparison with Other Approaches

| Approach | Interning | Compare Cost | Fragmentation | Lifetime Mgmt |
|----------|-----------|-------------|---------------|---------------|
| `String` | No | O(n) | High | Auto Drop |
| `Rc<str>` | No | O(1) | Medium | Reference count |
| `StringInterner` crate | Yes | O(1) | Low | Independent |
| **`StringPool`** | **Yes** | **O(1)** | **Zero** | **Arena-bound** |

---

# 6. Limitations and Caveats

### ❌ No string mutation

All returned `&str` references are immutable.

### ❌ No single-string removal

Only wholesale `clear()` is supported.

### ❌ Not thread-safe

`StringPool` is not `Sync`, but can be used with `thread_local!`:

```rust
thread_local! {
    static STRING_POOL: RefCell<StringPool<'static>> = {
        let arena = Box::leak(Box::new(DroplessArena::new()));
        RefCell::new(StringPool::new(arena))
    };
}
```

### ⚠️ Arena lifetime

`StringPool` cannot outlive its bound `DroplessArena`.

---

# 7. Design Trade-Offs (for contributors)

1. **Why `FxHashMap`?**
   - Performance first
   - String key hash quality is sufficient
   - Avoids global hasher contention

2. **Why not `Arc<str>`?**
   - Reference counting has runtime overhead
   - Cannot avoid memory fragmentation
   - Arena model fits batch allocation better

3. **Why doesn't `clear()` free memory?**
   - Arena design philosophy: bulk deallocation
   - Per-string deallocation destroys locality
   - Simpler implementation, avoids unsafe complexity

4. **Why allow `StringId` reuse?**
   - Simplifies ID management
   - Consistent with `clear()` semantics
   - Callers must respect the "old IDs invalidated" contract

---

# 8. Room for the Community

This implementation **deliberately omits** the following
optimisations — contributions welcome:

- String dictionary compression (RLE / LZ)
- UTF-8 prefix tree (Trie)
- Concurrent access support (lock-free)
- Persistence / snapshots
- More granular memory statistics

> Premature optimisation is the root of all evil.
> First correct, then fast, then clever.

---

# 9. Example: Complete Workflow

```rust
let arena = DroplessArena::new();
let mut pool = StringPool::new(&arena);

// Batch interning
let ids: Vec<StringId> = (0..1000)
    .map(|i| pool.intern(&format!("s_{}", i)))
    .collect();

// Random access
let sample = pool.get(ids[42]);
assert_eq!(sample, "s_42");

// Statistics
println!("strings: {}", pool.num_strings());
println!("bytes: {}", pool.total_bytes());

// Reset (does not free arena)
pool.clear();
assert_eq!(pool.num_strings(), 0);
```

---

# 10. Summary

> `StringPool` is a **simple, correct, predictable** string interning
> pool.
> It does not try to solve all problems, but excels in "batch strings
> + short lifetime" scenarios.
> The remaining performance headroom is left for the community.
