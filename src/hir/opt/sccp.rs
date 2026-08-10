//! 稀疏条件常量传播 (SCCP)
//!
//! 同时进行常量传播和不可达代码消除。
//! 利用 SSA 信息通过 phi 节点传播常量，常量条件使更多分支可达/不可达，
//! 而可达性变化又使更多 phi 被解析 → 更多常量被发现 → 双向增强直到 fixpoint。
//!
//! 算法：
//! 1. 初始化所有值节点为 Undef，常量节点为 Constant
//! 2. 入口块可达
//! 3. 可执行 CFG 边 + SSA 数据边交替传播
//! 4. fixpoint 后：替换 Const 值、标记不可达块为 dead

use crate::hir::cfg::BasicBlockId;
use crate::hir::opt::{Pass, PassContext, PassResult};
use crate::hir::ssa::SSAInfo;
use crate::vhir::{
    BinaryOpKind, ConstValue, IRKind, NodeId, OptPool, UnaryOpKind,
};
use rustc_hash::FxHashMap;
use rustc_hash::FxHashSet;

pub struct SCCPPass;

/// 格值：⊥(Undef) → Constant → ⊤(Overdefined)
#[derive(Debug, Clone, PartialEq)]
enum Lattice {
    Undef,
    Constant(ConstValue),
    Overdefined,
}

impl Lattice {
    fn from_const_value(v: &ConstValue) -> Self {
        Lattice::Constant(v.clone())
    }

    fn meet(&self, other: &Lattice) -> Lattice {
        match (self, other) {
            (Lattice::Undef, b) => b.clone(),
            (a, Lattice::Undef) => a.clone(),
            (Lattice::Constant(a), Lattice::Constant(b)) => {
                if a == b {
                    Lattice::Constant(a.clone())
                } else {
                    Lattice::Overdefined
                }
            }
            _ => Lattice::Overdefined,
        }
    }
}

impl<'a> Pass<'a> for SCCPPass {
    fn name(&self) -> &str {
        "sccp"
    }

