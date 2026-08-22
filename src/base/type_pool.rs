// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu & HDLSim Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later
//
// This file is part of hdl_sim.
//
// hdl_sim is free software: you can redistribute it and/or modify
// it under the terms of the GNU Affero General Public License as
// published by the Free Software Foundation, either version 3 of
// the License, or (at your option) any later version.
//
// hdl_sim is also available under a commercial license.
// See COMMERCIAL-LICENSE.md for details.
// For commercial licensing inquiries, please contact the author.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
// GNU Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! SystemVerilog type pool (physical type repository)
//!
//! # Design contract (Immutable)
//!
//! - TypePool only describes the "physical structure of a type"
//! - TypePool does not manage names, scopes, or visibility
//! - TypePool does not distinguish builtin / user-defined
//! - TypePool does not care about typedef / alias (SymbolPool handles that)
//! - Once a type is registered, it is never modified
//! - All query operations are O(1)
//!
//! # Dependencies
//!
//! ```text
//! SymbolPool ──→ TypePool
//! Parser ──────→ TypePool
//! Elaborate ───→ TypePool
//! Sim / Synth ──→ TypePool
//! ```
//!
//! TypePool is the dependency; it is an owning struct (not bound to
//! an Arena, can be moved).

use crate::base::symbol_pool::SymbolId;
use rustc_hash::FxHashMap;
use std::fmt;

// ============================================================================
// TypeId — type handle
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TypeId(pub u32);

impl TypeId {
    pub const INVALID: Self = TypeId(u32::MAX);

    pub fn is_valid(&self) -> bool {
        self.0 != u32::MAX
    }
}

impl fmt::Display for TypeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ty_{}", self.0)
    }
}

// ============================================================================
// Vector specification
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VectorSpec {
    pub signed: bool,
    pub msb: i64,
    pub lsb: i64,
}

impl VectorSpec {
    pub fn new(signed: bool, width: u64) -> Self {
        Self { signed, msb: (width - 1) as i64, lsb: 0 }
    }

    pub fn width(&self) -> u64 {
        if self.msb >= self.lsb {
            (self.msb - self.lsb + 1) as u64
        } else {
            (self.lsb - self.msb + 1) as u64
        }
    }
}

impl Default for VectorSpec {
    fn default() -> Self {
        Self::new(false, 1)
    }
}

// ============================================================================
// Array range
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ArrayRange {
    pub msb: i64,
    pub lsb: i64,
}

impl ArrayRange {
    pub fn size(&self) -> u64 {
        if self.msb >= self.lsb {
            (self.msb - self.lsb + 1) as u64
        } else {
            (self.lsb - self.msb + 1) as u64
        }
    }
}

