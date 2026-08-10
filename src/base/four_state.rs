//! 4态值 (0, 1, X, Z) 的表示和运算
//!
//! 编码方式（每 bit 用 2 bit 编码）：
//! 00 = 0
//! 01 = 1
//! 10 = X
//! 11 = Z
//!
//! 对于 64-bit 值，用两个 u64 表示：
//! - value: 存储 0/1 位 (bit 0 = 0, bit 1 = 1, 按位存储)
//! - xz_mask: 存储 X/Z 位 (bit 0 = 0/1, bit 1 = X/Z)
//!   组合判断：
//!   - xz_mask & (1<<i) == 0 → 0/1，看 value 对应位
//!   - xz_mask & (1<<i) != 0 → X/Z，看 value 对应位 (0=X, 1=Z)

use crate::vhir::ConstValue;
use std::fmt;
use std::hash::{Hash, Hasher};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FourStateValue {
    /// 0/1 值位 (当 xz_mask 位为 0 时有效)
    pub value: u64,
    /// X/Z 标记位 (1 表示该位为 X 或 Z)
    pub xz_mask: u64,
}

impl FourStateValue {
    pub const WIDTH: usize = 64;

    // ========================================================================
    // 构造函数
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

    /// 创建特定位宽的值（高位截断或零扩展）
    pub fn with_width(mut self, width: usize) -> Self {
        let mask =
            if width >= Self::WIDTH { u64::MAX } else { (1u64 << width) - 1 };
        self.value &= mask;
        self.xz_mask &= mask;
        self
    }

    // ========================================================================
    // 位访问
    // ========================================================================

