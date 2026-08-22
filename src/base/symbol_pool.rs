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

use crate::base::string_pool::{StringId, StringPool};
use crate::base::type_pool::TypeId;
use rustc_hash::FxHashMap;
use std::fmt;

// ============================================================================
// SymbolId
// ============================================================================

/// Symbol ID - globally unique identifier
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SymbolId(pub u32);

impl SymbolId {
    pub const INVALID: Self = SymbolId(u32::MAX);

    pub fn is_valid(&self) -> bool {
        self.0 != u32::MAX
    }
}

impl fmt::Display for SymbolId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "sym_{}", self.0)
    }
}

// ============================================================================
// SymbolKind - kinds of symbols
// ============================================================================

/// Symbol kind (used in early compilation stages)
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

#[derive(Debug)]
pub enum SymbolError {
    Redefinition,
    NotFound,
}

// ============================================================================
// SymbolData - symbol metadata
// ============================================================================

/// Symbol metadata (lightweight, contains only basic info)
#[derive(Debug, Clone, Copy)]
pub struct SymbolData {
    pub name_id: StringId,
    pub kind: SymbolKind,
    pub resolved: bool,
    pub type_id: Option<TypeId>,
}

impl SymbolData {
    pub fn new(name_id: StringId, kind: SymbolKind) -> Self {
        SymbolData { name_id, kind, resolved: false, type_id: None }
    }

    pub fn unknown(name_id: StringId) -> Self {
        SymbolData::new(name_id, SymbolKind::Unknown)
    }
}

// ============================================================================
// SymbolPool
// ============================================================================

/// Symbol pool
///
/// Features:
/// 1. Symbol interning: symbols with the same name share an ID
/// 2. Scope support: nested scopes
/// 3. Fast lookup: by name or ID
/// 4. Symbol traversal: iterate all symbols in current scope
/// 5. Integration with StringPool
pub struct SymbolPool<'a> {
    /// string pool (for retrieving symbol names)
    strings: &'a mut StringPool,

    /// map from symbol ID to data
    symbols: Vec<SymbolData>,

    /// map from name to symbol ID (for fast lookup)
    name_to_id: FxHashMap<StringId, SymbolId>,

    /// scope stack (each scope contains a list of symbol IDs)
    scopes: Vec<Vec<SymbolId>>,

    /// current scope name-to-ID map (for fast duplicate detection)
    scope_names: FxHashMap<StringId, SymbolId>,
}

impl<'a> SymbolPool<'a> {
    /// Create a new symbol pool
    pub fn new(strings: &'a mut StringPool) -> Self {
        SymbolPool {
            strings,
            symbols: Vec::with_capacity(1024),
            name_to_id: FxHashMap::default(),
            scopes: vec![Vec::with_capacity(256)], // global scope
            scope_names: FxHashMap::default(),
        }
    }

    // ========================================================================
    // Symbol creation
    // ========================================================================

    /// Create a new symbol (in the current scope)
    pub fn create_symbol(&mut self, name: &str, kind: SymbolKind) -> SymbolId {
        let name_id = self.strings.intern(name);
        self.create_symbol_with_id(name_id, kind)
    }

    /// Create a symbol using an existing StringId
    pub fn create_symbol_with_id(
        &mut self,
        name_id: StringId,
        kind: SymbolKind,
    ) -> SymbolId {
        // check if the same name already exists in current scope
        if let Some(&existing) = self.scope_names.get(&name_id) {
            // could report duplicate symbol error, but just return
            // existing one for now
            return existing;
        }

        let id = SymbolId(self.symbols.len() as u32);
        let data = SymbolData::new(name_id, kind);

        self.symbols.push(data);
        self.name_to_id.insert(name_id, id);

        // add to current scope
        if let Some(scope) = self.scopes.last_mut() {
            scope.push(id);
            // important: sync scope_names
            self.scope_names.insert(name_id, id);
        }

        id
    }

