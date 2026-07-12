# TypePool 黑盒契约（最终版 · 纯类型视角）

> **本文档不涉及名字、作用域、typedef、SymbolPool。**
>
> **TypePool 只回答一个问题：**
>
> **“这个 TypeId 对应的物理类型结构是什么？”**

---

## 一、设计不变式（Immutable）

1. TypePool 只描述**类型的物理结构**
2. TypePool 不管理名字
3. TypePool 不管理作用域
4. TypePool 不关心 typedef / alias
5. 类型一旦注册，永不修改
6. 所有创建 API 集合永久不变
7. 所有查询 API 集合永久不变
8. 后续模块（parse / elaborate / sim / synth）只调用，不修改

---

## 二、TypeId

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TypeId(pub u32);
```

### 语义

- ✅ 轻量级、可复制
- ✅ O(1) 比较
- ✅ 可作为 `HashMap / HashSet` 的 Key
- ❌ 不拥有数据
- ❌ 不保证跨 Arena 稳定

### 特殊值

```rust
pub const INVALID: TypeId = TypeId(u32::MAX);
```

---

## 三、SvType（物理类型全集）

```rust
pub enum SvType {
    // ===== 内置标量类型 =====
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

    // ===== 复合类型 =====
    Struct(StructData),
    Union(UnionData),
    Enum(EnumData),
    Class(ClassData),
    Interface(InterfaceData),
    Modport(ModportData),
    Program(ProgramData),

    // ===== 数组类型 =====
    PackedArray(PackedArrayData),
    UnpackedArray(UnpackedArrayData),
    DynamicArray(DynamicArrayData),
    AssociativeArray(AssociativeArrayData),
    Queue(QueueData),

    // ===== 子程序 =====
    Function(FunctionData),
    Task(TaskData),

    // ===== 仿真抽象 =====
    VirtualInterface(VirtualInterfaceData),
}
```

---

## 四、辅助结构（纯数据）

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
    pub name: SymbolId,   // 仅作为字段标识，不承载名字语义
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

## 五、TypePool 内部结构

```rust
pub struct TypePool<'a> {
    _arena: &'a DroplessArena,
    pub(crate) symbols: &'a mut SymbolPool<'a>, // 生命周期锚点，不使用语义
    types: Vec<SvType>,
    type_to_id: FxHashMap<SvType, TypeId>,
    builtins: FxHashMap<BuiltinType, TypeId>,
}
```

---

## 六、创建 API（全集）

```rust
impl<'a> TypePool<'a> {
    pub fn new(arena: &'a DroplessArena, symbols: &'a mut SymbolPool<'a>) -> Self;

    // ---- 内置类型 ----
    pub fn builtin(&self, kind: BuiltinType) -> TypeId;
    pub fn bit(&self) -> TypeId;
    pub fn logic(&self) -> TypeId;
    pub fn int(&self) -> TypeId;
    pub fn string(&self) -> TypeId;
    pub fn real(&self) -> TypeId;
    pub fn void(&self) -> TypeId;

    // ---- 复合类型 ----
    pub fn create_struct(&mut self, fields: Vec<StructField>, packed: bool) -> TypeId;
    pub fn create_union(&mut self, fields: Vec<StructField>, packed: bool) -> TypeId;
    pub fn create_enum(&mut self, base_type: TypeId, values: Vec<EnumValue>, packed: bool) -> TypeId;
    pub fn create_class(&mut self, fields: Vec<StructField>) -> TypeId;
    pub fn create_interface(&mut self, ports: Vec<StructField>) -> TypeId;
    pub fn create_modport(&mut self, ports: Vec<StructField>) -> TypeId;
    pub fn create_program(&mut self, ports: Vec<StructField>) -> TypeId;

    // ---- 数组类型 ----
    pub fn create_packed_array(&mut self, element_type: TypeId, msb: i64, lsb: i64) -> TypeId;
    pub fn create_unpacked_array(&mut self, element_type: TypeId, ranges: Vec<ArrayRange>) -> TypeId;
    pub fn create_dynamic_array(&mut self, element_type: TypeId) -> TypeId;
    pub fn create_associative_array(&mut self, element_type: TypeId, index_type: Option<TypeId>) -> TypeId;
    pub fn create_queue(&mut self, element_type: TypeId) -> TypeId;

    // ---- 子程序 ----
    pub fn create_function(&mut self, return_type: TypeId, params: Vec<StructField>) -> TypeId;
    pub fn create_task(&mut self, params: Vec<StructField>) -> TypeId;

    // ---- 仿真抽象 ----
    pub fn create_virtual_interface(&mut self, interface: TypeId) -> TypeId;
}
```

---

## 七、查询 API（只读）

```rust
impl<'a> TypePool<'a> {
    pub fn get_type(&self, id: TypeId) -> &SvType;
    pub fn num_types(&self) -> usize;
}
```

---

## 八、性能特征

| 操作 | 复杂度 |
|----|----|
| 类型创建 | O(1)（命中缓存） |
| 类型查询 | O(1) |
| 类型去重 | O(1) |
| 内存布局 | 连续、缓存友好 |

---

## 九、禁止事项（架构红线）

- ❌ 禁止在 TypePool 中引入名字解析
- ❌ 禁止在 TypePool 中引入作用域
- ❌ 禁止在 TypePool 中引入 typedef / alias
- ❌ 禁止修改已注册类型
- ❌ 禁止删除类型
- ❌ 禁止添加“语义判断”方法（如 is_four_state）

---

## 十、一句话总结

> **TypePool 是 SystemVerilog 类型系统的“物理事实仓库”。**
>
> **它不关心名字，不关心作用域，不关心语义。**
>
> **它只保证：同一个物理结构，永远对应同一个 TypeId。**

