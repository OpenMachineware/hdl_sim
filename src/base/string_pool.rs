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

use rustc_hash::FxHashMap;
use std::hash::Hash;

// ============================================================================
// StringId
// ============================================================================

/// String ID - lightweight handle
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StringId(pub u32);

impl StringId {
    pub const INVALID: Self = StringId(u32::MAX);

    pub fn is_valid(&self) -> bool {
        self.0 != u32::MAX
    }
}

// ============================================================================
// StringPool
// ============================================================================

/// String interning pool (owning, no Arena dependency).
///
/// Features:
/// 1. String interning: identical strings share one ID
/// 2. O(1) comparison via StringId
/// 3. Owns its storage (Vec<String>), can be moved freely
pub struct StringPool {
    /// content -> ID
    map: FxHashMap<String, StringId>,

    /// ID -> content
    strings: Vec<String>,
}

impl StringPool {
    pub fn new() -> Self {
        StringPool {
            map: FxHashMap::default(),
            strings: Vec::with_capacity(1024),
        }
    }

    /// Intern a &str. Returns existing ID if present.
    #[inline]
    pub fn intern(&mut self, s: &str) -> StringId {
        if let Some(&id) = self.map.get(s) {
            return id;
        }
        let id = StringId(self.strings.len() as u32);
        let owned = String::from(s);
        self.map.insert(owned.clone(), id);
        self.strings.push(owned);
        id
    }

    /// Intern a String (consumes ownership).
    #[inline]
    pub fn intern_string(&mut self, s: String) -> StringId {
        if let Some(&id) = self.map.get(&s) {
            return id;
        }
        let id = StringId(self.strings.len() as u32);
        self.map.insert(s.clone(), id);
        self.strings.push(s);
        id
    }

    /// Lookup without interning.
    #[inline]
    pub fn get_id(&self, s: &str) -> Option<StringId> {
        self.map.get(s).copied()
    }

    /// Get string content. Returns &str bound to &self.
    #[inline]
    pub fn get(&self, id: StringId) -> &str {
        &self.strings[id.0 as usize]
    }

    #[inline]
    pub fn try_get(&self, id: StringId) -> Option<&str> {
        self.strings.get(id.0 as usize).map(|s| s.as_str())
    }

    #[inline]
    pub fn get_or_empty(&self, id: StringId) -> &str {
        self.try_get(id).unwrap_or("")
    }

    #[inline]
    pub fn len(&self, id: StringId) -> usize {
        self.strings[id.0 as usize].len()
    }

    #[inline]
    pub fn is_empty(&self, id: StringId) -> bool {
        self.strings[id.0 as usize].is_empty()
    }

    #[inline]
    pub fn num_strings(&self) -> usize {
        self.strings.len()
    }

    #[inline]
    pub fn total_bytes(&self) -> usize {
        self.strings.iter().map(|s| s.len()).sum()
    }

    #[inline]
    pub fn contains(&self, s: &str) -> bool {
        self.map.contains_key(s)
    }

    #[inline]
    pub fn iter(&self) -> impl Iterator<Item = &str> + '_ {
        self.strings.iter().map(|s| s.as_str())
    }

    #[inline]
    pub fn iter_with_ids(&self) -> impl Iterator<Item = (StringId, &str)> + '_ {
        self.strings
            .iter()
            .enumerate()
            .map(|(id, s)| (StringId(id as u32), s.as_str()))
    }

    /// Clear the pool. All existing StringIds are invalidated.
    pub fn clear(&mut self) {
        self.map.clear();
        self.strings.clear();
    }

    pub fn reserve(&mut self, additional: usize) {
        self.map.reserve(additional);
        self.strings.reserve(additional);
    }
}

impl Default for StringPool {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for StringPool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StringPool")
            .field("num_strings", &self.strings.len())
            .field("total_bytes", &self.total_bytes())
            .finish()
    }
}

impl StringId {
    /// Create a new StringId (test only).
    #[cfg(test)]
    pub fn new(id: u32) -> Self {
        StringId(id)
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_basic_intern() {
        let mut pool = StringPool::new();

        let id1 = pool.intern("hello");
        let id2 = pool.intern("hello");
        let id3 = pool.intern("world");

        assert_eq!(id1, id2);
        assert_ne!(id1, id3);
        assert_eq!(pool.get(id1), "hello");
        assert_eq!(pool.get(id3), "world");
    }

    #[test]
    fn test_intern_string() {
        let mut pool = StringPool::new();

        let s = String::from("hello");
        let id1 = pool.intern_string(s);
        let id2 = pool.intern("hello");

        assert_eq!(id1, id2);
    }

    #[test]
    fn test_get_or_empty() {
        let mut pool = StringPool::new();

        let id = pool.intern("hello");
        assert_eq!(pool.get_or_empty(id), "hello");
        assert_eq!(pool.get_or_empty(StringId::INVALID), "");
    }

    #[test]
    fn test_contains() {
        let mut pool = StringPool::new();

        pool.intern("hello");
        assert!(pool.contains("hello"));
        assert!(!pool.contains("world"));
    }

    #[test]
    fn test_iterators() {
        let mut pool = StringPool::new();

        pool.intern("hello");
        pool.intern("world");
        pool.intern("rust");

        let strings: Vec<&str> = pool.iter().collect();
        assert_eq!(strings.len(), 3);
        assert!(strings.contains(&"hello"));
        assert!(strings.contains(&"world"));
        assert!(strings.contains(&"rust"));

        let pairs: Vec<_> = pool.iter_with_ids().collect();
        assert_eq!(pairs.len(), 3);
        for (id, s) in pairs {
            assert_eq!(pool.get(id), s);
        }
    }

    #[test]
    fn test_unicode() {
        let mut pool = StringPool::new();

        let id1 = pool.intern("hello");
        let id2 = pool.intern("world");

        assert_eq!(pool.get(id1), "hello");
        assert_eq!(pool.get(id2), "world");

        let id4 = pool.intern("hello");
        assert_eq!(id1, id4);
    }

    #[test]
    fn test_empty_string() {
        let mut pool = StringPool::new();

        let id = pool.intern("");
        assert_eq!(pool.get(id), "");
        assert_eq!(pool.len(id), 0);
        assert!(pool.is_empty(id));

        let id2 = pool.intern("");
        assert_eq!(id, id2);
    }

    #[test]
    fn test_total_bytes() {
        let mut pool = StringPool::new();

        pool.intern("hello");
        pool.intern("world");
        pool.intern("rust");

        assert_eq!(pool.total_bytes(), 14);
    }

    #[test]
    fn test_clear() {
        let mut pool = StringPool::new();

        pool.intern("hello");
        pool.intern("world");
        assert_eq!(pool.num_strings(), 2);

        pool.clear();
        assert_eq!(pool.num_strings(), 0);
        assert!(!pool.contains("hello"));

        let id = pool.intern("new");
        assert_eq!(pool.get(id), "new");
    }
}
