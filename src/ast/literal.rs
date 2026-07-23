//! 字面量值类型
//!
//! 这些类型在 AST 中用于表示字面量的值，
//! 同时也在 TypePool 和语义分析中使用。

/// 整数基
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IntegerBase {
    Binary,  // 'b
    Octal,   // 'o
    Decimal, // 'd
    Hex,     // 'h
    Unbased, // 无前缀
}

/// 整数字面量值
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IntegerValue {
    pub bits: u64,
    pub width: Option<u64>,
    pub signed: bool,
    pub base: IntegerBase,
}

/// 时间单位
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TimeUnit {
    Fs,   // femtosecond
    Ps,   // picosecond
    Ns,   // nanosecond
    Us,   // microsecond
    Ms,   // millisecond
    S,    // second
    Step, // simulation step
}

impl TimeUnit {
    pub fn from_str(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "fs" => Some(TimeUnit::Fs),
            "ps" => Some(TimeUnit::Ps),
            "ns" => Some(TimeUnit::Ns),
            "us" => Some(TimeUnit::Us),
            "ms" => Some(TimeUnit::Ms),
            "s" => Some(TimeUnit::S),
            "step" => Some(TimeUnit::Step),
            _ => None,
        }
    }
}

/// 时间字面量值
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimeValue {
    pub value: f64,
    pub unit: TimeUnit,
}
