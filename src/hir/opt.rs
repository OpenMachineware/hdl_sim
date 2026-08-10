//! 优化 Pass 组合模块

pub mod cond_const_prop;
pub mod const_prop;
pub mod copy_prop;
pub mod dce;
pub mod dead_assign;
pub mod licm;
pub mod sccp;
pub mod simplify;
pub mod value_numbering;

mod combine;
pub use combine::Combiner;

// 重新导出所有 Pass 类型
pub use cond_const_prop::CondConstProp;
pub use const_prop::ConstProp;
pub use copy_prop::CopyProp;
pub use dce::DCEPass;
pub use dead_assign::DeadAssignElim;
pub use licm::LicsPass;
pub use sccp::SCCPPass;
pub use simplify::SimplifyPass;
pub use value_numbering::GVNPass;

// 公共 Pass 接口
use crate::hir::cfg::BasicBlockId;
use crate::hir::ssa::SSAInfo;
use crate::vhir::{NodeId, OptPool};

/// 优化 Pass 共享的上下文
pub struct PassContext<'a> {
    /// 每个基本块的节点列表（LICM 等 pass 需要修改块内节点）
    pub block_nodes: Vec<(BasicBlockId, Vec<NodeId>)>,
    /// 每个基本块的前驱列表
    pub preds_map: rustc_hash::FxHashMap<BasicBlockId, Vec<BasicBlockId>>,
    /// SSA 信息（某些 pass 不需要）
    pub ssa_info: Option<&'a SSAInfo>,
}

pub trait Pass<'a> {
    fn name(&self) -> &str;
    fn run(
        &mut self,
        pool: &mut OptPool<'a>,
        ctx: &mut PassContext,
    ) -> PassResult;
}

#[derive(Debug, Clone, Default)]
pub struct PassResult {
    pub changed: bool,
    pub dead_nodes: usize,
    pub simplified: usize,
    pub propagated: usize,
    pub moved: usize,
    pub detail: String,
}

impl PassResult {
    pub fn accumulate(&mut self, other: PassResult) {
        self.changed |= other.changed;
        self.dead_nodes += other.dead_nodes;
        self.simplified += other.simplified;
        self.propagated += other.propagated;
        self.moved += other.moved;
        if !other.detail.is_empty() {
            if !self.detail.is_empty() {
                self.detail.push_str("; ");
            }
            self.detail.push_str(&other.detail);
        }
    }
}

impl From<bool> for PassResult {
    fn from(changed: bool) -> Self {
        PassResult { changed, ..Default::default() }
    }
}
