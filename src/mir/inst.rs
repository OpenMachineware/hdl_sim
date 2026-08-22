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

//! MIR instruction definitions
//!
//! MIR is the downstream of HIR (SSA CFG), using flat three-address
//! code to drive the 4-state interpreter and JIT as directly as possible.
//!
//! Design goals (see `TODO_zh.md`):
//! 1. Three-address code (TAC): each operation `dest = op lhs, rhs`
//!    (or unary `dest = op src`)
//! 2. SSA-like (not strict SSA): each ValueId is written once;
//!    Phi is at the block head
//! 3. Explicit 4-state: all values use `FourStateValue` (0/1/X/Z),
//!    and logical/arithmetic operations carry 4-state semantics
//! 4. Control flow: basic blocks + Terminator
//!    (Jump/Branch/Switch/Return/Fork/Join/EventControl/
//!    Delay/Wait/Block)
//! 5. Interpretable execution: the structure is simple enough for
//!    interpreters and JIT compilation

use crate::base::FourStateValue;
use crate::base::SymbolId;
use crate::base::TypeId;
use rustc_hash::FxHashMap;

// ============================================================================
// Value ID and basic-block ID
// ============================================================================

/// Value ID (a register/slot at the MIR level)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ValueId(pub u32);

impl ValueId {
    pub const INVALID: Self = ValueId(u32::MAX);
}

/// Basic-block ID
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BlockId(pub u32);

impl BlockId {
    pub const INVALID: Self = BlockId(u32::MAX);
}

// ============================================================================
// MIR instructions
// ============================================================================

#[derive(Debug, Clone, PartialEq)]
pub enum MIRInst {
    // ---- Constants ----
    Const {
        dest: ValueId,
        value: FourStateValue,
        ty: TypeId,
    },

    // ---- Move / Copy ----
    Copy {
        dest: ValueId,
        src: ValueId,
    },

    // ---- Binary operations (full 4-state semantics) ----
    BinaryOp {
        dest: ValueId,
        op: MIRBinaryOp,
        lhs: ValueId,
        rhs: ValueId,
        ty: TypeId,
    },

    // ---- Unary operations ----
    UnaryOp {
        dest: ValueId,
        op: MIRUnaryOp,
        src: ValueId,
        ty: TypeId,
    },

    // ---- Conditional selection ----
    Conditional {
        dest: ValueId,
        cond: ValueId,
        true_val: ValueId,
        false_val: ValueId,
        ty: TypeId,
    },

    // ---- Bit slice ----
    Slice {
        dest: ValueId,
        src: ValueId,
        hi: ValueId,
        lo: ValueId,
        ty: TypeId,
    },

    // ---- Bit concatenation ----
    Concatenate {
        dest: ValueId,
        operands: Vec<ValueId>,
        /// width of each operand (derived from HIR child types)
        widths: Vec<u32>,
        ty: TypeId,
    },

    // ---- Bit replicate ----
    Replicate {
        dest: ValueId,
        count: ValueId,
        operand: ValueId,
        ty: TypeId,
    },

    // ---- Type conversion / Cast ----
    Cast {
        dest: ValueId,
        src: ValueId,
        from_ty: TypeId,
        to_ty: TypeId,
    },

    // ---- Signal access ----
    Load {
        dest: ValueId,
        symbol: SymbolId,
        ty: TypeId,
    },
    Store {
        dest: ValueId,
        symbol: SymbolId,
    },

    // ---- Function calls ----
    Call {
        dest: ValueId,
        name: SymbolId,
        args: Vec<ValueId>,
        ty: TypeId,
    },
    SystemCall {
        dest: ValueId,
        /// System task name, resolved at MIR build time (e.g. `"display"`).
        name: String,
        /// First string-literal argument (format string for `$display`,
        /// output path for `$dumpfile`), if any.
        fmt: Option<String>,
        args: Vec<ValueId>,
        /// Bit width of each argument (for formatted output).
        widths: Vec<u32>,
        ty: TypeId,
    },

