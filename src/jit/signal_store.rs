// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! SoA (Struct-of-Arrays) signal storage
//!
//! Splits FourStateValue into separate value and xz_mask arrays,
//! which is friendlier for SIMD batch operations and improves cache
//! locality.

use crate::base::FourStateValue;
use crate::base::SymbolId;
use rustc_hash::FxHashMap;

/// SoA signal storage
///
/// Signal data is stored as {value[], xz_mask[]} pairs; signal index →
/// array offset. The `index` table maps global SymbolId to the position
/// in the arrays.
#[derive(Clone)]
pub struct SignalStore {
    pub values: Vec<u64>,
    pub xz_masks: Vec<u64>,
    index: FxHashMap<SymbolId, usize>,
}

impl SignalStore {
    /// Create an empty SignalStore
    pub fn new() -> Self {
        SignalStore {
            values: Vec::new(),
            xz_masks: Vec::new(),
            index: FxHashMap::default(),
        }
    }

    /// Pre-allocate the given number of signal slots
    pub fn with_capacity(capacity: usize) -> Self {
        SignalStore {
            values: Vec::with_capacity(capacity),
            xz_masks: Vec::with_capacity(capacity),
            index: FxHashMap::default(),
        }
    }

    /// Allocate a signal slot and return its index
    pub fn allocate(&mut self, symbol: SymbolId) -> usize {
        let idx = self.values.len();
        self.values.push(0);
        self.xz_masks.push(0);
        self.index.insert(symbol, idx);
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
        match self.index.get(&symbol) {
            Some(&idx) => FourStateValue {
                value: self.values[idx],
                xz_mask: self.xz_masks[idx],
            },
            None => FourStateValue::x(),
        }
    }

    /// Write by SymbolId
    #[inline]
    pub fn set(&mut self, symbol: SymbolId, val: FourStateValue) {
        if let Some(&idx) = self.index.get(&symbol) {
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
        self.index.get(&symbol).copied()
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
    pub fn merge_into(&self, store: &mut SignalStore) {
        let n = store.len();
        for i in 0..n {
            if store.values[i] != self.values[i]
                || store.xz_masks[i] != self.xz_masks[i]
            {
                store.values[i] = 0;
                store.xz_masks[i] = u64::MAX; // X
            }
        }
    }
}

impl Default for SignalStore {
    fn default() -> Self {
        Self::new()
    }
}