    fn run(
        &mut self,
        pool: &mut OptPool<'a>,
        ctx: &mut PassContext,
    ) -> PassResult {
        let mut result = PassResult::default();

        // 如果没有 SSA 信息，退化为简单常量传播
        let ssa_info = match ctx.ssa_info {
            Some(s) => s,
            None => return result,
        };

        // 收集所有可达节点 + 构建 use-def 链
        let mut all_nodes = Vec::new();
        let mut seen = FxHashSet::default();
        for (_bid, nodes) in &ctx.block_nodes {
            for &node in nodes {
                collect_reachable(pool, node, &mut all_nodes, &mut seen);
            }
        }

        // 反向 use map：谁用了我？
        let mut uses: FxHashMap<NodeId, Vec<NodeId>> = FxHashMap::default();
        for &n in &all_nodes {
            for &child in pool.data_in(n) {
                uses.entry(child).or_default().push(n);
            }
        }

        // 格初始化
        let mut lattice: FxHashMap<NodeId, Lattice> = FxHashMap::default();
        for &n in &all_nodes {
            let lat = match pool.kind(n) {
                IRKind::Const { value, .. } => Lattice::from_const_value(value),
                _ => Lattice::Undef,
            };
            lattice.insert(n, lat);
        }

        // 可达块：入口块始终可达
        let mut reachable: FxHashSet<BasicBlockId> = FxHashSet::default();
        if let Some((entry_bid, _)) = ctx.block_nodes.first() {
            reachable.insert(*entry_bid);
        }

        // 标记块内节点为"在 SSA worklist 中"
        // SSA worklist = 所有初始非 Const 节点
        let mut ssa_wl: Vec<NodeId> = Vec::new();
        {
            for (_bid, nodes) in &ctx.block_nodes {
                for &n in nodes {
                    if !matches!(pool.kind(n), IRKind::Const { .. }) {
                        ssa_wl.push(n);
                    }
                }
            }
            // 也包含 data_in 子节点
            for &n in &all_nodes {
                if !matches!(pool.kind(n), IRKind::Const { .. })
                    && !ssa_wl.contains(&n)
                {
                    ssa_wl.push(n);
                }
            }
        }

        // 循环到 fixpoint
        let mut revisited = FxHashSet::default();
        while !ssa_wl.is_empty() {
            let node = ssa_wl.pop().unwrap();

            // 跳过不可达块中的节点
            let block = find_block(node, ctx);
            if let Some(bid) = block {
                if !reachable.contains(&bid) {
                    continue;
                }
            }

            let old_lat = lattice.get(&node).cloned().unwrap_or(Lattice::Undef);
            let new_lat = evaluate_node(node, pool, &lattice, ctx, ssa_info);

            if new_lat != old_lat {
                let is_meaningful = match &new_lat {
                    Lattice::Constant(_) => true,
                    Lattice::Overdefined => {
                        matches!(old_lat, Lattice::Constant(_))
                    }
                    Lattice::Undef => false,
                };
                if is_meaningful {
                    result.changed = true;
                }
                if matches!(new_lat, Lattice::Constant(_)) {
                    result.propagated += 1;
                }
                lattice.insert(node, new_lat);

                // 如果是 If 节点且条件变成常量 → 标记分支可达/不可达
                if let IRKind::If = pool.kind(node) {
                    if let Lattice::Constant(ConstValue::Int(v)) =
                        lattice.get(&node).unwrap()
                    {
                        let ctrl = pool.control_in(node);
                        // control_in: [cond, then_branch_block?, else_branch_block?]
                        if *v == 0 {
                            // else 分支
                            if ctrl.len() > 2 {
                                if let Some(bid) =
                                    node_to_block_id(ctrl[2], ctx)
                                {
                                    reachable.insert(bid);
                                }
                            }
                            // then 分支不可达
                            if ctrl.len() > 1 {
                                if let Some(bid) =
                                    node_to_block_id(ctrl[1], ctx)
                                {
                                    // 不插入 reachable
                                    mark_block_dead(
                                        pool,
                                        bid,
                                        ctx,
                                        &mut result,
                                    );
                                }
                            }
                        } else {
                            // then 分支
                            if ctrl.len() > 1 {
                                if let Some(bid) =
                                    node_to_block_id(ctrl[1], ctx)
                                {
                                    reachable.insert(bid);
                                }
                            }
                            if ctrl.len() > 2 {
                                if let Some(bid) =
                                    node_to_block_id(ctrl[2], ctx)
                                {
                                    mark_block_dead(
                                        pool,
                                        bid,
                                        ctx,
                                        &mut result,
                                    );
                                }
                            }
                        }
                    }
                }

                // 将使用者加入 SSA worklist
                if let Some(users) = uses.get(&node) {
                    for &user in users {
                        if revisited.insert(user) {
                            ssa_wl.push(user);
                        }
                    }
                }
            }
        }

        // 应用替换
        let mut const_cache: FxHashMap<(u64, crate::base::TypeId), NodeId> =
            FxHashMap::default();

        for &node in &all_nodes {
            if pool.is_dead(node) {
                continue;
            }
            // 只替换纯值节点为常量
            let node_ty = ty_of(pool, node);
            if !matches!(
                pool.kind(node),
                IRKind::BinaryOp { .. }
                    | IRKind::UnaryOp { .. }
                    | IRKind::Conditional { .. }
            ) {
                continue;
            }

            if let Some(Lattice::Constant(cv)) = lattice.get(&node) {
                if let ConstValue::Int(v) = cv {
                    let repl = *const_cache
                        .entry((*v, node_ty))
                        .or_insert_with(|| {
                            pool.alloc_node(
                                IRKind::Const {
                                    value: ConstValue::Int(*v),
                                    ty: node_ty,
                                },
                                &[],
                                &[],
                            )
                        });
                    replace_all_refs(pool, node, repl);
                    pool.mark_dead(node);
                    result.propagated += 1;
                    result.changed = true;
                }
            }
        }

        result
    }
}

/// 获取节点的类型（用于创建等价 Const 节点）
fn ty_of(pool: &OptPool, node: NodeId) -> crate::base::TypeId {
    match pool.kind(node) {
        IRKind::BinaryOp { ty, .. } => *ty,
        IRKind::UnaryOp { ty, .. } => *ty,
        // Conditional 没有 ty 字段，从 data_in[1] (true_value) 获取类型
        IRKind::Conditional { .. } => {
            let di = pool.data_in(node);
            if di.len() > 1 {
                return ty_of(pool, di[1]);
            }
            crate::base::TypeId(0)
        }
        IRKind::Const { ty, .. } => *ty,
        IRKind::Ref { ty, .. } => *ty,
        _ => crate::base::TypeId(0),
    }
}

/// 找到节点所属的块（通过 control_in 追溯）
fn find_block(node: NodeId, ctx: &PassContext) -> Option<BasicBlockId> {
    for (bid, nodes) in &ctx.block_nodes {
        if nodes.contains(&node) {
            return Some(*bid);
        }
    }
    None
}

fn node_to_block_id(node: NodeId, ctx: &PassContext) -> Option<BasicBlockId> {
    find_block(node, ctx)
}

