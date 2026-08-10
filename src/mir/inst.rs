// src/mir/inst.rs

//! MIR 指令定义
//!
//! MIR 是 HIR（VHIR/SSA CFG）的下游，采用扁平三地址码，尽可能直接驱动4态解释器和JIT。
//!
//! 设计目标（参考 `TODO_zh.md`）：
//! 1. 三地址码（TAC）：每个操作 `dest = op lhs, rhs`（或一元 `dest = op src`）
//! 2. SSA-like（非严格SSA）：每个 ValueId 只写入一次；Phi 在块开头
//! 3. 显式 4 态：所有值使用 `FourStateValue`（0/1/X/Z），逻辑/算术运算携带 4 态语义
//! 4. 控制流：基本块 + Terminator（Jump/Branch/Switch/Return/Fork/Join/EventControl/Delay/Wait/Block）
//! 5. 可解释执行：结构足够简单，适合解释器和 JIT 编译

use crate::base::FourStateValue;
use crate::base::SymbolId;
use crate::base::TypeId;
use rustc_hash::FxHashMap;

// ============================================================================
// 值 ID 和基本块 ID
// ============================================================================

/// 值 ID（MIR 层的寄存器/槽位）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ValueId(pub u32);

impl ValueId {
    pub const INVALID: Self = ValueId(u32::MAX);
}

/// 基本块 ID
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlockId(pub u32);

impl BlockId {
    pub const INVALID: Self = BlockId(u32::MAX);
}

// ============================================================================
// MIR 指令
// ============================================================================

#[derive(Debug, Clone)]
pub enum MIRInst {
    // ---- 常量 ----
    Const {
        dest: ValueId,
        value: FourStateValue,
        ty: TypeId,
    },

    // ---- 移动/复制 ----
    Copy {
        dest: ValueId,
        src: ValueId,
    },

    // ---- 二元运算（全四态语义） ----
    BinaryOp {
        dest: ValueId,
        op: MIRBinaryOp,
        lhs: ValueId,
        rhs: ValueId,
        ty: TypeId,
    },

    // ---- 一元运算 ----
    UnaryOp {
        dest: ValueId,
        op: MIRUnaryOp,
        src: ValueId,
        ty: TypeId,
    },

    // ---- 条件选择 ----
    Conditional {
        dest: ValueId,
        cond: ValueId,
        true_val: ValueId,
        false_val: ValueId,
        ty: TypeId,
    },

    // ---- 位切片 ----
    Slice {
        dest: ValueId,
        src: ValueId,
        hi: ValueId,
        lo: ValueId,
        ty: TypeId,
    },

    // ---- 位拼接 ----
    Concatenate {
        dest: ValueId,
        operands: Vec<ValueId>,
        ty: TypeId,
    },

    // ---- 位复制 ----
    Replicate {
        dest: ValueId,
        count: ValueId,
        operand: ValueId,
        ty: TypeId,
    },

    // ---- 类型转换 ----
    Cast {
        dest: ValueId,
        src: ValueId,
        from_ty: TypeId,
        to_ty: TypeId,
    },

    // ---- 信号访问 ----
    Load {
        dest: ValueId,
        symbol: SymbolId,
        ty: TypeId,
    },
    Store {
        dest: ValueId,
        symbol: SymbolId,
    },

    // ---- 函数调用 ----
    Call {
        dest: ValueId,
        name: SymbolId,
        args: Vec<ValueId>,
        ty: TypeId,
    },
    SystemCall {
        dest: ValueId,
        name: SymbolId,
        args: Vec<ValueId>,
        ty: TypeId,
    },

    // ---- Phi 节点 ----
    Phi {
        dest: ValueId,
        sources: Vec<(BlockId, ValueId)>,
        ty: TypeId,
    },