    // ---- Phi node ----
    Phi {
        dest: ValueId,
        sources: Vec<(BlockId, ValueId)>,
        ty: TypeId,
    },

    // ===== Control flow / Terminators =====
    Jump {
        target: BlockId,
    },
    Branch {
        cond: ValueId,
        true_block: BlockId,
        false_block: BlockId,
    },
    Switch {
        expr: ValueId,
        cases: Vec<(ValueId, BlockId)>,
        default: Option<BlockId>,
    },
    Return,
    EventControl {
        event: ValueId,
        target: BlockId,
    },
    Delay {
        delay: ValueId,
        target: BlockId,
    },
    Wait {
        cond: ValueId,
        target: BlockId,
    },
    Fork {
        branches: Vec<BlockId>,
        join_block: BlockId,
    },
    Join {
        next_block: BlockId,
    },
    Block,
}

// ============================================================================
// Binary / unary operation types
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MIRBinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    BitAnd,
    BitOr,
    BitXor,
    LShift,
    RShift,
    ArithLShift,
    ArithRShift,
    Eq,
    Neq,
    Lt,
    Gt,
    Le,
    Ge,
    LogicalAnd,
    LogicalOr,
    CaseEq,
    CaseNeq,
    WildcardEq,
    WildcardNeq,
    Power,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MIRUnaryOp {
    Not,
    BitNot,
    Neg,
    BitAnd,
    BitOr,
    BitXor,
}

// ============================================================================
// MIR basic block
// ============================================================================

#[derive(Debug, Clone)]
pub struct MIRBlock {
    pub id: BlockId,
    pub name: Option<String>,
    pub insts: Vec<MIRInst>,
    pub preds: Vec<BlockId>,
    pub succs: Vec<BlockId>,
    pub fork_parent: Option<BlockId>,
}

impl MIRBlock {
    pub fn new(id: BlockId) -> Self {
        MIRBlock {
            id,
            name: None,
            insts: Vec::new(),
            preds: Vec::new(),
            succs: Vec::new(),
            fork_parent: None,
        }
    }

    pub fn terminator(&self) -> Option<&MIRInst> {
        self.insts.last().filter(|i| i.is_control())
    }
}

// ============================================================================
// MIR function
// ============================================================================

#[derive(Debug, Clone)]
pub struct MIRFunction {
    pub name: SymbolId,
    pub blocks: Vec<MIRBlock>,
    pub entry: BlockId,
    pub value_count: u32,
    pub signals: Vec<SymbolId>,
}

impl MIRFunction {
    pub fn new(name: SymbolId) -> Self {
        MIRFunction {
            name,
            blocks: Vec::new(),
            entry: BlockId(0),
            value_count: 0,
            signals: Vec::new(),
        }
    }

    pub fn alloc_block(&mut self) -> BlockId {
        let id = BlockId(self.blocks.len() as u32);
        self.blocks.push(MIRBlock::new(id));
        id
    }

    pub fn get_block(&self, id: BlockId) -> &MIRBlock {
        &self.blocks[id.0 as usize]
    }

    pub fn get_block_mut(&mut self, id: BlockId) -> &mut MIRBlock {
        &mut self.blocks[id.0 as usize]
    }

    pub fn alloc_value(&mut self) -> ValueId {
        let vid = ValueId(self.value_count);
        self.value_count += 1;
        vid
    }
}

// ============================================================================
// MIR module
// ============================================================================

#[derive(Debug, Clone)]
pub struct MIRModule {
    pub functions: Vec<MIRFunction>,
    pub symbols: FxHashMap<SymbolId, usize>,
    /// Initial values for signals declared with an initializer
    /// (e.g. `logic a = 8'h0f`). Applied at simulation start,
    /// before the first convergence round.
    pub init: Vec<(SymbolId, FourStateValue)>,
}

impl MIRModule {
    pub fn new() -> Self {
        MIRModule {
            functions: Vec::new(),
            symbols: FxHashMap::default(),
            init: Vec::new(),
        }
    }