/// 标记不可达块内的所有顶级节点为 dead
fn mark_block_dead(
    pool: &mut OptPool,
    bid: BasicBlockId,
    ctx: &PassContext,
    result: &mut PassResult,
) {
    for (b, nodes) in &ctx.block_nodes {
        if *b == bid {
            for &n in nodes {
                if !pool.is_dead(n) {
                    pool.mark_dead(n);
                    result.dead_nodes += 1;
                    result.changed = true;
                }
            }
            break;
        }
    }
}

/// 评估节点在当前格信息下的值
fn evaluate_node(
    node: NodeId,
    pool: &OptPool,
    lattice: &FxHashMap<NodeId, Lattice>,
    ctx: &PassContext,
    ssa: &SSAInfo,
) -> Lattice {
    let kind = pool.kind(node);

    match kind {
        // 常量始终返回其值
        IRKind::Const { value, .. } => Lattice::from_const_value(value),

        // BinaryOp：评估两个操作数
        IRKind::BinaryOp { op, .. } => {
            let data = pool.data_in(node);
            if data.len() < 2 {
                return Lattice::Undef;
            }
            let l = lattice.get(&data[0]).cloned().unwrap_or(Lattice::Undef);
            let r = lattice.get(&data[1]).cloned().unwrap_or(Lattice::Undef);
            eval_binary(*op, &l, &r)
        }

        // UnaryOp
        IRKind::UnaryOp { op, .. } => {
            let data = pool.data_in(node);
            if data.is_empty() {
                return Lattice::Undef;
            }
            let v = lattice.get(&data[0]).cloned().unwrap_or(Lattice::Undef);
            eval_unary(*op, &v)
        }

        // Conditional: 如果 cond 是常量，取对应分支的值
        IRKind::Conditional { .. } => {
            let data = pool.data_in(node);
            if data.len() < 3 {
                return Lattice::Undef;
            }
            let cond = lattice.get(&data[0]).cloned().unwrap_or(Lattice::Undef);
            let tv = lattice.get(&data[1]).cloned().unwrap_or(Lattice::Undef);
            let fv = lattice.get(&data[2]).cloned().unwrap_or(Lattice::Undef);
            match cond {
                Lattice::Constant(ConstValue::Int(0)) => fv,
                Lattice::Constant(_) => tv,
                _ => tv.meet(&fv),
            }
        }

        // Ref: 通过 SSA 信息和 Assign 节点获取值
        IRKind::Ref { symbol, .. } => {
            resolve_ref_value(node, symbol.0, pool, lattice, ctx, ssa)
        }

        // If: 评估条件，用于分支分析
        IRKind::If => {
            let data = pool.data_in(node);
            if data.is_empty() {
                return Lattice::Overdefined;
            }
            lattice.get(&data[0]).cloned().unwrap_or(Lattice::Overdefined)
        }

        // Assign: 传播 rhs 到 lhs
        IRKind::Assign { .. } => {
            let data = pool.data_in(node);
            if data.len() < 2 {
                return Lattice::Undef;
            }
            lattice.get(&data[1]).cloned().unwrap_or(Lattice::Undef)
        }

        // 其他节点不产生值
        _ => Lattice::Overdefined,
    }
}

/// 通过 SSA + Assign 递归解析 Ref 的值。
/// 例如 b=a; a=1 → Ref(b) 最终解析为 Constant(1)。
fn resolve_ref_value(
    _ref_node: NodeId,
    mut sym: u32,
    pool: &OptPool,
    lattice: &FxHashMap<NodeId, Lattice>,
    _ctx: &PassContext,
    ssa: &SSAInfo,
) -> Lattice {
    let mut seen = FxHashSet::default();
    loop {
        if !seen.insert(sym) {
            return Lattice::Overdefined; // 循环引用
        }

        // 在 SSA 值中查找符号
        let def_node = ssa
            .values
            .iter()
            .find(|v| v.name.0 == sym)
            .and_then(|v| v.def_node)
            .filter(|&n| !pool.is_dead(n));

        let value_node = match def_node {
            Some(n) => n,
            None => return Lattice::Overdefined,
        };

        // 如果是 Assign，看 RHS
        if matches!(pool.kind(value_node), IRKind::Assign { .. }) {
            let data = pool.data_in(value_node);
            if data.len() > 1 {
                let rhs = data[1];
                // 如果 RHS 也是 Ref，继续递归
                if let IRKind::Ref { symbol: rhs_sym, .. } = pool.kind(rhs) {
                    sym = rhs_sym.0;
                    continue;
                }
                // 否则直接返回 RHS 的格值
                return lattice.get(&rhs).cloned().unwrap_or(Lattice::Undef);
            }
            return Lattice::Overdefined;
        }

        // 非 Assign 的 def_node（如 HIRPhi）：直接返回其格值
        return lattice
            .get(&value_node)
            .cloned()
            .unwrap_or(Lattice::Overdefined);
    }
}

