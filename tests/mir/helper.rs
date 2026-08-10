//! MIR 测试辅助扩展 trait
//!
//! 提供 `FourStateValue` 的便捷查询方法。

use hdlsim::base::FourStateValue;

/// 对 FourStateValue 的便捷判断扩展。
pub trait ConstValueExt {
    /// 判断值是否为指定整数（无 X/Z 的纯值）。
    fn is_int(&self, n: u64) -> bool;
}

impl ConstValueExt for FourStateValue {
    fn is_int(&self, n: u64) -> bool {
        self.value == n && self.xz_mask == 0
    }
}
