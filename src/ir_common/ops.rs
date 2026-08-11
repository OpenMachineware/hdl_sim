// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! Shared operation and value types.
//!
//! These are used by all Sea-of-Nodes IR layers (HIR, MIR)
//! to represent expressions, constants, and operator kinds.

use crate::base::StringId;

// ============================================================================
// BinaryOpKind
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOpKind {
    // Arithmetic
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Power,
    // Shift
    LShift,
    RShift,
    ArithLShift,
    ArithRShift,
    // Relational
    Eq,
    Neq,
    WildcardEq,
    WildcardNeq,
    Lt,
    Gt,
    Le,
    Ge,
    CaseEq,
    CaseNeq,
    // Logical
    LogicalAnd,
    LogicalOr,
    // Bitwise
    BitAnd,
    BitOr,
    BitXor,
    BitXnor,
    // Other
    Inside,
    Dist,
    Matches,
    Implication,
    Equivalence,
}

// ============================================================================
// UnaryOpKind
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOpKind {
    Plus,
    Minus,
    LogicalNot,
    BitNot,
    BitAnd,
    BitNand,
    BitOr,
    BitNor,
    BitXor,
    BitXnor,
}

// ============================================================================
// ConstValue — 4-state aware constant
// ============================================================================

/// Constant value (4-state aware: X/Z are first-class).
#[derive(Debug, Clone, PartialEq)]
pub enum ConstValue {
    Int(u64),
    Real(f64),
    String(StringId),
    Time(f64),
    Undefined,
    X,
    Z,
}

impl std::hash::Hash for ConstValue {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        use ConstValue::*;
        match self {
            Int(v) => {
                0u8.hash(state);
                v.hash(state);
            }
            Real(v) => {
                1u8.hash(state);
                v.to_bits().hash(state);
            }
            String(s) => {
                2u8.hash(state);
                s.hash(state);
            }
            Time(v) => {
                3u8.hash(state);
                v.to_bits().hash(state);
            }
            Undefined => 4u8.hash(state),
            X => 5u8.hash(state),
            Z => 6u8.hash(state),
        }
    }
}