    pub fn get_bit(&self, idx: usize) -> u8 {
        if idx >= Self::WIDTH {
            return 0;
        }
        let mask = 1u64 << idx;
        if (self.xz_mask & mask) != 0 {
            // X 或 Z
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
    // 位宽转换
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
        // 按位转换：非零且无 X/Z
        self.xz_mask == 0 && self.value != 0
    }

    // ========================================================================
    // 4态运算（位宽感知）
    // ========================================================================

    pub fn add(&self, rhs: &Self, width: Option<usize>) -> Self {
        if self.xz_mask != 0 || rhs.xz_mask != 0 {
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
        if self.xz_mask != 0 || rhs.xz_mask != 0 {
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
        if self.xz_mask != 0 || rhs.xz_mask != 0 {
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
        if self.xz_mask != 0 || rhs.xz_mask != 0 || rhs.value == 0 {
            return Self::x();
        }
        let result = self.value / rhs.value;
        let mut val = Self::from_u64(result);
        if let Some(w) = width {
            val = val.with_width(w);
        }
        val
    }

    pub fn bit_and(&self, rhs: &Self) -> Self {
        if self.xz_mask != 0 || rhs.xz_mask != 0 {
            // 4态传播：X & 1 = X, X & 0 = 0
            let mut result = Self::zero();
            for i in 0..Self::WIDTH {
                let l = self.get_bit(i);
                let r = rhs.get_bit(i);
                result.set_bit(i, Self::bit_and_4state(l, r));
            }
            result
        } else {
            Self::from_u64(self.value & rhs.value)
        }
    }

    pub fn bit_or(&self, rhs: &Self) -> Self {
        if self.xz_mask != 0 || rhs.xz_mask != 0 {
            let mut result = Self::zero();
            for i in 0..Self::WIDTH {
                let l = self.get_bit(i);
                let r = rhs.get_bit(i);
                result.set_bit(i, Self::bit_or_4state(l, r));
            }
            result
        } else {
            Self::from_u64(self.value | rhs.value)
        }
    }

    pub fn bit_xor(&self, rhs: &Self) -> Self {
        if self.xz_mask != 0 || rhs.xz_mask != 0 {
            let mut result = Self::zero();
            for i in 0..Self::WIDTH {
                let l = self.get_bit(i);
                let r = rhs.get_bit(i);
                result.set_bit(i, Self::bit_xor_4state(l, r));
            }
            result
        } else {
            Self::from_u64(self.value ^ rhs.value)
        }
    }

    pub fn bit_not(&self) -> Self {
        if self.xz_mask != 0 {
            let mut result = Self::zero();
            for i in 0..Self::WIDTH {
                let v = self.get_bit(i);
                if v == 0 || v == 1 {
                    result.set_bit(i, 1 - v);
                } else {
                    result.set_bit(i, v); // X/Z 保持不变
                }
            }
            result
        } else {
            Self::from_u64(!self.value)
        }
    }

    pub fn lshift(&self, rhs: &Self, width: Option<usize>) -> Self {
        if self.xz_mask != 0 || rhs.xz_mask != 0 {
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
        if self.xz_mask != 0 || rhs.xz_mask != 0 {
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
    // 比较
    // ========================================================================

    pub fn eq(&self, rhs: &Self) -> bool {
        // 如果有 X/Z，返回 false
        if self.xz_mask != 0 || rhs.xz_mask != 0 {
            return false;
        }
        self.value == rhs.value
    }

    pub fn neq(&self, rhs: &Self) -> bool {
        !self.eq(rhs)
    }

    pub fn lt(&self, rhs: &Self) -> bool {
        if self.xz_mask != 0 || rhs.xz_mask != 0 {
            return false;
        }
        self.value < rhs.value
    }

    pub fn gt(&self, rhs: &Self) -> bool {
        if self.xz_mask != 0 || rhs.xz_mask != 0 {
            return false;
        }
        self.value > rhs.value
    }

    pub fn le(&self, rhs: &Self) -> bool {
        self.lt(rhs) || self.eq(rhs)
    }

    pub fn ge(&self, rhs: &Self) -> bool {
        self.gt(rhs) || self.eq(rhs)
    }

    pub fn logical_and(&self, rhs: &Self) -> bool {
        if self.xz_mask != 0 || rhs.xz_mask != 0 {
            return false;
        }
        self.value != 0 && rhs.value != 0
    }

    pub fn logical_or(&self, rhs: &Self) -> bool {
        if self.xz_mask != 0 || rhs.xz_mask != 0 {
            return false;
        }
        self.value != 0 || rhs.value != 0
    }

    // ========================================================================
    // 4态逐位运算辅助
    // ========================================================================

    #[inline]
    fn bit_and_4state(l: u8, r: u8) -> u8 {
        match (l, r) {
            (0, 0) | (0, 1) | (1, 0) => 0,
            (1, 1) => 1,
            _ => 2, // X
        }
    }

    #[inline]
    fn bit_or_4state(l: u8, r: u8) -> u8 {
        match (l, r) {
            (0, 0) => 0,
            (0, 1) | (1, 0) | (1, 1) => 1,
            _ => 2, // X
        }
    }

    #[inline]
    fn bit_xor_4state(l: u8, r: u8) -> u8 {
        match (l, r) {
            (0, 0) => 0,
            (1, 1) => 0,
            (0, 1) | (1, 0) => 1,
            _ => 2, // X
        }
    }

    /// 从 ConstValue 创建 FourStateValue
    pub fn from_const(v: &ConstValue) -> Self {
        match v {
            ConstValue::Int(i) => FourStateValue::from_u64(*i),
            ConstValue::X => FourStateValue::x(),
            ConstValue::Z => FourStateValue::z(),
            ConstValue::Undefined => FourStateValue::x(),
            _ => FourStateValue::zero(),
        }
    }

    /// 从 bool 创建 FourStateValue
    pub fn from_bool(b: bool) -> Self {
        if b { FourStateValue::one() } else { FourStateValue::zero() }
    }

    /// 取模运算
    pub fn modulo(&self, rhs: &Self, width: Option<usize>) -> Self {
        if self.xz_mask != 0 || rhs.xz_mask != 0 || rhs.value == 0 {
            return Self::x();
        }
        let result = self.value % rhs.value;
        let mut val = Self::from_u64(result);
        if let Some(w) = width {
            val = val.with_width(w);
        }
        val
    }

    /// 取负
    pub fn neg(&self) -> Self {
        if self.xz_mask != 0 {
            Self::x()
        } else {
            Self::from_u64((-(self.value as i64)) as u64)
        }
    }
}

// ========================================================================
// 显示
// ========================================================================

impl fmt::Display for FourStateValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.xz_mask == 0 {
            // 纯 0/1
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
            // 去掉前导零（但保留至少一位）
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
// 测试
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
        let mut x = FourStateValue::x();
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
