//! VHIR node definitions (Sea of Nodes style).
//!
//! Design:
//! - Kinds hold NO NodeId; all edges go through IRPool's edge vectors.
//! - Each node stores two EdgeRanges: control_in (control flow) and
//!   data_in (data flow / operands / structural children).
//! - TypeId / SymbolId are Copy, so they are inlined in the Kind.
//! - No span on nodes (IR is internal; sema already reported errors).
//! - NodeId is the index into IRPool::nodes (Vec-backed).

use crate::base::{StringId, SymbolId, TypeId};
use std::fmt;

// ============================================================================
// NodeId - global node handle (index into IRPool::nodes)
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub u32);

impl NodeId {
    pub const INVALID: Self = NodeId(u32::MAX);
    pub const ROOT: Self = NodeId(0);

    pub fn is_valid(&self) -> bool {
        self.0 != u32::MAX
    }
}

impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "n{}", self.0)
    }
}

// ============================================================================
// EdgeRange - contiguous slice [offset, offset+len) in an edge vector
// ============================================================================

#[derive(Debug, Clone, Copy, Default)]
pub struct EdgeRange {
    pub offset: u32,
    pub len: u16,
}

// ============================================================================
// IRNode
// ============================================================================

/// A VHIR node. Its NodeId is its index in IRPool::nodes (not stored).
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

#[derive(Debug, Clone)]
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
// Helper enums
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
pub enum AssignKind {
    Blocking,
    NonBlocking,
    Continuous,
    /// `force lhs = rhs;` — override net/variable from anywhere.
    Force,
    /// `release lhs;` — release a previously forced net/variable.
    Release,
    /// `deassign lhs;` — remove procedural continuous assignment.
    Deassign,
}

/// 控制流跳转类型。
/// VHIR 阶段保留语义，HIR 建 CFG 时据此产生正确的终结指令。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpKind {
    /// `break;` — 跳出当前循环或 case。
    Break,
    /// `continue;` — 跳至当前循环的下一迭代。
    Continue,
    /// `return;` 或 `return expr;` — 从函数/任务返回。
    /// 若带表达式，则作为 `Jump` 节点的 data_in[0]。
    Return,
    /// `disable name;` — 停止命名块或任务。
    Disable,
    /// `disable fork;` — 停止所有当前 fork 子进程。
    DisableFork,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaseStyle {
    Case,
    CaseX,
    CaseZ,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopKind {
    For,
    While,
    DoWhile,
    Repeat,
    Forever,
    Foreach,
}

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