    pub fn add_function(&mut self, func: MIRFunction) -> usize {
        let idx = self.functions.len();
        self.symbols.insert(func.name, idx);
        self.functions.push(func);
        idx
    }

    pub fn get_function(&self, name: SymbolId) -> Option<&MIRFunction> {
        self.symbols.get(&name).map(|&i| &self.functions[i])
    }

    pub fn get_function_mut(
        &mut self,
        name: SymbolId,
    ) -> Option<&mut MIRFunction> {
        self.symbols.get(&name).copied().map(move |i| &mut self.functions[i])
    }
}

// ============================================================================
// MIRInst helper methods
// ============================================================================

impl MIRInst {
    pub fn dest(&self) -> Option<ValueId> {
        match self {
            Self::Const { dest, .. }
            | Self::Copy { dest, .. }
            | Self::BinaryOp { dest, .. }
            | Self::UnaryOp { dest, .. }
            | Self::Conditional { dest, .. }
            | Self::Slice { dest, .. }
            | Self::Concatenate { dest, .. }
            | Self::Replicate { dest, .. }
            | Self::Cast { dest, .. }
            | Self::Load { dest, .. }
            | Self::Call { dest, .. }
            | Self::SystemCall { dest, .. }
            | Self::Phi { dest, .. } => Some(*dest),
            _ => None,
        }
    }

    pub fn is_control(&self) -> bool {
        matches!(
            self,
            Self::Jump { .. }
                | Self::Branch { .. }
                | Self::Switch { .. }
                | Self::Return
                | Self::EventControl { .. }
                | Self::Delay { .. }
                | Self::Wait { .. }
                | Self::Fork { .. }
                | Self::Join { .. }
                | Self::Block
        )
    }

    pub fn successors(&self) -> Vec<BlockId> {
        match self {
            Self::Jump { target } => vec![*target],
            Self::Branch { true_block, false_block, .. } => {
                vec![*true_block, *false_block]
            }
            Self::Switch { cases, default, .. } => {
                let mut s: Vec<_> = cases.iter().map(|(_, b)| *b).collect();
                if let Some(d) = default {
                    s.push(*d);
                }
                s
            }
            Self::Fork { branches, .. } => branches.clone(),
            Self::Join { next_block } => vec![*next_block],
            Self::EventControl { target, .. }
            | Self::Delay { target, .. }
            | Self::Wait { target, .. } => vec![*target],
            Self::Return | Self::Block => vec![],
            _ => vec![],
        }
    }

    pub fn src_values(&self) -> Vec<ValueId> {
        match self {
            Self::Const { .. } => vec![],
            Self::Copy { src, .. } => vec![*src],
            Self::BinaryOp { lhs, rhs, .. } => vec![*lhs, *rhs],
            Self::UnaryOp { src, .. } => vec![*src],
            Self::Conditional { cond, true_val, false_val, .. } => {
                vec![*cond, *true_val, *false_val]
            }
            Self::Slice { src, hi, lo, .. } => vec![*src, *hi, *lo],
            Self::Concatenate { operands, .. } => operands.clone(),
            Self::Replicate { count, operand, .. } => vec![*count, *operand],
            Self::Cast { src, .. } => vec![*src],
            Self::Load { .. } => vec![],
            Self::Store { dest, .. } => vec![*dest],
            Self::Call { args, .. } | Self::SystemCall { args, .. } => {
                args.clone()
            }
            Self::Phi { sources, .. } => {
                sources.iter().map(|(_, v)| *v).collect()
            }
            Self::Branch { cond, .. } => vec![*cond],
            Self::Switch { expr, .. } => vec![*expr],
            _ => vec![],
        }
    }
}

// ============================================================================
// 4-state arithmetic wrappers: internal function names for inst.rs
// ============================================================================