    /// Create a symbol of unknown kind
    pub fn create_unknown_symbol(&mut self, name: &str) -> SymbolId {
        self.create_symbol(name, SymbolKind::Unknown)
    }

    /// Intern a string as a symbol: return existing SymbolId if
    /// the name already exists, otherwise create a new symbol
    pub fn intern(&mut self, name: &str, kind: SymbolKind) -> SymbolId {
        if let Some(id) = self.lookup_no_intern(name) {
            id // same-name symbol already exists, return it
        } else {
            self.create_symbol(name, kind) // does not exist, create new
        }
    }

    // ------------------------------------------------------------
    // Define a type name (typedef)
    // ------------------------------------------------------------
    pub fn define_type(
        &mut self,
        name_id: StringId,
        ty: TypeId,
    ) -> Result<SymbolId, SymbolError> {
        // check duplicate in current scope
        if self.lookup_current_scope_by_id(name_id).is_some() {
            return Err(SymbolError::Redefinition);
        }

        let sym = self.create_symbol_with_id(name_id, SymbolKind::Type);
        if let Some(data) = self.symbols.get_mut(sym.0 as usize) {
            data.type_id = Some(ty);
        }
        Ok(sym)
    }

    // ------------------------------------------------------------
    // Look up a type name
    // ------------------------------------------------------------
    pub fn lookup_type(&self, name_id: StringId) -> Option<TypeId> {
        self.lookup_by_id(name_id)
            .and_then(|sym| self.symbols.get(sym.0 as usize))
            .and_then(|data| data.type_id)
    }

    // ------------------------------------------------------------
    // Get the type bound to a symbol (for elaboration)
    // ------------------------------------------------------------
    pub fn get_type(&self, sym: SymbolId) -> Option<TypeId> {
        self.symbols.get(sym.0 as usize).and_then(|data| data.type_id)
    }

    // ------------------------------------------------------------
    // Type parameter
    // ------------------------------------------------------------
    pub fn define_type_param(
        &mut self,
        name_id: StringId,
        default: Option<TypeId>,
    ) -> SymbolId {
        let sym = self.create_symbol_with_id(name_id, SymbolKind::TypeParam);
        if let Some(ty) = default {
            if let Some(data) = self.symbols.get_mut(sym.0 as usize) {
                data.type_id = Some(ty);
            }
        }
        sym
    }

    // ========================================================================
    // Symbol lookup
    // ========================================================================

    /// Look up a symbol by name (in current scope and ancestor scopes)
    pub fn lookup(&mut self, name: &str) -> Option<SymbolId> {
        let name_id = self.strings.intern(name);
        self.lookup_by_id(name_id)
    }

    /// Pure lookup (no interning)
    pub fn lookup_no_intern(&self, name: &str) -> Option<SymbolId> {
        // need StringPool to provide a get_id method
        let name_id = self.strings.get_id(name)?;
        self.lookup_by_id(name_id)
    }

    /// Look up a symbol by StringId
    pub fn lookup_by_id(&self, name_id: StringId) -> Option<SymbolId> {
        // first, check the fast map of current scope
        if let Some(&id) = self.scope_names.get(&name_id) {
            return Some(id);
        }

        // if not found in current scope, walk ancestors (innermost first)
        for scope in self.scopes.iter().rev().skip(1) {
            for &id in scope {
                if let Some(data) = self.symbols.get(id.0 as usize) {
                    if data.name_id == name_id {
                        return Some(id);
                    }
                }
            }
        }

        None
    }

    /// Look up within the current scope only (excludes ancestors)
    pub fn lookup_current_scope(&mut self, name: &str) -> Option<SymbolId> {
        let name_id = self.strings.intern(name);
        // use scope_names directly, it already tracks the current scope
        self.scope_names.get(&name_id).copied()
    }

