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

//! Representation and operations of 4-state values (0, 1, X, Z)
//!
//! Encoding (2 bits per bit):
//! 00 = 0
//! 01 = 1
//! 10 = X
//! 11 = Z
//!
//! For a 64-bit value, two u64s are used:
//! - value: stores 0/1 bits (bit 0 = 0, bit 1 = 1, per-bit)
//! - xz_mask: stores X/Z bits (bit 0 = 0/1, bit 1 = X/Z)
//!   Combined interpretation:
//!   - xz_mask & (1<<i) == 0 → 0/1, look at the value bit
//!   - xz_mask & (1<<i) != 0 → X/Z, look at value bit (0=X, 1=Z)

use crate::hir::ConstValue;
use std::fmt;
use std::hash::{Hash, Hasher};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FourStateValue {
    /// 0/1 value bits (valid when xz_mask bit is 0)
    pub value: u64,
    /// X/Z mask bits (1 means the bit is X or Z)
    pub xz_mask: u64,
}

impl FourStateValue {
    pub const WIDTH: usize = 64;

    // ========================================================================
    // Constructors
    // ========================================================================

    pub fn zero() -> Self {
        FourStateValue { value: 0, xz_mask: 0 }
    }

    pub fn one() -> Self {
        FourStateValue { value: 1, xz_mask: 0 }
    }

    pub fn x() -> Self {
        FourStateValue { value: 0, xz_mask: 1 }
    }

    pub fn z() -> Self {
        FourStateValue { value: 1, xz_mask: 1 }
    }

    pub fn undefined() -> Self {
        FourStateValue::x()
    }

    pub fn from_u64(v: u64) -> Self {
        FourStateValue { value: v, xz_mask: 0 }
    }

    /// Create a value with a specific width (upper bits truncated
    /// or zero-extended)
    pub fn with_width(mut self, width: usize) -> Self {
        let mask =
            if width >= Self::WIDTH { u64::MAX } else { (1u64 << width) - 1 };
        self.value &= mask;
        self.xz_mask &= mask;
        self
    }

    // ========================================================================
    // Bit access
    // ========================================================================

    pub fn get_bit(&self, idx: usize) -> u8 {
        if idx >= Self::WIDTH {
            return 0;
        }
        let mask = 1u64 << idx;
        if (self.xz_mask & mask) != 0 {
            // X or Z
            if (self.value & mask) != 0 {
                3 // Z
            } else {
                2 // X
            }
        } else {
            if (self.value & mask) != 0 {
                1 // 1
            } else {
                0 // 0
            }
        }
    }

    pub fn set_bit(&mut self, idx: usize, val: u8) {
        if idx >= Self::WIDTH {
            return;
        }
        let mask = 1u64 << idx;
        match val {
            0 => {
                self.value &= !mask;
                self.xz_mask &= !mask;
            }
            1 => {
                self.value |= mask;
                self.xz_mask &= !mask;
            }
            2 => {
                // X
                self.value &= !mask;
                self.xz_mask |= mask;
            }
            3 => {
                // Z
                self.value |= mask;
                self.xz_mask |= mask;
            }
            _ => {}
        }
    }

    // ========================================================================
    // Width conversion
    // ========================================================================

    pub fn to_u64(&self) -> u64 {
        self.value & !self.xz_mask
    }

    pub fn is_x_or_z(&self) -> bool {
        self.xz_mask != 0
    }

    pub fn is_fully_defined(&self) -> bool {
        self.xz_mask == 0
    }

    pub fn to_bool(&self) -> bool {
        // bitwise: non-zero and no X/Z
        self.xz_mask == 0 && self.value != 0
    }

    // ========================================================================
    // 4-state operations (width-aware)
    // ========================================================================

    pub fn add(&self, rhs: &Self, width: Option<usize>) -> Self {
        if (self.xz_mask | rhs.xz_mask) != 0 {
            return Self::x();
        }
        let result = self.value.wrapping_add(rhs.value);
        let mut val = Self::from_u64(result);
        if let Some(w) = width {
            val = val.with_width(w);
        }
        val
    }

    pub fn sub(&self, rhs: &Self, width: Option<usize>) -> Self {
        if (self.xz_mask | rhs.xz_mask) != 0 {
            return Self::x();
        }
        let result = self.value.wrapping_sub(rhs.value);
        let mut val = Self::from_u64(result);
        if let Some(w) = width {
            val = val.with_width(w);
        }
        val
    }

    pub fn mul(&self, rhs: &Self, width: Option<usize>) -> Self {
        if (self.xz_mask | rhs.xz_mask) != 0 {
            return Self::x();
        }
        let result = self.value.wrapping_mul(rhs.value);
        let mut val = Self::from_u64(result);
        if let Some(w) = width {
            val = val.with_width(w);
        }
        val
    }

