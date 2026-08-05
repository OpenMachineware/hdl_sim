//! VHIR 节点定义
//!
//! Sea of Nodes 风格：每个节点分配在内存池中，通过 NodeId 引用

use crate::base::{Span, StringId, SymbolId, TypeId};
use std::fmt;

// ============================================================================
// NodeId — 全局唯一节点句柄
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
// VHIR 节点类型
// ============================================================================

/// VHIR 节点
#[derive(Debug, Clone)]
pub struct VHIRNode {
    /// 节点 ID
    pub id: NodeId,
    /// 节点类型
    pub kind: VHIRKind,
    /// 源位置
    pub span: Span,
    /// 出边列表（指向其他节点的 ID）
    pub edges: Vec<NodeId>,
    /// 类型 ID（如果已知）
    pub ty: Option<TypeId>,
}

impl VHIRNode {
    pub fn new(id: NodeId, kind: VHIRKind, span: Span) -> Self {
        VHIRNode { id, kind, span, edges: Vec::new(), ty: None }
    }

    pub fn with_edge(mut self, edge: NodeId) -> Self {
        self.edges.push(edge);
        self
    }

    pub fn with_edges(mut self, edges: Vec<NodeId>) -> Self {
        self.edges = edges;
        self
    }

    pub fn with_ty(mut self, ty: TypeId) -> Self {
        self.ty = Some(ty);
        self
    }
}

// ============================================================================
// VHIRKind — 节点类型枚举
// ============================================================================

/// VHIR 节点类型
#[derive(Debug, Clone)]
pub enum VHIRKind {
    // ========================================================================
    // 顶层结构
    // ========================================================================
    /// 模块根节点
    Module {
        name: SymbolId,
        ports: Vec<NodeId>,   // 指向 Port 节点
        signals: Vec<NodeId>, // 指向 Signal 节点
        logic: Vec<NodeId>,   // 指向 Logic 节点
    },

    /// 端口
    Port {
        name: SymbolId,
        direction: PortDirection,
        ty: TypeId,
    },

    /// 信号（reg / wire）
    Signal {
        name: SymbolId,
        ty: TypeId,
        is_reg: bool,
    },

    // ========================================================================
    // 逻辑块
    // ========================================================================
    /// 连续赋值: assign lhs = rhs
    ContinuousAssign {
        lhs: NodeId,
        rhs: NodeId,
    },

    /// 过程块: always @(event) { ... }
    ProceduralBlock {
        event: Option<NodeId>, // Event 节点
        stmts: Vec<NodeId>,    // 语句节点列表
    },

    /// 实例化: module_name inst_name ( .port(expr), ... )
    Instance {
        module_name: SymbolId,
        instance_name: SymbolId,
        connections: Vec<NodeId>, // Connection 节点
    },

    // ========================================================================
    // 语句
    // ========================================================================
    /// 阻塞赋值: lhs = rhs
    BlockingAssign {
        lhs: NodeId,
        rhs: NodeId,
    },

    /// 非阻塞赋值: lhs <= rhs
    NonblockingAssign {
        lhs: NodeId,
        rhs: NodeId,
    },

    /// If 语句
    If {
        cond: NodeId,
        then_branch: NodeId,
        else_branch: Option<NodeId>,
    },

    /// Case 语句
    Case {
        expr: NodeId,
        items: Vec<NodeId>, // CaseItem 节点
        default: Option<NodeId>,
    },

    /// For 循环
    For {
        init: NodeId,
        cond: NodeId,
        step: NodeId,
        body: NodeId,
    },

    /// While 循环
    While {
        cond: NodeId,
        body: NodeId,
    },

    /// Begin/End 块
    Block {
        stmts: Vec<NodeId>,
    },

    /// 表达式语句
    ExprStmt {
        expr: NodeId,
    },

    /// 空语句
    Empty,

    // ========================================================================
    // 表达式
    // ========================================================================
    /// 常量
    Const {
        value: ConstValue,
    },

    /// 变量引用
    VarRef {
        symbol: SymbolId,
    },

    /// 二元运算
    BinaryOp {
        op: BinaryOpKind,
        lhs: NodeId,
        rhs: NodeId,
    },

