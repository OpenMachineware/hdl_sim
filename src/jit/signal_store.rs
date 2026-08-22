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

//! SoA (Struct-of-Arrays) signal storage
//!
//! Splits FourStateValue into separate value and xz_mask arrays,
//! which is friendlier for SIMD batch operations and improves cache
//! locality.
//!
//! # Symbol → slot mapping
//!
//! Symbol lookup is a hot path in the interpreter (every load/store),
//! so the symbol → slot mapping is a dense `Vec<usize>` indexed
//! directly by `SymbolId.0` instead of a hash map: `SymbolId`s are
//! handed out sequentially by [`SymbolPool`](crate::base::SymbolPool),
//! so a plain array lookup is O(1) with no hashing. Symbols that have
//! no allocated slot hold the sentinel [`NO_SLOT`].

use crate::base::FourStateValue;
use crate::base::SymbolId;
use crate::jit::SimdBackend;

/// Sentinel for "this symbol has no allocated slot".
const NO_SLOT: usize = usize::MAX;

/// SoA signal storage
///
/// Signal data is stored as {value[], xz_mask[]} pairs; signal index →
/// array offset. The `index` table maps global SymbolId to the position
/// in the arrays.
#[derive(Clone)]
pub struct SignalStore {
    pub values: Vec<u64>,
    pub xz_masks: Vec<u64>,
    index: Vec<usize>,
}

impl SignalStore {
    /// Create an empty SignalStore
    pub fn new() -> Self {
        SignalStore {
            values: Vec::new(),
            xz_masks: Vec::new(),
            index: Vec::new(),
        }
    }

    /// Pre-allocate the given number of signal slots
    pub fn with_capacity(capacity: usize) -> Self {
        SignalStore {
            values: Vec::with_capacity(capacity),
            xz_masks: Vec::with_capacity(capacity),
            index: Vec::with_capacity(capacity),
        }
    }

    /// Allocate a signal slot and return its index
    pub fn allocate(&mut self, symbol: SymbolId) -> usize {
        let idx = self.values.len();
        self.values.push(0);
        self.xz_masks.push(0);
        let sym_idx = symbol.0 as usize;
        if self.index.len() <= sym_idx {
            self.index.resize(sym_idx + 1, NO_SLOT);
        }
        self.index[sym_idx] = idx;
        idx
    }

    /// Batch allocate signal slots
    pub fn allocate_batch<I: IntoIterator<Item = SymbolId>>(
        &mut self,
        symbols: I,
    ) {
        for sym in symbols {
            self.allocate(sym);
        }
    }

    /// Read by SymbolId
    #[inline]
    pub fn get(&self, symbol: SymbolId) -> FourStateValue {
        match self.index_of(symbol) {
            Some(idx) => FourStateValue {
                value: self.values[idx],
                xz_mask: self.xz_masks[idx],
            },
            None => FourStateValue::x(),
        }
    }

    /// Write by SymbolId
    #[inline]
    pub fn set(&mut self, symbol: SymbolId, val: FourStateValue) {
        if let Some(idx) = self.index_of(symbol) {
            self.values[idx] = val.value;
            self.xz_masks[idx] = val.xz_mask;
        }
    }

    /// Read value by index
    #[inline]
    pub fn get_value(&self, idx: usize) -> u64 {
        self.values[idx]
    }

    /// Read xz_mask by index
    #[inline]
    pub fn get_xz_mask(&self, idx: usize) -> u64 {
        self.xz_masks[idx]
    }

    /// Write value and xz_mask by index
    #[inline]
    pub fn set_idx(&mut self, idx: usize, value: u64, xz_mask: u64) {
        self.values[idx] = value;
        self.xz_masks[idx] = xz_mask;
    }

    /// Get index by SymbolId
    #[inline]
    pub fn index_of(&self, symbol: SymbolId) -> Option<usize> {
        match self.index.get(symbol.0 as usize) {
            Some(&slot) if slot != NO_SLOT => Some(slot),
            _ => None,
        }
    }

    /// Total number of signals
    #[inline]
    pub fn len(&self) -> usize {
        self.values.len()
    }

    /// Whether empty
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// Remove all signals
    pub fn clear(&mut self) {
        self.values.clear();
        self.xz_masks.clear();
        self.index.clear();
    }

    /// Get values slice reference
    #[inline]
    pub fn values_slice(&self) -> &[u64] {
        &self.values
    }

    /// Get xz_masks slice reference
    #[inline]
    pub fn xz_masks_slice(&self) -> &[u64] {
        &self.xz_masks
    }

    /// Get mutable values slice
    #[inline]
    pub fn values_slice_mut(&mut self) -> &mut [u64] {
        &mut self.values
    }

    /// Get mutable xz_masks slice
    #[inline]
    pub fn xz_masks_slice_mut(&mut self) -> &mut [u64] {
        &mut self.xz_masks
    }

    /// Create a snapshot (deep-copy values and xz_masks)
    pub fn snapshot(&self) -> SignalSnapshot {
        SignalSnapshot {
            values: self.values.clone(),
            xz_masks: self.xz_masks.clone(),
        }
    }
}