    pub fn div(&self, rhs: &Self, width: Option<usize>) -> Self {
        if (self.xz_mask | rhs.xz_mask) != 0 || rhs.value == 0 {
            return Self::x();
        }
        let result = self.value / rhs.value;
        let mut val = Self::from_u64(result);
        if let Some(w) = width {
            val = val.with_width(w);
        }
        val
    }

    /// 4-state bitwise AND: bits with X/Z produce X, others
    /// use normal bitwise AND
    pub fn bit_and(&self, rhs: &Self) -> Self {
        // fast path: no X/Z
        if (self.xz_mask | rhs.xz_mask) == 0 {
            return Self { value: self.value & rhs.value, xz_mask: 0 };
        }
        // SIMD: only bits known by both operands participate
        let both_known = !self.xz_mask & !rhs.xz_mask;
        Self {
            value: both_known & (self.value & rhs.value),
            xz_mask: !both_known,
        }
    }

    /// 4-state bitwise OR: bits with X/Z produce X, others
    /// use normal bitwise OR
    pub fn bit_or(&self, rhs: &Self) -> Self {
        if (self.xz_mask | rhs.xz_mask) == 0 {
            return Self { value: self.value | rhs.value, xz_mask: 0 };
        }
        let both_known = !self.xz_mask & !rhs.xz_mask;
        Self {
            value: both_known & (self.value | rhs.value),
            xz_mask: !both_known,
        }
    }

    /// 4-state bitwise XOR: bits with X/Z produce X, others
    /// use normal bitwise XOR
    pub fn bit_xor(&self, rhs: &Self) -> Self {
        if (self.xz_mask | rhs.xz_mask) == 0 {
            return Self { value: self.value ^ rhs.value, xz_mask: 0 };
        }
        let both_known = !self.xz_mask & !rhs.xz_mask;
        Self {
            value: both_known & (self.value ^ rhs.value),
            xz_mask: !both_known,
        }
    }

    /// Merge two drivers' values for the same signal in the same round
    /// (multi-driver conflict). Bits where both drivers agree keep their
    /// value; bits where they disagree or either is X/Z become X.
    pub fn conflict_with(&self, other: &Self) -> Self {
        let known = !self.xz_mask & !other.xz_mask;
        let diff = (self.value ^ other.value) & known;
        let xz = self.xz_mask | other.xz_mask | diff;
        Self { value: self.value & other.value & !xz, xz_mask: xz }
    }

    /// 4-state bitwise NOT: known bits are flipped, X/Z bits
    /// remain unchanged
    pub fn bit_not(&self) -> Self {
        if self.xz_mask == 0 {
            return Self { value: !self.value, xz_mask: 0 };
        }
        // known bits flipped (value ^ !xz_mask), X/Z bits preserved
        let known = !self.xz_mask;
        Self { value: self.value ^ known, xz_mask: self.xz_mask }
    }

    pub fn lshift(&self, rhs: &Self, width: Option<usize>) -> Self {
        if (self.xz_mask | rhs.xz_mask) != 0 {
            return Self::x();
        }
        let shift = rhs.value as u32;
        let result =
            if shift >= Self::WIDTH as u32 { 0 } else { self.value << shift };
        let mut val = Self::from_u64(result);
        if let Some(w) = width {
            val = val.with_width(w);
        }
        val
    }

    pub fn rshift(&self, rhs: &Self, width: Option<usize>) -> Self {
        if (self.xz_mask | rhs.xz_mask) != 0 {
            return Self::x();
        }
        let shift = rhs.value as u32;
        let result =
            if shift >= Self::WIDTH as u32 { 0 } else { self.value >> shift };
        let mut val = Self::from_u64(result);
        if let Some(w) = width {
            val = val.with_width(w);
        }
        val
    }

    // ========================================================================
    // Comparison — returns FourStateValue directly
    // ========================================================================

    pub fn eq(&self, rhs: &Self) -> FourStateValue {
        if (self.xz_mask | rhs.xz_mask) != 0 {
            return FourStateValue::zero();
        }
        FourStateValue::from_bool(self.value == rhs.value)
    }

    pub fn neq(&self, rhs: &Self) -> FourStateValue {
        if (self.xz_mask | rhs.xz_mask) != 0 {
            return FourStateValue::zero();
        }
        FourStateValue::from_bool(self.value != rhs.value)
    }

    pub fn lt(&self, rhs: &Self) -> FourStateValue {
        if (self.xz_mask | rhs.xz_mask) != 0 {
            return FourStateValue::zero();
        }
        FourStateValue::from_bool(self.value < rhs.value)
    }

    pub fn gt(&self, rhs: &Self) -> FourStateValue {
        if (self.xz_mask | rhs.xz_mask) != 0 {
            return FourStateValue::zero();
        }
        FourStateValue::from_bool(self.value > rhs.value)
    }

