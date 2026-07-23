//! 运算符优先级和结合性表
//!
//! 用于 Pratt Parser (优先级爬升)
//! 参考 SystemVerilog IEEE 1800-2017 第 11.4 节

/// 运算符优先级
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Precedence {
    /// 最低优先级 (赋值)
    Assignment,
    /// 条件运算 (?:)
    Conditional,
    /// 逻辑或 (||)
    LogicalOr,
    /// 逻辑与 (&&)
    LogicalAnd,
    /// 位或 (|)
    BitOr,
    /// 位异或 (^, ^~, ~^)
    BitXor,
    /// 位与 (&)
    BitAnd,
    /// 相等比较 (==, !=, ===, !==, ==?, !=?)
    Equality,
    /// 关系比较 (<, >, <=, >=)
    Relational,
    /// 移位 (<<, >>, <<<, >>>)
    Shift,
    /// 加法 (+, -)
    Additive,
    /// 乘法 (*, /, %)
    Multiplicative,
    /// 幂 (**)
    Power,
    /// 一元运算符 (最高)
    Unary,
}

impl Precedence {
    /// 获取下一个更高优先级
    pub fn next(self) -> Self {
        use Precedence::*;
        match self {
            Assignment => Conditional,
            Conditional => LogicalOr,
            LogicalOr => LogicalAnd,
            LogicalAnd => BitOr,
            BitOr => BitXor,
            BitXor => BitAnd,
            BitAnd => Equality,
            Equality => Relational,
            Relational => Shift,
            Shift => Additive,
            Additive => Multiplicative,
            Multiplicative => Power,
            Power => Unary,
            Unary => Unary,
        }
    }

    /// 获取优先级对应的数值（用于比较）
    pub fn value(self) -> u8 {
        use Precedence::*;
        match self {
            Assignment => 0,
            Conditional => 1,
            LogicalOr => 2,
            LogicalAnd => 3,
            BitOr => 4,
            BitXor => 5,
            BitAnd => 6,
            Equality => 7,
            Relational => 8,
            Shift => 9,
            Additive => 10,
            Multiplicative => 11,
            Power => 12,
            Unary => 13,
        }
    }
}
