// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! Literal value types
//!
//! These types are used in the AST to represent literal values,
//! and are also used in the TypePool and semantic analysis.

/// Integer base
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IntegerBase {
    Binary,  // 'b
    Octal,   // 'o
    Decimal, // 'd
    Hex,     // 'h
    Unbased, // no prefix
}

/// Integer literal value
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IntegerValue {
    pub bits: u64,
    pub width: Option<u64>,
    pub signed: bool,
    pub base: IntegerBase,
}

/// Time unit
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

/// Time literal value
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimeValue {
    pub value: f64,
    pub unit: TimeUnit,
}
