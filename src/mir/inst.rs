//! MIR 指令定义
//!
//! MIR 是 HIR（SSA + CFG）降级后的线性指令序列，
//! 用于 JIT 解释执行和 C++ 代码生成。
//!
//! 设计原则：
//! 1. 指令足够底层，便于解释器快速执行
//! 2. 保留 4 态语义（X/Z 传播）
//! 3. 保留时间/事件语义（Delay / EventWait）
//! 4. 保留并行语义（Fork / Join）
//! 5. 指令之间通过 ValueId 传递数据（SSA 风格）

use crate::base::FourStateValue;
use crate::base::{SymbolId, TypeId};
use crate::vhir::{BinaryOpKind, ConstValue, UnaryOpKind};

// ============================================================================
// 值 ID
// ============================================================================

/// MIR 值 ID —— 指向解释器栈帧中的槽位
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ValueId(pub u32);

impl ValueId {
    pub const INVALID: Self = ValueId(u32::MAX);
}

// ============================================================================
// 基本块 ID
// ============================================================================

/// MIR 基本块 ID
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlockId(pub u32);

impl BlockId {
    pub const INVALID: Self = BlockId(u32::MAX);
}

// ============================================================================
// MIR 指令
// ============================================================================

/// MIR 指令
#[derive(Debug, Clone)]
pub enum MIRInst {
    // ========================================================================
    // 常量加载
    // ========================================================================
    /// 加载常量
    Const { dest: ValueId, value: ConstValue, ty: TypeId },

    // ========================================================================
    // 信号/变量访问
    // ========================================================================
    /// 加载信号值
    Load { dest: ValueId, symbol: SymbolId },

    /// 存储信号值
    Store { symbol: SymbolId, src: ValueId },

    // ========================================================================
    // 运算
    // ========================================================================
    /// 二元运算
    Binary {
        dest: ValueId,
        op: BinaryOpKind,
        lhs: ValueId,
        rhs: ValueId,
        ty: TypeId,
    },

    /// 一元运算
    Unary { dest: ValueId, op: UnaryOpKind, operand: ValueId, ty: TypeId },

    /// 条件选择 (MUX)
    Select {
        dest: ValueId,
        cond: ValueId,
        true_val: ValueId,
        false_val: ValueId,
        ty: TypeId,
    },

    // ========================================================================
    // 控制流
    // ========================================================================
    /// 条件分支
    Branch { cond: ValueId, true_target: BlockId, false_target: BlockId },

    /// 无条件跳转
    Jump { target: BlockId },

    /// 函数调用
    Call { func: SymbolId, args: Vec<ValueId>, ret: Option<ValueId> },

    /// 返回
    Return { value: Option<ValueId> },

    // ========================================================================
    // 时间/事件控制
    // ========================================================================
    /// 延时 (#delay)
    Delay { amount: ValueId },

    /// 事件等待 (@(event))
    EventWait { event: ValueId },

    /// 等待 fork 子进程结束
    WaitFork,

    /// 按序等待事件
    WaitOrder { events: Vec<ValueId> },

    // ========================================================================
    // 并行控制
    // ========================================================================
    /// Fork 分支
    Fork { branches: Vec<BlockId>, join: BlockId },

    /// Join 合并
    Join { next: BlockId },

    // ========================================================================
    // 断言
    // ========================================================================
    /// 即时断言
    Assert {
        cond: ValueId,
        label: Option<SymbolId>,
        then_block: Option<BlockId>,
        else_block: Option<BlockId>,
    },

    // ========================================================================
    // Phi (SSA 汇合)
    // ========================================================================
    /// Phi 节点 -> MUX
    Phi { dest: ValueId, operands: Vec<(BlockId, ValueId)>, ty: TypeId },

    // ========================================================================
    // 辅助
    // ========================================================================
    /// 标签（用于调试）
    Label { block: BlockId },

    /// 无操作
    Nop,

    /// 调试输出
    Debug { msg: String, values: Vec<ValueId> },
}

// ============================================================================
// MIR 基本块
// ============================================================================

/// MIR 基本块
#[derive(Debug, Clone)]
pub struct MIRBlock {
    pub id: BlockId,
    pub insts: Vec<MIRInst>,
    pub preds: Vec<BlockId>,
    pub succs: Vec<BlockId>,
}

impl MIRBlock {
    pub fn new(id: BlockId) -> Self {
        MIRBlock { id, insts: Vec::new(), preds: Vec::new(), succs: Vec::new() }
    }

    pub fn push(&mut self, inst: MIRInst) {
        self.insts.push(inst);
    }
}

// ============================================================================
// MIR 函数
// ============================================================================

/// MIR 函数（对应一个 Process 或 Function）
#[derive(Debug, Clone)]
pub struct MIRFunction {
    /// 函数名（Process 名或函数名）
    pub name: SymbolId,
    /// 基本块列表（块 0 是入口）
    pub blocks: Vec<MIRBlock>,
    /// 返回值类型（TypeId::INVALID 表示无返回值）
    pub return_ty: TypeId,
    /// 是否自动（automatic）
    pub automatic: bool,
}

impl MIRFunction {
    pub fn new(name: SymbolId, return_ty: TypeId) -> Self {
        MIRFunction { name, blocks: Vec::new(), return_ty, automatic: false }
    }

    pub fn entry_block(&self) -> BlockId {
        BlockId(0)
    }

    pub fn add_block(&mut self) -> BlockId {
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
}

// ============================================================================
// MIR 模块（顶层容器）
// ============================================================================

/// MIR 模块 —— 包含所有 MIR 函数
#[derive(Debug, Clone)]
pub struct MIRModule {
    pub functions: Vec<MIRFunction>,
    /// 模块名
    pub name: SymbolId,
    /// 4态值存储
    pub values: Vec<FourStateValue>,
}

impl MIRModule {
    pub fn new(name: SymbolId) -> Self {
        MIRModule { functions: Vec::new(), name, values: Vec::new() }
    }

    pub fn add_function(&mut self, func: MIRFunction) {
        self.functions.push(func);
    }

    pub fn allocate_value(&mut self) -> ValueId {
        let id = ValueId(self.values.len() as u32);
        self.values.push(FourStateValue::undefined());
        id
    }
}
