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
        /// Initializer expression (e.g. `logic a = 8'h0f`), if any.
        /// Points to an expression node in the pool (usually a `Const`).
        init: Option<NodeId>,
    },
    Instance {
        module_name: SymbolId,
        instance_name: SymbolId,
    },
    Connection {
        port: SymbolId,
    },

    // ===== Function / Task =====
    /// A parameter of a function/task.
    /// direction defaults to Input (when no direction is given).
    Param {
        name: SymbolId,
        direction: PortDirection,
        ty: TypeId,
    },
    /// A function or task declaration.
    /// return_ty == TypeId::INVALID means a task (no return value).
    /// data_in: [Param0, Param1, ..., Stmt0, Stmt1, ...]
    ///          param_cnt marks the number of leading params.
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

    // ===== Continuous assignment =====
    /// Continuous assignment: assign lhs = rhs; (combinational logic)
    /// data_in: [lhs, rhs]
    ContinuousAssign,

    // ===== Assertions / coverage =====
    /// Immediate assertion: assert(expr);
    /// data_in: [expr]
    ImmediateAssert {
        label: Option<SymbolId>,
    },
    /// Concurrent assertion: assert property (expr);
    /// data_in: [expr]
    ConcurrentAssert {
        label: Option<SymbolId>,
    },
    /// Assumption: assume property (expr);
    /// data_in: [expr]
    Assume {
        label: Option<SymbolId>,
    },
    /// Cover: cover property (expr);
    /// data_in: [expr]
    Cover {
        label: Option<SymbolId>,
    },
    /// Coverage group: covergroup name { ... }
    Covergroup {
        name: SymbolId,
    },
    /// Coverage point: coverpoint expr { bins ... }
    Coverpoint {
        name: SymbolId,
    },

    // ===== Hierarchical paths =====
    /// Hierarchical path reference: top.u1.sig
    /// data_in: [HierPathSegment(top), HierPathSegment(u1), HierPathSegment(sig)]
    /// Each segment is a HierPathSegment node.
    HierPath {
        ty: TypeId,
    },
    /// A single segment of a hierarchical path (a symbol name).
    HierPathSegment {
        symbol: SymbolId,
    },

    // ===== Event-inference placeholder =====
    /// Wildcard event: @(*)
    /// Used for sensitivity-list inference of `always_comb` / `always_latch`
    EventWildcard,

    // ===== Struct / array operations =====
    /// Struct member access: struct.field
    /// data_in: [struct_expr]
    StructFieldAccess {
        field: SymbolId,
        ty: TypeId,
    },
    /// Array element access: array[index]
    /// data_in: [array_expr, index_expr]
    ArrayAccess {
        ty: TypeId,
    },

    // ===== Control-flow jumps =====
    /// Control-flow jump: break/continue/return/disable
    /// data_in: if Return, holds the return-value expression (optionally empty)
    Jump {
        kind: JumpKind,
    },

    // ===== Coverage cross =====
    /// Coverage cross: cross a, b { ... }
    /// data_in: [] (the cross point is expanded in the HIR phase)
    CoverCross {
        name: SymbolId,
    },

    // ===== HIR-layer placeholders (future extensions) =====
    /// HIR basic block (produced by the HIR pass)
    HIRBasicBlock {
        block_id: u32,
    },
    /// HIR Phi node (produced by SSA construction)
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