    /// 一元运算
    UnaryOp {
        op: UnaryOpKind,
        operand: NodeId,
    },

    /// 成员检测: expr inside { set }
    Inside {
        expr: NodeId,
        set: Vec<NodeId>,
    },

    /// dist 单项: value := weight 或 value :/ weight
    DistItem {
        value: NodeId,
        weight: Option<NodeId>,
    },
    /// 分布约束: expr dist { items }
    Dist {
        expr: NodeId,
        items: Vec<NodeId>, // 每个元素是 DistItem 的 NodeId
    },

    /// 序列延迟: a ##1 b
    SeqDelay {
        left: NodeId,
        delay: NodeId,
        right: NodeId,
    },

    /// 条件表达式 (cond ? true : false)
    Conditional {
        cond: NodeId,
        true_val: NodeId,
        false_val: NodeId,
    },

    /// 成员访问: object.field
    MemberAccess {
        object: NodeId,
        field: SymbolId,
    },

    /// 索引: array[index]
    Index {
        array: NodeId,
        index: NodeId,
    },

    /// 切片: array[msb:lsb]
    Slice {
        array: NodeId,
        msb: NodeId,
        lsb: NodeId,
    },

    /// 连接: { a, b, c }
    Concatenate {
        elems: Vec<NodeId>,
    },

    /// 复制: { count { expr } }
    Replicate {
        count: NodeId,
        expr: NodeId,
    },

    /// 函数调用
    Call {
        func: NodeId,
        args: Vec<NodeId>,
    },

    /// 系统调用 ($display, $time, etc.)
    SystemCall {
        name: SymbolId,
        args: Vec<NodeId>,
    },

    /// 类型转换
    Cast {
        ty: TypeId,
        expr: NodeId,
    },

    // ========================================================================
    // 事件
    // ========================================================================
    /// 事件: @(posedge clk) 或 @(negedge clk) 或 @(clk)
    Event {
        edge: Option<EdgeKind>,
        expr: NodeId,
    },

    // ========================================================================
    // 连接
    // ========================================================================
    /// 端口连接: .port(expr)
    Connection {
        port: SymbolId,
        expr: NodeId,
    },

    // ========================================================================
    // Case 项
    // ========================================================================
    CaseItem {
        patterns: Vec<NodeId>,
        stmt: NodeId,
    },
}

// ============================================================================
// 辅助类型
// ============================================================================

/// 端口方向
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortDirection {
    Input,
    Output,
    Inout,
    Ref,
    Clocking,
}

/// 事件边沿类型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeKind {
    Posedge,
    Negedge,
    Edge,
}

/// 二元操作符
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOpKind {
    // 算术
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Power,
    // 移位
    LShift,
    RShift,
    ArithLShift,
    ArithRShift,
    // 关系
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
    // 逻辑
    LogicalAnd,
    LogicalOr,
    // 位运算
    BitAnd,
    BitOr,
    BitXor,
    BitXnor,
    // 其他
    Inside,
    Dist,
    Matches,
    Implication,
    Equivalence,
}

/// 一元操作符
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

/// 常量值
#[derive(Debug, Clone, PartialEq)]
pub enum ConstValue {
    Int(u64),
    Real(f64),
    String(StringId),
    Time(f64),
    Undefined,
    X, // 4态 x
    Z, // 4态 z
}

/// 顶层 VHIR 模块（用于构建器返回）
#[derive(Debug, Clone)]
pub struct VHIRModule {
    pub name: SymbolId,
    pub ports: Vec<NodeId>,
    pub signals: Vec<NodeId>,
    pub logic: Vec<NodeId>,
    pub span: Span,
}

// ============================================================================
// 便捷类型别名
// ============================================================================

/// VHIR 逻辑块类型（简化引用）
pub type VHIRLogic = VHIRKind;
/// VHIR 表达式类型
pub type VHIRExpr = VHIRKind;
/// VHIR 语句类型
pub type VHIRStmt = VHIRKind;
/// VHIR 事件类型
pub type VHIREvent = VHIRKind;
/// VHIR 连接类型
pub type VHIRConnection = VHIRKind;
/// VHIR 端口类型
pub type VHIRPort = VHIRKind;
/// VHIR 信号类型
pub type VHIRSignal = VHIRKind;
