// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jia Liu

//! MIR test helper extension trait
//!
//! Provides convenience query methods for `FourStateValue`.

use hdlsim::base::FourStateValue;

/// Convenience judgment extension for FourStateValue.
pub trait ConstValueExt {
    /// Returns true if the value is the specified integer
    /// (a pure value without X/Z).
    fn is_int(&self, n: u64) -> bool;
}

impl ConstValueExt for FourStateValue {
    fn is_int(&self, n: u64) -> bool {
        self.value == n && self.xz_mask == 0
    }
}