    /// Lookup in current scope by StringId (no intern, &self only).
    /// Avoids borrow conflict when caller already holds a StringId.
    pub fn lookup_current_scope_by_id(
        &self,
        name_id: StringId,
    ) -> Option<SymbolId> {
        self.scope_names.get(&name_id).copied()
    }

    /// Get symbol data
    pub fn get(&self, id: SymbolId) -> Option<&SymbolData> {
        self.symbols.get(id.0 as usize)
    }

    /// Get symbol name
    pub fn get_name(&self, id: SymbolId) -> &str {
        self.symbols
            .get(id.0 as usize)
            .and_then(|data| Some(self.strings.get(data.name_id)))
            .unwrap_or("")
    }

    /// Get the name ID of a symbol
    pub fn get_name_id(&self, id: SymbolId) -> Option<StringId> {
        self.symbols.get(id.0 as usize).map(|data| data.name_id)
    }

    pub fn set_type(&mut self, sym: SymbolId, ty: TypeId) {
        if let Some(data) = self.symbols.get_mut(sym.0 as usize) {
            data.type_id = Some(ty);
            data.resolved = true;
        }
    }

    // ========================================================================
    // Scope management
    // ========================================================================

    /// Enter a new scope
    pub fn push_scope(&mut self) {
        self.scopes.push(Vec::with_capacity(64));
        // important: on entering a new scope, clear the current
        // scope's fast map because the new scope is empty
        self.scope_names.clear();
        // note: the new scope has no symbols yet, so scope_names
        // should be empty; previous scope_names may still hold
        // old-scope symbols, so we must clear
    }

    /// Leave the current scope (return to parent)
    pub fn pop_scope(&mut self) -> Option<Vec<SymbolId>> {
        if self.scopes.len() <= 1 {
            return None; // cannot leave global scope
        }

        let scope = self.scopes.pop()?;

        // rebuild current scope's scope_names
        self.rebuild_scope_names();

        Some(scope)
    }

    /// Rebuild the current scope's fast map
    fn rebuild_scope_names(&mut self) {
        self.scope_names.clear();
        if let Some(scope) = self.scopes.last() {
            for &id in scope {
                if let Some(data) = self.symbols.get(id.0 as usize) {
                    self.scope_names.insert(data.name_id, id);
                }
            }
        }
    }

    /// Get current scope depth
    pub fn scope_depth(&self) -> usize {
        self.scopes.len()
    }

    /// Get all symbols in the current scope
    pub fn current_scope_symbols(&self) -> &[SymbolId] {
        self.scopes.last().map(|s| s.as_slice()).unwrap_or(&[])
    }

    // ========================================================================
    // Symbol operations
    // ========================================================================

    /// Set the kind of a symbol
    pub fn set_kind(&mut self, id: SymbolId, kind: SymbolKind) {
        if let Some(data) = self.symbols.get_mut(id.0 as usize) {
            data.kind = kind;
        }
    }

    /// Mark a symbol as resolved
    pub fn mark_resolved(&mut self, id: SymbolId) {
        if let Some(data) = self.symbols.get_mut(id.0 as usize) {
            data.resolved = true;
        }
    }

    /// Check if a symbol has been resolved
    pub fn is_resolved(&self, id: SymbolId) -> bool {
        self.symbols
            .get(id.0 as usize)
            .map(|data| data.resolved)
            .unwrap_or(false)
    }

    /// Rename a symbol (use with caution)
    pub fn rename(&mut self, id: SymbolId, new_name: &str) -> bool {
        let new_name_id = self.strings.intern(new_name);

        if self.name_to_id.contains_key(&new_name_id) {
            return false;
        }

        if let Some(data) = self.symbols.get_mut(id.0 as usize) {
            let old_name_id = data.name_id;
            data.name_id = new_name_id;

            self.name_to_id.remove(&old_name_id);
            self.name_to_id.insert(new_name_id, id);

            // only update the current scope's fast map
            self.scope_names.remove(&old_name_id);
            self.scope_names.insert(new_name_id, id);

            true
        } else {
            false
        }
    }