/// Evaluate binary op on two FourStateValues (using existing methods)
pub fn eval_binary_fourstate(
    op: MIRBinaryOp,
    lhs: FourStateValue,
    rhs: FourStateValue,
) -> FourStateValue {
    match op {
        MIRBinaryOp::Add => lhs.add(&rhs, None),
        MIRBinaryOp::Sub => lhs.sub(&rhs, None),
        MIRBinaryOp::Mul => lhs.mul(&rhs, None),
        MIRBinaryOp::Div => lhs.div(&rhs, None),
        MIRBinaryOp::Mod => lhs.modulo(&rhs, None),
        MIRBinaryOp::BitAnd => lhs.bit_and(&rhs),
        MIRBinaryOp::BitOr => lhs.bit_or(&rhs),
        MIRBinaryOp::BitXor => lhs.bit_xor(&rhs),
        MIRBinaryOp::LShift => lhs.lshift(&rhs, None),
        MIRBinaryOp::RShift => lhs.rshift(&rhs, None),
        MIRBinaryOp::ArithLShift => lhs.lshift(&rhs, None),
        MIRBinaryOp::ArithRShift => {
            // arithmetic right shift: preserve sign bit
            if lhs.xz_mask != 0 || rhs.xz_mask != 0 {
                return FourStateValue::x();
            }
            let shift = rhs.value as u32;
            if shift >= 64 {
                FourStateValue::from_u64(0)
            } else {
                let result = (lhs.value as i64 >> shift) as u64;
                FourStateValue::from_u64(result)
            }
        }
        MIRBinaryOp::Eq => lhs.eq(&rhs),
        MIRBinaryOp::Neq => lhs.neq(&rhs),
        MIRBinaryOp::Lt => lhs.lt(&rhs),
        MIRBinaryOp::Gt => lhs.gt(&rhs),
        MIRBinaryOp::Le => lhs.le(&rhs),
        MIRBinaryOp::Ge => lhs.ge(&rhs),
        MIRBinaryOp::LogicalAnd => lhs.logical_and(&rhs),
        MIRBinaryOp::LogicalOr => lhs.logical_or(&rhs),
        MIRBinaryOp::CaseEq => FourStateValue::from_bool(lhs == rhs),
        MIRBinaryOp::CaseNeq => FourStateValue::from_bool(lhs != rhs),
        MIRBinaryOp::WildcardEq => {
            // X/Z as wildcard: only compare 0/1 bits, treat rhs
            // X/Z bits as don't-care
            let care_bits = !rhs.xz_mask; // bits in rhs that are not X/Z
            let match_on_care =
                (lhs.value & care_bits) == (rhs.value & care_bits);
            let no_conflict = (lhs.xz_mask & care_bits) == 0;
            FourStateValue::from_bool(match_on_care && no_conflict)
        }
        MIRBinaryOp::WildcardNeq => {
            let care_bits = !rhs.xz_mask;
            let mismatch = (lhs.value & care_bits) != (rhs.value & care_bits);
            let no_conflict = (lhs.xz_mask & care_bits) == 0;
            FourStateValue::from_bool(mismatch || !no_conflict)
        }
        MIRBinaryOp::Power => {
            if lhs.xz_mask != 0 || rhs.xz_mask != 0 {
                FourStateValue::x()
            } else {
                FourStateValue::from_u64(
                    lhs.value.wrapping_pow(rhs.value as u32),
                )
            }
        }
    }
}

/// Evaluate unary op on a FourStateValue
pub fn eval_unary_fourstate(
    op: MIRUnaryOp,
    src: FourStateValue,
) -> FourStateValue {
    match op {
        MIRUnaryOp::Not => FourStateValue::from_bool(!src.to_bool()),
        MIRUnaryOp::BitNot => src.bit_not(),
        MIRUnaryOp::Neg => src.neg(),
        MIRUnaryOp::BitAnd => {
            // reduction &: all bits 1 → 1, any 0 → 0, any X/Z → X
            if src.xz_mask != 0 {
                FourStateValue::x()
            } else if src.value == u64::MAX {
                FourStateValue::one()
            } else {
                FourStateValue::zero()
            }
        }
        MIRUnaryOp::BitOr => {
            if src.xz_mask != 0 {
                FourStateValue::x()
            } else if src.value != 0 {
                FourStateValue::one()
            } else {
                FourStateValue::zero()
            }
        }
        MIRUnaryOp::BitXor => {
            if src.xz_mask != 0 {
                FourStateValue::x()
            } else {
                let mut v = src.value;
                v ^= v >> 32;
                v ^= v >> 16;
                v ^= v >> 8;
                v ^= v >> 4;
                v ^= v >> 2;
                v ^= v >> 1;
                FourStateValue::from_u64(v & 1)
            }
        }
    }
}

