# TypePool Black-Box Contract (Final · Pure Type Perspective)

> **This document does not cover names, scopes, typedef, or
> SymbolPool.**
>
> **TypePool only answers one question:**
>
> **"What is the physical type structure for this TypeId?"**

---

## 1. Design Invariants (Immutable)

1. TypePool only describes **physical type structure**
2. TypePool does not manage names
3. TypePool does not manage scopes
4. TypePool does not care about typedef / alias
5. Once registered, a type is never modified
6. The full creation API set is permanent
7. The full query API set is permanent
8. Downstream modules (parse / elaborate / sim / synth) only call,
   never mutate

---

## 2. TypeId

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TypeId(pub u32);
```

### Semantics

- ✅ Lightweight, copyable
- ✅ O(1) comparison
- ✅ Usable as HashMap / HashSet key
- ❌ Does not own data
- ❌ Not stable across arena rebuilds

### Special Value

```rust
pub const INVALID: TypeId = TypeId(u32::MAX);
```

---

## 3. SvType (Complete Physical Type Set)

```rust
pub enum SvType {
    // ===== Built-in scalar types =====
    Bit(VectorSpec),
    Byte(VectorSpec),
    ShortInt(VectorSpec),
    Int(VectorSpec),
    LongInt(VectorSpec),
    Logic(VectorSpec),
    Reg(VectorSpec),
    Wire(VectorSpec),
    Integer(VectorSpec),
    Time(VectorSpec),
    Real,
    ShortReal,
    String,
    Void,
    Chandle,
    Event,
    Mailbox,
    Semaphore,

    // ===== Composite types =====
    Struct(StructData),
    Union(UnionData),
    Enum(EnumData),
    Class(ClassData),
    Interface(InterfaceData),
    Modport(ModportData),
    Program(ProgramData),

    // ===== Array types =====
    PackedArray(PackedArrayData),
    UnpackedArray(UnpackedArrayData),
    DynamicArray(DynamicArrayData),
    AssociativeArray(AssociativeArrayData),
    Queue(QueueData),

    // ===== Subroutines =====
    Function(FunctionData),
    Task(TaskData),

    // ===== Simulation abstractions =====
    VirtualInterface(VirtualInterfaceData),
}
```

---

## 4. Auxiliary Structures (Pure Data)

```rust
pub struct VectorSpec {
    pub signed: bool,
    pub msb: i64,
    pub lsb: i64,
}

pub struct ArrayRange {
    pub msb: i64,
    pub lsb: i64,
}

pub struct StructField {
    pub name: SymbolId,   // field identifier only, no name semantics
    pub ty: TypeId,
}

pub struct StructData {
    pub fields: Vec<StructField>,
    pub packed: bool,
}

pub struct UnionData {
    pub fields: Vec<StructField>,
    pub packed: bool,
}

pub struct EnumValue {
    pub name: SymbolId,
    pub value: Option<i64>,
}

pub struct EnumData {
    pub base_type: TypeId,
    pub values: Vec<EnumValue>,
    pub packed: bool,
}

pub struct PackedArrayData {
    pub element_type: TypeId,
    pub msb: i64,
    pub lsb: i64,
}

pub struct UnpackedArrayData {
    pub element_type: TypeId,
    pub ranges: Vec<ArrayRange>,
}

pub struct DynamicArrayData {
    pub element_type: TypeId,
}

pub struct AssociativeArrayData {
    pub element_type: TypeId,
    pub index_type: Option<TypeId>,
}

pub struct QueueData {
    pub element_type: TypeId,
}

pub struct ClassData {
    pub fields: Vec<StructField>,
}

pub struct InterfaceData {
    pub ports: Vec<StructField>,
}

pub struct ModportData {
    pub ports: Vec<StructField>,
}

pub struct ProgramData {
    pub ports: Vec<StructField>,
}

pub struct FunctionData {
    pub return_type: TypeId,
    pub params: Vec<StructField>,
}