/// Signal snapshot, used for conflict detection
pub struct SignalSnapshot {
    pub values: Vec<u64>,
    pub xz_masks: Vec<u64>,
}

impl SignalSnapshot {
    /// Compare snapshot against current SignalStore; conflicting bits
    /// are set to X
    ///
    /// Uses SIMD batch conflict-merge when a hardware backend is
    /// selected; falls back to a scalar loop for `Soft`.
    pub fn merge_into(&self, store: &mut SignalStore, backend: SimdBackend) {
        let n = store.len();
        crate::jit::batch_merge_conflict(
            backend,
            n,
            &mut store.values,
            &mut store.xz_masks,
            &self.values,
            &self.xz_masks,
        );
    }
}

impl Default for SignalStore {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fsv(value: u64, xz_mask: u64) -> FourStateValue {
        FourStateValue { value, xz_mask }
    }

    #[test]
    fn continuous_symbols() {
        let mut store = SignalStore::new();
        let n = 64;
        let syms: Vec<SymbolId> = (0..n).map(|i| SymbolId(i as u32)).collect();
        for s in &syms {
            store.allocate(*s);
        }
        assert_eq!(store.len(), n);
        for (i, s) in syms.iter().enumerate() {
            assert_eq!(store.index_of(*s), Some(i));
        }
        for (i, s) in syms.iter().enumerate() {
            store.set(*s, fsv(i as u64, i as u64 ^ 0xFFFF));
        }
        for (i, s) in syms.iter().enumerate() {
            let v = store.get(*s);
            assert_eq!(v.value, i as u64);
            assert_eq!(v.xz_mask, i as u64 ^ 0xFFFF);
        }
    }

    #[test]
    fn unallocated_symbol_is_x() {
        let mut store = SignalStore::new();
        let s = SymbolId(7);
        assert!(store.index_of(s).is_none());
        assert_eq!(store.get(s).value, 0);
        assert_eq!(store.get(s), FourStateValue::x());
        // set on an unallocated symbol must be silently ignored
        store.set(s, fsv(0x1234, 0));
        assert_eq!(store.get(s), FourStateValue::x());
        assert_eq!(store.len(), 0);
    }

    #[test]
    fn sparse_symbol_ids() {
        let mut store = SignalStore::new();
        // allocate symbols 0 and 5, skipping 1..4
        assert_eq!(store.allocate(SymbolId(0)), 0);
        assert_eq!(store.allocate(SymbolId(5)), 1);
        assert_eq!(store.len(), 2);
        assert_eq!(store.index_of(SymbolId(0)), Some(0));
        assert_eq!(store.index_of(SymbolId(5)), Some(1));
        // skipped ids have no slot
        for i in 1..5 {
            let s = SymbolId(i);
            assert!(store.index_of(s).is_none());
            assert_eq!(store.get(s), FourStateValue::x());
        }
        store.set(SymbolId(5), fsv(0xAAAA, 0));
        assert_eq!(store.get(SymbolId(5)).value, 0xAAAA);
        // slot 0 keeps its untouched initial value
        assert_eq!(store.get(SymbolId(0)), fsv(0, 0));
    }

    #[test]
    fn duplicate_allocate_reassigns_slot() {
        let mut store = SignalStore::new();
        let a = store.allocate(SymbolId(3));
        let b = store.allocate(SymbolId(3));
        // second allocate grows values and overwrites the mapping,
        // matching the previous hash-map behavior
        assert_eq!(store.len(), 2);
        assert_eq!(store.index_of(SymbolId(3)), Some(b));
        assert_ne!(a, b);
        store.set(SymbolId(3), fsv(0xDEAD, 0));
        assert_eq!(store.values[b], 0xDEAD);
    }

    #[test]
    fn invalid_symbol_is_safe() {
        let store = SignalStore::new();
        let bad = SymbolId::INVALID;
        assert!(store.index_of(bad).is_none());
        assert_eq!(store.get(bad), FourStateValue::x());
    }

    #[test]
    fn clear_resets_everything() {
        let mut store = SignalStore::new();
        store.allocate(SymbolId(0));
        store.allocate(SymbolId(1));
        store.set(SymbolId(0), fsv(1, 0));
        assert_eq!(store.len(), 2);
        store.clear();
        assert!(store.is_empty());
        assert!(store.index_of(SymbolId(0)).is_none());
        assert_eq!(store.get(SymbolId(0)), FourStateValue::x());
    }

    #[test]
    fn index_based_access() {
        let mut store = SignalStore::new();
        store.allocate(SymbolId(0));
        store.allocate(SymbolId(1));
        store.set_idx(1, 0xFE, 0xFF);
        assert_eq!(store.get_value(1), 0xFE);
        assert_eq!(store.get_xz_mask(1), 0xFF);
        assert_eq!(store.values_slice(), &[0, 0xFE]);
        assert_eq!(store.xz_masks_slice(), &[0, 0xFF]);
    }
}