    // ===== 控制流 / 终止符 =====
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
// 二元/一元运算类型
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
// MIR 基本块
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
// MIR 函数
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
// MIR 模块
// ============================================================================

#[derive(Debug, Clone)]
pub struct MIRModule {
    pub functions: Vec<MIRFunction>,
    pub symbols: FxHashMap<SymbolId, usize>,
}

impl MIRModule {
    pub fn new() -> Self {
        MIRModule { functions: Vec::new(), symbols: FxHashMap::default() }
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
// MIRInst 辅助方法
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
// 四态算术外覆：适配 inst.rs 内部所需的函数名
// ============================================================================

/// 对两个 FourStateValue 执行二元运算（使用现有的 FourStateValue 方法）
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
            // 算术右移：保留符号位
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
        MIRBinaryOp::Eq => FourStateValue::from_bool(lhs.eq(&rhs)),
        MIRBinaryOp::Neq => FourStateValue::from_bool(lhs.neq(&rhs)),
        MIRBinaryOp::Lt => FourStateValue::from_bool(lhs.lt(&rhs)),
        MIRBinaryOp::Gt => FourStateValue::from_bool(lhs.gt(&rhs)),
        MIRBinaryOp::Le => FourStateValue::from_bool(lhs.le(&rhs)),
        MIRBinaryOp::Ge => FourStateValue::from_bool(lhs.ge(&rhs)),
        MIRBinaryOp::LogicalAnd => {
            FourStateValue::from_bool(lhs.logical_and(&rhs))
        }
        MIRBinaryOp::LogicalOr => {
            FourStateValue::from_bool(lhs.logical_or(&rhs))
        }
        MIRBinaryOp::CaseEq => FourStateValue::from_bool(lhs == rhs),
        MIRBinaryOp::CaseNeq => FourStateValue::from_bool(lhs != rhs),
        MIRBinaryOp::WildcardEq => {
            // X/Z 作通配：仅比较 0/1 位，将 rhs 的 X/Z 位作为 don't-care
            let care_bits = !rhs.xz_mask; // rhs 中非 X/Z 的位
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

/// 对 FourStateValue 执行一元运算
pub fn eval_unary_fourstate(
    op: MIRUnaryOp,
    src: FourStateValue,
) -> FourStateValue {
    match op {
        MIRUnaryOp::Not => FourStateValue::from_bool(!src.to_bool()),
        MIRUnaryOp::BitNot => src.bit_not(),
        MIRUnaryOp::Neg => src.neg(),
        MIRUnaryOp::BitAnd => {
            // 规约 &：所有位全 1 → 1，含 0 → 0，含 X/Z → X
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

/// 位切片: src[hi:lo]
pub fn eval_slice(src: FourStateValue, hi: u64, lo: u64) -> FourStateValue {
    let width = hi.saturating_sub(lo) + 1;
    let shift = lo as u32;
    let mask = if width >= 64 { u64::MAX } else { (1u64 << width) - 1 };
    FourStateValue {
        value: (src.value >> shift) & mask,
        xz_mask: (src.xz_mask >> shift) & mask,
    }
}

/// 位拼接：{op0, op1, ...}
pub fn eval_concatenate(operands: &[FourStateValue]) -> FourStateValue {
    let mut value: u64 = 0;
    let mut xz_mask: u64 = 0;
    let mut shift: u32 = 0;
    for op in operands.iter().rev() {
        if shift >= 64 {
            break;
        }
        let w = 64 - shift; // 剩余可用位宽
        value |= (op.value & ((1u64 << w) - 1)) << shift;
        xz_mask |= (op.xz_mask & ((1u64 << w) - 1)) << shift;
        shift = shift.saturating_add(64);
    }
    FourStateValue { value, xz_mask }
}

/// 位复制：{count{operand}}
pub fn eval_replicate(count: u64, operand: FourStateValue) -> FourStateValue {
    let mut value: u64 = 0;
    let mut xz_mask: u64 = 0;
    for i in 0..count.min(64) {
        value |= (operand.value & 1) << i;
        xz_mask |= (operand.xz_mask & 1) << i;
    }
    FourStateValue { value, xz_mask }
}

/// Cast：符号/零扩展 或 截断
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
// 优化结果
// ============================================================================

#[derive(Debug, Default, Clone)]
pub struct MIROptResult {
    pub changed: bool,
    pub insts_removed: u32,
    pub insts_folded: u32,
}