    pub fn le(&self, rhs: &Self) -> FourStateValue {
        if (self.xz_mask | rhs.xz_mask) != 0 {
            return FourStateValue::zero();
        }
        FourStateValue::from_bool(self.value <= rhs.value)
    }

    pub fn ge(&self, rhs: &Self) -> FourStateValue {
        if (self.xz_mask | rhs.xz_mask) != 0 {
            return FourStateValue::zero();
        }
        FourStateValue::from_bool(self.value >= rhs.value)
    }

    pub fn logical_and(&self, rhs: &Self) -> FourStateValue {
        if (self.xz_mask | rhs.xz_mask) != 0 {
            return FourStateValue::zero();
        }
        FourStateValue::from_bool(self.value != 0 && rhs.value != 0)
    }

    pub fn logical_or(&self, rhs: &Self) -> FourStateValue {
        if (self.xz_mask | rhs.xz_mask) != 0 {
            return FourStateValue::zero();
        }
        FourStateValue::from_bool(self.value != 0 || rhs.value != 0)
    }

    // ========================================================================
    // ConstValue conversion
    // ========================================================================

    /// Create a FourStateValue from a ConstValue
    pub fn from_const(v: &ConstValue) -> Self {
        match v {
            ConstValue::Int(i) => FourStateValue::from_u64(*i),
            ConstValue::X => FourStateValue::x(),
            ConstValue::Z => FourStateValue::z(),
            ConstValue::Undefined => FourStateValue::x(),
            _ => FourStateValue::zero(),
        }
    }

    /// Create a FourStateValue from a bool
    pub fn from_bool(b: bool) -> Self {
        if b { FourStateValue::one() } else { FourStateValue::zero() }
    }

    /// Modulo operation
    pub fn modulo(&self, rhs: &Self, width: Option<usize>) -> Self {
        if (self.xz_mask | rhs.xz_mask) != 0 || rhs.value == 0 {
            return Self::x();
        }
        let result = self.value % rhs.value;
        let mut val = Self::from_u64(result);
        if let Some(w) = width {
            val = val.with_width(w);
        }
        val
    }

    /// Negation
    pub fn neg(&self) -> Self {
        if self.xz_mask != 0 {
            Self::x()
        } else {
            Self::from_u64((-(self.value as i64)) as u64)
        }
    }
}

// ========================================================================
// Display
// ========================================================================

impl fmt::Display for FourStateValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.xz_mask == 0 {
            // pure 0/1
            write!(f, "{}", self.value)
        } else {
            let mut s = String::new();
            for i in (0..Self::WIDTH).rev() {
                let bit = self.get_bit(i);
                match bit {
                    0 => s.push('0'),
                    1 => s.push('1'),
                    2 => s.push('X'),
                    3 => s.push('Z'),
                    _ => s.push('?'),
                }
            }
            // strip leading zeros (but keep at least one digit)
            let trimmed =
                s.trim_start_matches(|c| c == '0' || c == 'X' || c == 'Z');
            if trimmed.is_empty() {
                write!(f, "{}", s)
            } else {
                write!(f, "{}", trimmed)
            }
        }
    }
}

// ========================================================================
// Hash
// ========================================================================

impl Hash for FourStateValue {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.value.hash(state);
        self.xz_mask.hash(state);
    }
}

// ========================================================================
// Tests
// ========================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bit_operations() {
        let val = FourStateValue::from_u64(0b1010);
        assert_eq!(val.get_bit(0), 0);
        assert_eq!(val.get_bit(1), 1);
        assert_eq!(val.get_bit(2), 0);
        assert_eq!(val.get_bit(3), 1);

        let mut val2 = FourStateValue::zero();
        val2.set_bit(0, 1);
        val2.set_bit(2, 2); // X
        assert_eq!(val2.get_bit(0), 1);
        assert_eq!(val2.get_bit(1), 0);
        assert_eq!(val2.get_bit(2), 2);
    }

    #[test]
    fn test_4state_and() {
        let a = FourStateValue::from_u64(0b1010);
        let b = FourStateValue::from_u64(0b1100);
        let c = a.bit_and(&b);
        assert_eq!(c.value, 0b1000);
        assert_eq!(c.xz_mask, 0);

        // X & 1
        let x = FourStateValue::x();
        let one = FourStateValue::one();
        let result = x.bit_and(&one);
        assert_eq!(result.get_bit(0), 2); // X
    }

    #[test]
    fn test_with_width() {
        let val = FourStateValue::from_u64(0xFFFF_FFFF_FFFF_FFFF);
        let truncated = val.with_width(8);
        assert_eq!(truncated.value, 0xFF);
        assert_eq!(truncated.xz_mask, 0);
    }
}
