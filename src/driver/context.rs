//! Compile context - 编译配置与文件仓库
//!
//! 故意退化为薄壳：仅持有配置 + SourceDb，避免自引用。
//! arena / 各 pool 由 pipeline 局部持有，结束后 move 出 owned 部分。

use crate::base::SourceDb;
use crate::jit::SimdBackend;
use std::path::PathBuf;

/// 优化等级（v1 占位，pipeline 暂不消费）
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OptLevel {
    /// 不优化
    None,
    O1,
    O2,
    O3,
}

impl Default for OptLevel {
    fn default() -> Self {
        OptLevel::None
    }
}

/// 编译配置
#[derive(Debug, Clone)]
pub struct CompileConfig {
    /// 入口文件路径
    pub input_path: PathBuf,
    /// 优化等级
    pub opt_level: OptLevel,
    /// SIMD 后端（auto/neon/avx2/soft）
    pub simd_backend: SimdBackend,
    /// 并行线程数（None = 自动，0 = 禁用）
    pub parallel_threads: Option<usize>,
    /// 综合模式：为 true 时不可综合的语句将报错
    pub synthesis_mode: bool,
}

impl Default for CompileConfig {
    fn default() -> Self {
        CompileConfig {
            input_path: PathBuf::from("test.sv"),
            opt_level: OptLevel::None,
            simd_backend: SimdBackend::default(),
            parallel_threads: None,
            synthesis_mode: false,
        }
    }
}

/// 编译上下文
///
/// 持有配置与文件仓库。pipeline 按值消费它。
pub struct CompileCtx {
    pub config: CompileConfig,
    pub db: SourceDb,
}

impl CompileCtx {
    /// 从入口文件路径构造（兼容 main.rs 的旧调用约定）。
    pub fn new(input_path: impl Into<PathBuf>) -> Self {
        CompileCtx {
            config: CompileConfig {
                input_path: input_path.into(),
                ..CompileConfig::default()
            },
            db: SourceDb::new(),
        }
    }

    /// 从完整配置构造。
    pub fn with_config(config: CompileConfig) -> Self {
        CompileCtx { config, db: SourceDb::new() }
    }
}