    // ========================================================================
    // Iteration and stats
    // ========================================================================

    /// Get total number of symbols
    pub fn num_symbols(&self) -> usize {
        self.symbols.len()
    }

    /// Iterator over all symbols
    pub fn iter(&self) -> impl Iterator<Item = &SymbolData> + '_ {
        self.symbols.iter()
    }

    /// Iterator over all (ID, data) pairs
    pub fn iter_with_ids(
        &self,
    ) -> impl Iterator<Item = (SymbolId, &SymbolData)> + '_ {
        self.symbols
            .iter()
            .enumerate()
            .map(|(id, data)| (SymbolId(id as u32), data))
    }

    /// Filter symbols by kind
    pub fn symbols_by_kind(&self, kind: SymbolKind) -> Vec<SymbolId> {
        self.symbols
            .iter()
            .enumerate()
            .filter_map(|(id, data)| {
                if data.kind == kind { Some(SymbolId(id as u32)) } else { None }
            })
            .collect()
    }

    /// Get the inner StringPool reference (for creating StringIds)
    pub fn strings(&mut self) -> &mut StringPool {
        self.strings
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_basic_symbol_creation() {
        let mut strings = StringPool::new();
        let mut symbols = SymbolPool::new(&mut strings);

        let x = symbols.create_symbol("x", SymbolKind::Variable);
        let y = symbols.create_symbol("y", SymbolKind::Variable);
        let z = symbols.create_symbol("z", SymbolKind::Variable);

        assert_eq!(symbols.num_symbols(), 3);
        assert_eq!(symbols.get_name(x), "x");
        assert_eq!(symbols.get_name(y), "y");
        assert_eq!(symbols.get_name(z), "z");
    }

    #[test]
    fn test_symbol_deduplication() {
        let mut strings = StringPool::new();
        let mut symbols = SymbolPool::new(&mut strings);

        let x1 = symbols.create_symbol("x", SymbolKind::Variable);
        let x2 = symbols.create_symbol("x", SymbolKind::Variable);

        assert_eq!(x1, x2);
        assert_eq!(symbols.num_symbols(), 1);
    }

    #[test]
    fn test_lookup() {
        let mut strings = StringPool::new();
        let mut symbols = SymbolPool::new(&mut strings);

        let x = symbols.create_symbol("x", SymbolKind::Variable);
        symbols.create_symbol("y", SymbolKind::Variable);

        assert_eq!(symbols.lookup("x"), Some(x));
        assert_eq!(symbols.lookup("z"), None);
    }

    #[test]
    fn test_scope_management() {
        let mut strings = StringPool::new();
        let mut symbols = SymbolPool::new(&mut strings);

        // create symbol x in global scope
        let global_x = symbols.create_symbol("x", SymbolKind::Variable);

        // enter a new scope
        symbols.push_scope();
        // create same-named x in current scope (shadowing)
        let local_x = symbols.create_symbol("x", SymbolKind::Variable);
        let local_y = symbols.create_symbol("y", SymbolKind::Variable);

        // current-scope lookup: should find local_x
        assert_eq!(symbols.lookup_current_scope("x"), Some(local_x));
        assert_eq!(symbols.lookup_current_scope("y"), Some(local_y));
        // verify that current-scope lookup does not return global_x
        assert_ne!(symbols.lookup_current_scope("x"), Some(global_x));

        // full lookup (including ancestors): should find local_x first
        assert_eq!(symbols.lookup("x"), Some(local_x));
        assert_ne!(global_x, local_x);

        // leave scope
        let popped = symbols.pop_scope().unwrap();
        assert_eq!(popped.len(), 2); // local_x and local_y

        // now looking up x should find the global one
        assert_eq!(symbols.lookup("x"), Some(global_x));
        assert_eq!(symbols.lookup("y"), None);
    }

    #[test]
    fn test_symbol_kind_and_resolution() {
        let mut strings = StringPool::new();
        let mut symbols = SymbolPool::new(&mut strings);

        let x = symbols.create_symbol("x", SymbolKind::Unknown);

        assert_eq!(symbols.get(x).unwrap().kind, SymbolKind::Unknown);
        assert!(!symbols.is_resolved(x));

        symbols.set_kind(x, SymbolKind::Variable);
        symbols.mark_resolved(x);

        assert_eq!(symbols.get(x).unwrap().kind, SymbolKind::Variable);
        assert!(symbols.is_resolved(x));
    }

    #[test]
    fn test_rename() {
        let mut strings = StringPool::new();
        let mut symbols = SymbolPool::new(&mut strings);

        let x = symbols.create_symbol("old_name", SymbolKind::Variable);

        // rename succeeds
        assert!(symbols.rename(x, "new_name"));
        assert_eq!(symbols.get_name(x), "new_name");

        // rename fails (name already taken)
        symbols.create_symbol("taken", SymbolKind::Variable);
        assert!(!symbols.rename(x, "taken"));
    }

    #[test]
    fn test_symbols_by_kind() {
        let mut strings = StringPool::new();
        let mut symbols = SymbolPool::new(&mut strings);

        symbols.create_symbol("var1", SymbolKind::Variable);
        symbols.create_symbol("func1", SymbolKind::Function);
        symbols.create_symbol("var2", SymbolKind::Variable);
        symbols.create_symbol("type1", SymbolKind::Type);

        let vars = symbols.symbols_by_kind(SymbolKind::Variable);
        let funcs = symbols.symbols_by_kind(SymbolKind::Function);

        assert_eq!(vars.len(), 2);
        assert_eq!(funcs.len(), 1);
    }

    #[test]
    fn test_nested_scopes() {
        let mut strings = StringPool::new();
        let mut symbols = SymbolPool::new(&mut strings);

        // global scope
        let global_a = symbols.create_symbol("a", SymbolKind::Variable);

        // scope 1
        symbols.push_scope();
        let scope1_b = symbols.create_symbol("b", SymbolKind::Variable);

        // scope 2
        symbols.push_scope();
        let scope2_c = symbols.create_symbol("c", SymbolKind::Variable);

        assert_eq!(symbols.scope_depth(), 3);

        // from innermost: should find all symbols
        assert_eq!(symbols.lookup("c"), Some(scope2_c));
        assert_eq!(symbols.lookup("b"), Some(scope1_b));
        assert_eq!(symbols.lookup("a"), Some(global_a));

        // leave scope 2
        let popped = symbols.pop_scope().unwrap();
        assert_eq!(popped.len(), 1); // only c

        assert_eq!(symbols.scope_depth(), 2);

        // c should no longer be visible
        assert_eq!(symbols.lookup("c"), None);
        // b and a are still visible
        assert_eq!(symbols.lookup("b"), Some(scope1_b));
        assert_eq!(symbols.lookup("a"), Some(global_a));

        // leave scope 1
        let popped2 = symbols.pop_scope().unwrap();
        assert_eq!(popped2.len(), 1); // only b

        assert_eq!(symbols.scope_depth(), 1);

        // b and c are both invisible, only a remains
        assert_eq!(symbols.lookup("b"), None);
        assert_eq!(symbols.lookup("c"), None);
        assert_eq!(symbols.lookup("a"), Some(global_a));
    }
}

// ============================================================================
// Helper macros (optional)
// ============================================================================

/// Convenience macro for creating symbols (for fast prototyping)
#[macro_export]
macro_rules! sym {
    ($pool:expr, $name:literal) => {
        $pool.create_symbol($name, SymbolKind::Unknown)
    };
    ($pool:expr, $name:literal, $kind:expr) => {
        $pool.create_symbol($name, $kind)
    };
}

// Usage examples:
// let x = sym!(symbols, "x");
// let y = sym!(symbols, "y", SymbolKind::Variable);
