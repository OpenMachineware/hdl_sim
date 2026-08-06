//! 全局唯一ID类型，所有IR/语义层的ID均基于此定义
//! ID仅在所属Arena的生命周期内有效，Arena释放后ID自动失效，无悬垂风险
use std::fmt;
use std::hash::{Hash, Hasher};
/// 全局唯一节点ID，用于标识AST/VHIR/MIR等IR层的节点
/// - 本质是无符号整数，零运行时开销，等价于C的指针地址
/// - 无生命周期参数，生命周期由所属Arena管控，ID本身不持有任何引用
/// - 各IR层（AST/VHIR/MIR）有独立的ID空间，互不干扰
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Ord, PartialOrd)]
pub struct SyntaxId(pub u32);
impl SyntaxId {
    /// 无效ID常量，用于初始化或占位
    pub const INVALID: SyntaxId = SyntaxId(u32::MAX);
    /// 分配下一个ID，仅由Parser/Arena在创建节点时调用
    #[inline]
    pub fn next(current: &mut u32) -> Self {
        let id = *current;
        *current += 1;
        SyntaxId(id)
    }
}
impl fmt::Display for SyntaxId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}
