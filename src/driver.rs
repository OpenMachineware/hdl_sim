//! Driver - 编译流水线入口
//!
//! 串起 parse → sema → hir → drop(AST)，输出 owned 的 IR 内存池。
//!
//! v1 最小实现：
//! - 单文件输入
//! - 错误：parser/sema 任一有错即中止并经 DiagnosticEmitter 输出
//! - 成功：返回 PipelineResult（HIRPool + GlobalContext + module_ids）
//! - AST arena 在 pipeline 结束时整体释放，HIR 及后续 IR 常驻独立内存池
//!
//! 可演进项（TODO）：
//! - 多文件 / include 依赖
//! - 拆双 arena（lexer/parser 改造后可早释放 AST）
//! - 增量编译、缓存
//! - OptLevel 实际生效（v1 仅占位）

pub mod cli;
pub mod context;
pub mod hir_check;
pub mod mir_check;
pub mod pipeline;
pub mod sema_check;

pub use cli::hdlsim_main;
pub use context::{CompileConfig, CompileCtx, OptLevel};
pub use hir_check::{HirTestOutput, hir_check};
pub use mir_check::{MirTestOutput, mir_check, mir_check_opt};
pub use pipeline::{PipelineResult, run};
pub use sema_check::{SemaTestOutput, sema_check, sema_check_synth};