pub struct TaskData {
    pub params: Vec<StructField>,
}

pub struct VirtualInterfaceData {
    pub interface: TypeId,
}
```

---

## 5. TypePool Internal Structure

```rust
pub struct TypePool<'a> {
    _arena: &'a DroplessArena,
    pub(crate) symbols: &'a mut SymbolPool<'a>, // lifetime anchor only
    types: Vec<SvType>,
    type_to_id: FxHashMap<SvType, TypeId>,
    builtins: FxHashMap<BuiltinType, TypeId>,
}
```

---

## 6. Creation API (Complete)

```rust
impl<'a> TypePool<'a> {
    pub fn new(arena: &'a DroplessArena, symbols: &'a mut SymbolPool<'a>) -> Self;

    // ---- Built-in types ----
    pub fn builtin(&self, kind: BuiltinType) -> TypeId;
    pub fn bit(&self) -> TypeId;
    pub fn logic(&self) -> TypeId;
    pub fn int(&self) -> TypeId;
    pub fn string(&self) -> TypeId;
    pub fn real(&self) -> TypeId;
    pub fn void(&self) -> TypeId;

    // ---- Composite types ----
    pub fn create_struct(&mut self, fields: Vec<StructField>, packed: bool) -> TypeId;
    pub fn create_union(&mut self, fields: Vec<StructField>, packed: bool) -> TypeId;
    pub fn create_enum(&mut self, base_type: TypeId, values: Vec<EnumValue>, packed: bool) -> TypeId;
    pub fn create_class(&mut self, fields: Vec<StructField>) -> TypeId;
    pub fn create_interface(&mut self, ports: Vec<StructField>) -> TypeId;
    pub fn create_modport(&mut self, ports: Vec<StructField>) -> TypeId;
    pub fn create_program(&mut self, ports: Vec<StructField>) -> TypeId;

    // ---- Array types ----
    pub fn create_packed_array(&mut self, element_type: TypeId, msb: i64, lsb: i64) -> TypeId;
    pub fn create_unpacked_array(&mut self, element_type: TypeId, ranges: Vec<ArrayRange>) -> TypeId;
    pub fn create_dynamic_array(&mut self, element_type: TypeId) -> TypeId;
    pub fn create_associative_array(&mut self, element_type: TypeId, index_type: Option<TypeId>) -> TypeId;
    pub fn create_queue(&mut self, element_type: TypeId) -> TypeId;

    // ---- Subroutines ----
    pub fn create_function(&mut self, return_type: TypeId, params: Vec<StructField>) -> TypeId;
    pub fn create_task(&mut self, params: Vec<StructField>) -> TypeId;

    // ---- Simulation abstractions ----
    pub fn create_virtual_interface(&mut self, interface: TypeId) -> TypeId;
}
```

---

## 7. Query API (Read-Only)

```rust
impl<'a> TypePool<'a> {
    pub fn get_type(&self, id: TypeId) -> &SvType;
    pub fn num_types(&self) -> usize;
}
```

---

## 8. Performance Characteristics

| Operation | Complexity |
|-----------|------------|
| Type creation | O(1) (cache hit) |
| Type query | O(1) |
| Type deduplication | O(1) |
| Memory layout | Contiguous, cache-friendly |

---

## 9. Prohibitions (Architecture Red Lines)

- ❌ Do not introduce name resolution in TypePool
- ❌ Do not introduce scopes in TypePool
- ❌ Do not introduce typedef / alias in TypePool
- ❌ Do not modify registered types
- ❌ Do not delete types
- ❌ Do not add "semantic judgement" methods (e.g. is_four_state)

---

## 10. One-Sentence Summary

> **TypePool is the "physical fact repository" of the SystemVerilog
> type system.**
> **It does not care about names, scopes, or semantics.**
> **It only guarantees: the same physical structure always maps to the
> same TypeId.**