// ============================================================================
// Struct / Union / Enum
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StructField {
    pub name: SymbolId,
    pub ty: TypeId,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StructData {
    pub fields: Vec<StructField>,
    pub packed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct UnionData {
    pub fields: Vec<StructField>,
    pub packed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EnumValue {
    pub name: SymbolId,
    pub value: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EnumData {
    pub base_type: TypeId,
    pub values: Vec<EnumValue>,
    pub packed: bool,
}

// ============================================================================
// Array types
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PackedArrayData {
    pub element_type: TypeId,
    pub msb: i64,
    pub lsb: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct UnpackedArrayData {
    pub element_type: TypeId,
    pub ranges: Vec<ArrayRange>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DynamicArrayData {
    pub element_type: TypeId,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AssociativeArrayData {
    pub element_type: TypeId,
    pub index_type: Option<TypeId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct QueueData {
    pub element_type: TypeId,
}

// ============================================================================
// Object-oriented / hierarchical types
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ClassData {
    pub fields: Vec<StructField>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct InterfaceData {
    pub ports: Vec<StructField>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ModportData {
    pub ports: Vec<StructField>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ProgramData {
    pub ports: Vec<StructField>,
}

// ============================================================================
// Subroutine types
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FunctionData {
    pub return_type: TypeId,
    pub params: Vec<StructField>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TaskData {
    pub params: Vec<StructField>,
}

// ============================================================================
// Abstract / simulation types
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VirtualInterfaceData {
    pub interface: TypeId,
}

// ============================================================================
// SvType — complete physical type enum
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SvType {
    // ===== Built-in types =====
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

// ============================================================================
// TypePool — physical type repository
// ============================================================================

#[derive(Debug)]
pub struct TypePool {
    // Type storage (append-only)
    types: Vec<SvType>,

    // Type deduplication
    type_to_id: FxHashMap<SvType, TypeId>,

    // Builtin type fast access
    builtins: FxHashMap<BuiltinType, TypeId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BuiltinType {
    Bit,
    Byte,
    ShortInt,
    Int,
    LongInt,
    Logic,
    Reg,
    Wire,
    Integer,
    Time,
    Real,
    ShortReal,
    String,
    Void,
    Chandle,
    Event,
    Mailbox,
    Semaphore,
}

impl TypePool {
    pub fn new() -> Self {
        let mut pool = Self {
            types: Vec::with_capacity(512),
            type_to_id: FxHashMap::default(),
            builtins: FxHashMap::default(),
        };
        pool.register_builtins();
        pool
    }

    // ------------------------------------------------------------------------
    // Built-in type registration
    // ------------------------------------------------------------------------

    fn register_builtins(&mut self) {
        macro_rules! builtin {
            ($enum:ident, $ty:expr) => {
                let id = self.intern_type($ty);
                self.builtins.insert(BuiltinType::$enum, id);
            };
        }

        builtin!(Bit, SvType::Bit(VectorSpec::default()));
        builtin!(Byte, SvType::Byte(VectorSpec::default()));
        builtin!(ShortInt, SvType::ShortInt(VectorSpec::default()));
        builtin!(Int, SvType::Int(VectorSpec::default()));
        builtin!(LongInt, SvType::LongInt(VectorSpec::default()));
        builtin!(Logic, SvType::Logic(VectorSpec::default()));
        builtin!(Reg, SvType::Reg(VectorSpec::default()));
        builtin!(Wire, SvType::Wire(VectorSpec::default()));
        builtin!(Integer, SvType::Integer(VectorSpec::default()));
        builtin!(Time, SvType::Time(VectorSpec::default()));
        builtin!(Real, SvType::Real);
        builtin!(ShortReal, SvType::ShortReal);
        builtin!(String, SvType::String);
        builtin!(Void, SvType::Void);
        builtin!(Chandle, SvType::Chandle);
        builtin!(Event, SvType::Event);
        builtin!(Mailbox, SvType::Mailbox);
        builtin!(Semaphore, SvType::Semaphore);
    }

    // ------------------------------------------------------------------------
    // Type interning (single entry point)
    // ------------------------------------------------------------------------

    pub fn intern_type(&mut self, ty: SvType) -> TypeId {
        if let Some(&id) = self.type_to_id.get(&ty) {
            return id;
        }
        let id = TypeId(self.types.len() as u32);
        self.type_to_id.insert(ty.clone(), id);
        self.types.push(ty);
        id
    }

    // ------------------------------------------------------------------------
    // Built-in type access
    // ------------------------------------------------------------------------

    pub fn builtin(&self, kind: BuiltinType) -> TypeId {
        *self.builtins.get(&kind).unwrap()
    }

    pub fn bit(&self) -> TypeId {
        self.builtin(BuiltinType::Bit)
    }
    pub fn logic(&self) -> TypeId {
        self.builtin(BuiltinType::Logic)
    }
    pub fn int(&self) -> TypeId {
        self.builtin(BuiltinType::Int)
    }
    pub fn string(&self) -> TypeId {
        self.builtin(BuiltinType::String)
    }
    pub fn real(&self) -> TypeId {
        self.builtin(BuiltinType::Real)
    }
    pub fn void(&self) -> TypeId {
        self.builtin(BuiltinType::Void)
    }

    // ------------------------------------------------------------------------
    // Composite type creation
    // ------------------------------------------------------------------------

    pub fn create_struct(
        &mut self,
        fields: Vec<StructField>,
        packed: bool,
    ) -> TypeId {
        self.intern_type(SvType::Struct(StructData { fields, packed }))
    }

    pub fn create_union(
        &mut self,
        fields: Vec<StructField>,
        packed: bool,
    ) -> TypeId {
        self.intern_type(SvType::Union(UnionData { fields, packed }))
    }

    pub fn create_enum(
        &mut self,
        base_type: TypeId,
        values: Vec<EnumValue>,
        packed: bool,
    ) -> TypeId {
        self.intern_type(SvType::Enum(EnumData { base_type, values, packed }))
    }

    pub fn create_class(&mut self, fields: Vec<StructField>) -> TypeId {
        self.intern_type(SvType::Class(ClassData { fields }))
    }

    pub fn create_interface(&mut self, ports: Vec<StructField>) -> TypeId {
        self.intern_type(SvType::Interface(InterfaceData { ports }))
    }

    pub fn create_modport(&mut self, ports: Vec<StructField>) -> TypeId {
        self.intern_type(SvType::Modport(ModportData { ports }))
    }

    pub fn create_program(&mut self, ports: Vec<StructField>) -> TypeId {
        self.intern_type(SvType::Program(ProgramData { ports }))
    }

    // ------------------------------------------------------------------------
    // Array type creation
    // ------------------------------------------------------------------------

    pub fn create_packed_array(
        &mut self,
        element_type: TypeId,
        msb: i64,
        lsb: i64,
    ) -> TypeId {
        self.intern_type(SvType::PackedArray(PackedArrayData {
            element_type,
            msb,
            lsb,
        }))
    }

    pub fn create_unpacked_array(
        &mut self,
        element_type: TypeId,
        ranges: Vec<ArrayRange>,
    ) -> TypeId {
        self.intern_type(SvType::UnpackedArray(UnpackedArrayData {
            element_type,
            ranges,
        }))
    }

    pub fn create_dynamic_array(&mut self, element_type: TypeId) -> TypeId {
        self.intern_type(SvType::DynamicArray(DynamicArrayData {
            element_type,
        }))
    }

    pub fn create_associative_array(
        &mut self,
        element_type: TypeId,
        index_type: Option<TypeId>,
    ) -> TypeId {
        self.intern_type(SvType::AssociativeArray(AssociativeArrayData {
            element_type,
            index_type,
        }))
    }

    pub fn create_queue(&mut self, element_type: TypeId) -> TypeId {
        self.intern_type(SvType::Queue(QueueData { element_type }))
    }

    // ------------------------------------------------------------------------
    // Subroutine types
    // ------------------------------------------------------------------------

    pub fn create_function(
        &mut self,
        return_type: TypeId,
        params: Vec<StructField>,
    ) -> TypeId {
        self.intern_type(SvType::Function(FunctionData { return_type, params }))
    }

    pub fn create_task(&mut self, params: Vec<StructField>) -> TypeId {
        self.intern_type(SvType::Task(TaskData { params }))
    }

    // ------------------------------------------------------------------------
    // Simulation abstract types
    // ------------------------------------------------------------------------

    pub fn create_virtual_interface(&mut self, interface: TypeId) -> TypeId {
        self.intern_type(SvType::VirtualInterface(VirtualInterfaceData {
            interface,
        }))
    }

    // ------------------------------------------------------------------------
    // Read-only queries (never mutated)
    // ------------------------------------------------------------------------

    pub fn get_type(&self, id: TypeId) -> &SvType {
        &self.types[id.0 as usize]
    }

    pub fn num_types(&self) -> usize {
        self.types.len()
    }

    pub fn time(&self) -> TypeId {
        self.builtin(BuiltinType::Time)
    }

    pub fn shortreal(&self) -> TypeId {
        self.builtin(BuiltinType::ShortReal)
    }

    pub fn chandle(&self) -> TypeId {
        self.builtin(BuiltinType::Chandle)
    }

    pub fn event(&self) -> TypeId {
        self.builtin(BuiltinType::Event)
    }

    pub fn mailbox(&self) -> TypeId {
        self.builtin(BuiltinType::Mailbox)
    }

    pub fn semaphore(&self) -> TypeId {
        self.builtin(BuiltinType::Semaphore)
    }

    // Add reg and wire builtin access if missing:
    pub fn reg(&self) -> TypeId {
        self.builtin(BuiltinType::Reg)
    }

    pub fn wire(&self) -> TypeId {
        self.builtin(BuiltinType::Wire)
    }

    // --------------------------------------------------------------------
    // 4-state query (value + x_mask layout needs this)
    // --------------------------------------------------------------------

    /// Whether a type carries 4-state values (X/Z).
    /// 4-state types need value + x_mask; 2-state only need value.
    pub fn is_4state(&self, id: TypeId) -> bool {
        match &self.types[id.0 as usize] {
            // Pure 4-state scalar/vector types
            SvType::Logic(_)
            | SvType::Reg(_)
            | SvType::Wire(_)
            | SvType::Integer(_)
            | SvType::Time(_)
            | SvType::Event => true,
            // 2-state scalar/vector types
            SvType::Bit(_)
            | SvType::Byte(_)
            | SvType::ShortInt(_)
            | SvType::Int(_)
            | SvType::LongInt(_)
            | SvType::Real
            | SvType::ShortReal
            | SvType::String
            | SvType::Void
            | SvType::Chandle
            | SvType::Mailbox
            | SvType::Semaphore => false,
            // Aggregates: 4-state if element/field is 4-state
            SvType::PackedArray(d) => self.is_4state(d.element_type),
            SvType::UnpackedArray(d) => self.is_4state(d.element_type),
            SvType::DynamicArray(d) => self.is_4state(d.element_type),
            SvType::AssociativeArray(d) => self.is_4state(d.element_type),
            SvType::Queue(d) => self.is_4state(d.element_type),
            SvType::Struct(d) => d.fields.iter().any(|f| self.is_4state(f.ty)),
            SvType::Union(d) => d.fields.iter().any(|f| self.is_4state(f.ty)),
            // Others (Class/Interface/Enum/Function/...): conservative
            _ => true,
        }
    }
}

impl Default for TypePool {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Tests (verifying interning and basic structure only)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_builtin_types() {
        let types = TypePool::new();

        assert!(types.bit().is_valid());
        assert!(types.logic().is_valid());
        assert!(types.int().is_valid());
    }

    #[test]
    fn test_type_dedup() {
        let mut types = TypePool::new();

        let t1 = types.create_struct(vec![], false);
        let t2 = types.create_struct(vec![], false);
        assert_eq!(t1, t2);
    }

    #[test]
    fn test_is_4state() {
        let types = TypePool::new();
        assert!(types.is_4state(types.logic()));
        assert!(types.is_4state(types.reg()));
        assert!(!types.is_4state(types.bit()));
        assert!(!types.is_4state(types.int()));
    }
}
