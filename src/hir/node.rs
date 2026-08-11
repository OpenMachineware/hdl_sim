//! HIR node definitions (Sea of Nodes style).
//!
//! Design:
//! - Kinds hold NO NodeId; all edges go through HIRPool's edge vectors.
//! - Each node stores two EdgeRanges: control_in (control flow) and
//!   data_in (data flow / operands / structural children).
//! - TypeId / SymbolId are Copy, so they are inlined in the Kind.
//! - No span on nodes (IR is internal; sema already reported errors).
//! - NodeId is the index into HIRPool::nodes (Vec-backed).

use crate::base::{SymbolId, TypeId};

// Re-export shared types from crate::ir for backward compatibility.
pub use crate::ir_common::ctrl::{AssignKind, JumpKind, LoopKind};
pub use crate::ir_common::node::{EdgeRange, NodeId};
pub use crate::ir_common::ops::{BinaryOpKind, ConstValue, UnaryOpKind};

// ============================================================================
// IRNode
// ============================================================================

/// A HIR node. Its NodeId is its index in HIRPool::nodes (not stored).
#[derive(Debug, Clone)]
pub struct IRNode {
    pub kind: IRKind,
    pub control_in: EdgeRange,
    pub data_in: EdgeRange,
    /// Dead node marker：optimization passes set this when a node is
    /// no longer reachable/referenced.
    pub is_dead: bool,
}

// ============================================================================
// IRKind - node variants (NodeId-free)
// ============================================================================
//
// data_in / control_in conventions per kind:
//
//   Module        data_in: [ports..., signals..., logic...]
//                 (split by port_cnt + signal_cnt stored in the kind)
//   Port          (none)
//   Signal        (none)
//   Instance      data_in: [connection0, connection1, ...]
//   Connection    data_in: [expr]
//
//   Process       control_in: [body...]
//                 data_in:    [event_control?]   (optional sensitivity)
//
//   Delay         (amount inlined; no edges)
//   EventControl  data_in: [signal]
//   Wait          data_in: [cond]
//   Fork          control_in: [branch0, branch1, ...]
//   Join          control_in: [branch0, branch1, ...]
//
//   Assign        data_in: [lhs, rhs]
//   If            data_in: [cond, then, else?]   (else absent => len 2)
//   Case          data_in: [expr, item0, item1, ..., default?]
//   Loop          data_in depends on LoopKind:
//                   For:      [init, cond, step, body]
//                   While:    [cond, body]
//                   DoWhile:  [body, cond]
//                   Repeat:   [count, body]
//                   Forever:  [body]
//                   Foreach:  [array, body]
//   Block         control_in: [stmt0, stmt1, ...]
//
//   Const         (value inlined; no edges)
//   Ref           (none)
//   BinaryOp      data_in: [lhs, rhs]
//   UnaryOp       data_in: [operand]
//   Conditional   data_in: [cond, true_val, false_val]
//   MemberAccess  data_in: [object]
//   Index         data_in: [array, index]
//   Slice         data_in: [array, msb, lsb]
//   Concatenate   data_in: [elem0, elem1, ...]
//   Replicate     data_in: [count, expr]
//   Call          data_in: [arg0, arg1, ...]
//   SystemCall    data_in: [arg0, arg1, ...]
//   Cast          data_in: [expr]
//   Inside        data_in: [expr, set_elem0, set_elem1, ...]
//   Dist          data_in: [expr, item0, item1, ...]
//   DistItem      data_in: [value, weight?]
//   SeqDelay      data_in: [left, delay, right]
//   Param         —
//   Function      data_in: [param0, param1, ..., stmt0, stmt1, ...]

#[derive(Debug, Clone, PartialEq)]
pub enum IRKind {
    // ===== Top-level structure =====
    Module {
        name: SymbolId,
        lang: LangTag,
        port_cnt: u16,
        signal_cnt: u16,
    },
    Port {
        name: SymbolId,
        direction: PortDirection,
        ty: TypeId,
    },
    Signal {
        name: SymbolId,
        ty: TypeId,
        is_reg: bool,
    },
    Instance {
        module_name: SymbolId,
        instance_name: SymbolId,
    },
    Connection {
        port: SymbolId,
    },

    // ===== Function / Task =====
    /// 函数/任务的形参。
    /// direction 默认为 Input（无 direction 时）。
    Param {
        name: SymbolId,
        direction: PortDirection,
        ty: TypeId,
    },
    /// 函数或任务声明。
    /// return_ty == TypeId::INVALID 表示任务（无返回值）。
    /// data_in: [Param0, Param1, ..., Stmt0, Stmt1, ...]
    ///          param_cnt 标注前部 param 的个数。
    Function {
        name: SymbolId,
        return_ty: TypeId,
        param_cnt: u16,
        automatic: bool,
    },

    // ===== Process entry (control-flow root) =====
    Process {
        kind: ProcessKind,
    },