/// Bit slice: src[hi:lo]
pub fn eval_slice(src: FourStateValue, hi: u64, lo: u64) -> FourStateValue {
    let width = hi.saturating_sub(lo) + 1;
    let shift = lo as u32;
    let mask = if width >= 64 { u64::MAX } else { (1u64 << width) - 1 };
    FourStateValue {
        value: (src.value >> shift) & mask,
        xz_mask: (src.xz_mask >> shift) & mask,
    }
}

/// Bit concatenation: {op0, op1, ...}; `widths` is the actual
/// bit width of each operand
pub fn eval_concatenate(
    operands: &[FourStateValue],
    widths: &[u32],
) -> FourStateValue {
    let mut value: u64 = 0;
    let mut xz_mask: u64 = 0;
    let mut shift: u32 = 0;
    for (op, &width) in operands.iter().rev().zip(widths.iter().rev()) {
        if shift >= 64 {
            break;
        }
        let w = width.min(64 - shift); // actual bit width, clamp to
        // remaining available bits
        let mask = if w >= 64 { u64::MAX } else { (1u64 << w) - 1 };
        value |= (op.value & mask) << shift;
        xz_mask |= (op.xz_mask & mask) << shift;
        shift += w;
    }
    FourStateValue { value, xz_mask }
}

/// Bit replicate: {count{operand}}
///
/// `result_width` is the total bit width of the result (used to derive
/// the operand field width: `op_width = result_width / count`).
pub fn eval_replicate(
    count: u64,
    operand: FourStateValue,
    result_width: u32,
) -> FourStateValue {
    let cnt = count.min(64) as u32;
    if cnt == 0 {
        return FourStateValue { value: 0, xz_mask: 0 };
    }
    let op_width = result_width / cnt.max(1);
    let op_mask =
        if op_width >= 64 { u64::MAX } else { (1u64 << op_width) - 1 };
    let op_val = operand.value & op_mask;
    let op_xz = operand.xz_mask & op_mask;
    let mut value: u64 = 0;
    let mut xz_mask: u64 = 0;
    for i in 0..cnt {
        let shift = i * op_width;
        if shift >= 64 {
            break;
        }
        value |= op_val << shift;
        xz_mask |= op_xz << shift;
    }
    FourStateValue { value, xz_mask }
}

/// Cast: sign/zero extension or truncation
pub fn eval_cast(
    src: FourStateValue,
    from_width: u32,
    to_width: u32,
    signed: bool,
) -> FourStateValue {
    if to_width == from_width {
        return src;
    }
    if to_width > from_width {
        let f_mask =
            if from_width >= 64 { u64::MAX } else { (1u64 << from_width) - 1 };
        let sign_bit = if signed && from_width > 0 {
            (src.value >> (from_width - 1)) & 1
        } else {
            0
        };
        let t_mask =
            if to_width >= 64 { u64::MAX } else { (1u64 << to_width) - 1 };
        let ext = if sign_bit != 0 && signed { t_mask & !f_mask } else { 0 };
        FourStateValue {
            value: (src.value & f_mask) | ext,
            xz_mask: src.xz_mask & f_mask,
        }
    } else {
        let mask =
            if to_width >= 64 { u64::MAX } else { (1u64 << to_width) - 1 };
        FourStateValue { value: src.value & mask, xz_mask: src.xz_mask & mask }
    }
}

// ============================================================================
// Optimization results
// ============================================================================

#[derive(Debug, Default, Clone)]
pub struct MIROptResult {
    pub changed: bool,
    pub insts_removed: u32,
    pub insts_folded: u32,
}