fn eval_binary(op: BinaryOpKind, l: &Lattice, r: &Lattice) -> Lattice {
    use BinaryOpKind::*;
    use Lattice::*;

    match (l, r) {
        (Constant(ConstValue::Int(lv)), Constant(ConstValue::Int(rv))) => {
            let result = match op {
                Add => lv.wrapping_add(*rv),
                Sub => lv.wrapping_sub(*rv),
                Mul => lv.wrapping_mul(*rv),
                Div if *rv == 0 => *lv,
                Div => lv / rv,
                Mod if *rv == 0 => *lv,
                Mod => lv % rv,
                BitAnd => lv & rv,
                BitOr => lv | rv,
                BitXor => lv ^ rv,
                LShift => lv.wrapping_shl(*rv as u32),
                RShift => lv.wrapping_shr(*rv as u32),
                ArithLShift => lv.wrapping_shl(*rv as u32),
                ArithRShift => ((*lv as i64) >> (*rv as u32)) as u64,
                Eq => u64::from(*lv == *rv),
                Neq => u64::from(*lv != *rv),
                Lt => u64::from(*lv < *rv),
                Gt => u64::from(*lv > *rv),
                Le => u64::from(*lv <= *rv),
                Ge => u64::from(*lv >= *rv),
                LogicalAnd => u64::from(*lv != 0 && *rv != 0),
                LogicalOr => u64::from(*lv != 0 || *rv != 0),
                _ => return Overdefined,
            };
            Constant(ConstValue::Int(result))
        }
        // 任一 Undef → 保持 Undef（等待操作数成为已知值）
        (Undef, _) | (_, Undef) => Undef,
        // x & 0 → 0（知道一方为 0 即可）
        (Overdefined, Constant(ConstValue::Int(0))) if matches!(op, BitAnd) => {
            Constant(ConstValue::Int(0))
        }
        (Constant(ConstValue::Int(0)), Overdefined) if matches!(op, BitAnd) => {
            Constant(ConstValue::Int(0))
        }
        // x * 0 → 0
        (Overdefined, Constant(ConstValue::Int(0))) if matches!(op, Mul) => {
            Constant(ConstValue::Int(0))
        }
        (Constant(ConstValue::Int(0)), Overdefined) if matches!(op, Mul) => {
            Constant(ConstValue::Int(0))
        }
        _ => Overdefined,
    }
}

fn eval_unary(op: UnaryOpKind, v: &Lattice) -> Lattice {
    use UnaryOpKind::*;

    if let Lattice::Constant(ConstValue::Int(iv)) = v {
        return match op {
            LogicalNot => {
                Lattice::Constant(ConstValue::Int(u64::from(*iv == 0)))
            }
            BitNot => Lattice::Constant(ConstValue::Int(!*iv)),
            Plus => v.clone(),
            Minus => Lattice::Constant(ConstValue::Int(
                (-((*iv as i64) as i128)) as u64,
            )),
            _ => Lattice::Overdefined,
        };
    }
    Lattice::Overdefined
}

fn collect_reachable(
    pool: &OptPool,
    node: NodeId,
    result: &mut Vec<NodeId>,
    seen: &mut FxHashSet<NodeId>,
) {
    if !seen.insert(node) || pool.is_dead(node) {
        return;
    }
    result.push(node);
    for &child in pool.data_in(node) {
        collect_reachable(pool, child, result, seen);
    }
}

fn replace_all_refs(pool: &mut OptPool, old: NodeId, replacement: NodeId) {
    let mut to_replace = Vec::new();
    for (node_id, _) in pool.iter() {
        if pool.is_dead(node_id) {
            continue;
        }
        for (i, &child) in pool.data_in(node_id).iter().enumerate() {
            if child == old {
                to_replace.push((node_id, i, false));
            }
        }
        for (i, &child) in pool.control_in(node_id).iter().enumerate() {
            if child == old {
                to_replace.push((node_id, i, true));
            }
        }
    }
    for (node_id, idx, is_ctrl) in to_replace {
        if is_ctrl {
            pool.set_control_in_at(node_id, idx, replacement);
        } else {
            pool.set_data_in_at(node_id, idx, replacement);
        }
    }
}