    // ===== Time / event control =====
    Delay {
        amount: ConstValue,
    },
    EventControl {
        edge: Option<EdgeKind>,
    },
    Wait,
    /// `wait fork;` — block until all dynamically spawned sub-processes
    /// (fork..join_none / join_any descendants) have completed.
    WaitFork,
    /// `wait_order(e1, e2, ...);` — block until the listed events occur in
    /// the given order. `data_in` carries the EventControl nodes for each
    /// event in sequence; controlflow ordering is enforced at simulation.
    WaitOrder,
    Fork,
    Join {
        kind: JoinKind,
    },

    // ===== Statements =====
    Assign {
        kind: AssignKind,
    },
    If,
    Case {
        style: CaseStyle,
        has_default: bool,
    },
    Loop {
        kind: LoopKind,
    },
    Block,

    // ===== Expressions (ty inlined) =====
    Const {
        value: ConstValue,
        ty: TypeId,
    },
    Ref {
        symbol: SymbolId,
        ty: TypeId,
    },
    BinaryOp {
        op: BinaryOpKind,
        ty: TypeId,
    },
    UnaryOp {
        op: UnaryOpKind,
        ty: TypeId,
    },
    Conditional {
        ty: TypeId,
    },
    MemberAccess {
        field: SymbolId,
        ty: TypeId,
    },
    Index {
        ty: TypeId,
    },
    Slice {
        ty: TypeId,
    },
    Concatenate {
        ty: TypeId,
    },
    Replicate {
        ty: TypeId,
    },
    Call {
        target: SymbolId,
        ty: TypeId,
    },
    SystemCall {
        name: SymbolId,
        ty: TypeId,
    },
    Cast {
        ty: TypeId,
    },
    Inside,
    Dist,
    DistItem,
    SeqDelay,

    // ===== 连续赋值 =====
    /// 连续赋值: assign lhs = rhs; （组合逻辑）
    /// data_in: [lhs, rhs]
    ContinuousAssign,

    // ===== 断言/覆盖率 =====
    /// 即时断言: assert(expr);
    /// data_in: [expr]
    ImmediateAssert {
        label: Option<SymbolId>,
    },
    /// 并发断言: assert property (expr);
    /// data_in: [expr]
    ConcurrentAssert {
        label: Option<SymbolId>,
    },
    /// 假设: assume property (expr);
    /// data_in: [expr]
    Assume {
        label: Option<SymbolId>,
    },
    /// 覆盖: cover property (expr);
    /// data_in: [expr]
    Cover {
        label: Option<SymbolId>,
    },
    /// 覆盖率组: covergroup name { ... }
    Covergroup {
        name: SymbolId,
    },
    /// 覆盖点: coverpoint expr { bins ... }
    Coverpoint {
        name: SymbolId,
    },

    // ===== 层次路径 =====
    /// 层次路径引用: top.u1.sig
    /// data_in: [HierPathSegment(top), HierPathSegment(u1), HierPathSegment(sig)]
    /// 每个 segment 是一个 HierPathSegment 节点。
    HierPath {
        ty: TypeId,
    },
    /// 层次路径的一个分段（符号名）。
    HierPathSegment {
        symbol: SymbolId,
    },

    // ===== 事件推导占位 =====
    /// 通配事件: @(*)
    /// 用于 `always_comb` / `always_latch` 的敏感列表推导
    EventWildcard,

    // ===== 结构体/数组操作 =====
    /// 结构体成员访问: struct.field
    /// data_in: [struct_expr]
    StructFieldAccess {
        field: SymbolId,
        ty: TypeId,
    },
    /// 数组元素访问: array[index]
    /// data_in: [array_expr, index_expr]
    ArrayAccess {
        ty: TypeId,
    },

    // ===== 控制流跳转 =====
    /// 控制流跳转: break/continue/return/disable
    /// data_in: 若为 Return，则包含返回值表达式（可选空）
    Jump {
        kind: JumpKind,
    },

    // ===== 覆盖率交叉 =====
    /// 覆盖率交叉: cross a, b { ... }
    /// data_in: [] (交叉覆盖点在 HIR 阶段展开)
    CoverCross {
        name: SymbolId,
    },

    // ===== HIR 层占位（后续扩展） =====
    /// HIR 基本块（由 HIR Pass 生成）
    HIRBasicBlock {
        block_id: u32,
    },
    /// HIR Phi 节点（由 SSA 构造生成）
    HIRPhi {
        ty: TypeId,
    },
}

// ============================================================================
// HIR-specific helper enums
// ============================================================================

/// Module-level language tag (nodes themselves are language-agnostic).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LangTag {
    SystemVerilog,
    Verilog,
    Vhdl,
    Chisel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortDirection {
    Input,
    Output,
    Inout,
    Ref,
    Clocking,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeKind {
    Posedge,
    Negedge,
    Edge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessKind {
    Always,
    AlwaysFF,
    AlwaysComb,
    AlwaysLatch,
    Initial,
    Final,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinKind {
    All,
    Any,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaseStyle {
    Case,
    CaseX,
    CaseZ,
}
