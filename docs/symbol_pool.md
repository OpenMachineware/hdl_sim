# SymbolPool Black-Box Contract (Name / Scope Perspective)

> **This document does not cover type structures, TypePool, or
> typedef.**
>
> **SymbolPool only answers three questions:**
>
> - Does this name exist?
> - Which scope is it in?
> - What SymbolKind does it correspond to?

---

## 1. Design Invariants (Immutable)

1. SymbolPool only manages **names, scopes, symbol kinds**
2. SymbolPool does not manage type structures
3. SymbolPool does not manage typedef / alias
4. Scope stack entries and exits are always symmetric
5. Duplicate names in the same scope ⇒ error
6. Outer symbols are visible in inner scopes by default (unless
   shadowed)
7. The full query API set is permanent
8. Downstream modules (parse / elaborate) only call, never mutate
   internal topology

---

## 2. SymbolId

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SymbolId(pub u32);
```

### Semantics

- ✅ Lightweight, copyable
- ✅ O(1) comparison
- ✅ Usable as HashMap / HashSet key
- ❌ Does not own data
- ❌ Not stable across arena rebuilds

### Special Value

```rust
pub const INVALID: SymbolId = SymbolId(u32::MAX);
```

---

## 3. SymbolKind (Complete, Not Deleted)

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

> **Type / TypeParam are reserved but not used at this phase.**
> **Currently only used as kind markers, not bound to TypeId.**

---

## 4. SymbolData (Current Final Form)

```rust
pub struct SymbolData {
    pub name_id: StringId,
    pub kind: SymbolKind,
    pub resolved: bool,
}
```

> **Does not include `type_id`.**
> **TypePool-related extensions will be done in a later refactoring
> phase.**

---

## 5. SymbolPool Internal Structure (Current Final Form)

```rust
pub struct SymbolPool<'a> {
    strings: &'a mut StringPool<'a>,

    symbols: Vec<SymbolData>,
    name_to_id: FxHashMap<StringId, SymbolId>,

    scopes: Vec<Vec<SymbolId>>,
    scope_names: FxHashMap<StringId, SymbolId>,
}
```

### Field Semantics

| Field | Role |
|-------|------|
| `strings` | String interning (borrowed, not owned) |
| `symbols` | Linear symbol storage |
| `name_to_id` | Global name → symbol (auxiliary) |
| `scopes` | Scope stack |
| `scope_names` | Current scope name → symbol |

---

## 6. Creation API (Complete)

```rust
impl<'a> SymbolPool<'a> {
    pub fn new(strings: &'a mut StringPool<'a>) -> Self;

    // ---- Name-level symbol creation ----
    pub fn create_symbol(&mut self, name: &str, kind: SymbolKind) -> SymbolId;
    pub fn create_symbol_with_id(
        &mut self,
        name_id: StringId,
        kind: SymbolKind,
    ) -> SymbolId;

    pub fn create_unknown_symbol(&mut self, name: &str) -> SymbolId;
}
```

> **`create_symbol` internally calls `strings.intern`.**
> **`create_symbol_with_id` is for already-interned StringIds.**

---

## 7. Scope API (Complete)

```rust
impl<'a> SymbolPool<'a> {
    pub fn enter_scope(&mut self);
    pub fn exit_scope(&mut self);

    pub fn lookup_current_scope(&mut self, name: &str) -> Option<SymbolId>;
}
```

### Semantics

- `enter_scope`: push a new scope
- `exit_scope`: pop the current scope, clean up `scope_names`
- `lookup_current_scope`: only queries the current scope (no upward
  search)

---

## 8. Query API (Complete)

```rust
impl<'a> SymbolPool<'a> {
    pub fn lookup(&mut self, name: &str) -> Option<SymbolId>;
    pub fn get_kind(&self, sym: SymbolId) -> SymbolKind;
    pub fn get_name(&self, sym: SymbolId) -> StringId;
    pub fn is_resolved(&self, sym: SymbolId) -> bool;
}
```

> **`lookup` searches upward through the scope chain.**
> **`lookup_current_scope` only searches the current level.**

---

## 9. Performance Characteristics

| Operation | Complexity |
|-----------|------------|
| `create_symbol` | O(1) |
| `enter_scope` | O(1) |
| `exit_scope` | O(n_scope) |
| `lookup` | O(depth) |
| Memory layout | Contiguous, cache-friendly |

---

## 10. Prohibitions (Architecture Red Lines)

- ❌ Do not introduce type structures in SymbolPool
- ❌ Do not introduce typedef semantics in SymbolPool
- ❌ Do not cache TypeId in SymbolPool
- ❌ Do not break scope symmetry (enter/exit)
- ❌ Do not delete or reuse SymbolIds

---

## 11. Relationship with TypePool (Current Phase)

```
StringPool  ← strings
    │ StringId
SymbolPool ← names / scopes / SymbolKind
    │ SymbolId
TypePool   ← physical types (independent, disjoint)
```

> **SymbolPool does not know about TypePool.**
> **TypePool only borrows SymbolPool's lifetime.**
> **The two are combined via SymbolId / TypeId externally, never
> coupled internally.**

---

## 12. One-Sentence Summary

> **SymbolPool is the "source of truth" for the SystemVerilog
> frontend name system.**
> **It only tracks "does this name exist, at which scope, what kind."**
> **It knows nothing about types; TypePool's business is for later.**
