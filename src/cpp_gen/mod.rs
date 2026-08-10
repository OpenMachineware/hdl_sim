//! C++ 代码生成与编译
//!
//! 将 MIR 模块转换为可编译运行的 C++ 代码，具备：
//! - SoA 信号存储 + SIMD 批量四态运算（NEON/AVX2 自动检测）
//! - OpenMP 多线程仿真
//! - 多文件并行生成（每个 MIRFunction → 一个 .cpp）
//! - 通过 ninja + clang/gcc 增量编译与运行

pub mod build;
pub mod generator;

use crate::mir::inst::MIRModule;
use crate::mir::unssa;
use std::path::Path;

/// 生成与编译配置
#[derive(Debug, Clone)]
pub struct CppGenConfig {
    /// SIMD 后端（auto 则由 C++ 预处理器在编译时检测）
    pub simd_backend: crate::jit::SimdBackend,
    /// 输出目录
    pub out_dir: String,
    /// C++ 编译器路径
    pub compiler: String,
    /// 构建工具路径（ninja 或 samurai）
    pub build_tool: String,
    /// 额外编译参数
    pub cxx_flags: Vec<String>,
    /// 链接参数
    pub ld_flags: Vec<String>,
}

impl Default for CppGenConfig {
    fn default() -> Self {
        CppGenConfig {
            simd_backend: crate::jit::SimdBackend::Auto,
            out_dir: "build_cpp".to_string(),
            compiler: "clang++".to_string(),
            build_tool: "ninja".to_string(),
            cxx_flags: vec![
                "-std=c++17".to_string(),
                "-O3".to_string(),
                "-march=native".to_string(),
            ],
            ld_flags: vec![],
        }
    }
}

/// 完整流程：UnSSA → 生成 C++ → 编译 → 运行
///
/// 返回运行状态码。
pub fn generate_and_build(
    module: &mut MIRModule,
    config: &CppGenConfig,
) -> Result<i32, String> {
    use crate::base::timer;

    // ================================================================
    // Step 1: SSA 销毁 + 生成 C++ 源文件
    // ================================================================
    let _gen_span = timer::span("cppgen");
    for func in &mut module.functions {
        unssa::destroy_ssa(func);
    }

    let out_dir = Path::new(&config.out_dir);
    std::fs::create_dir_all(out_dir)
        .map_err(|e| format!("cannot create output dir: {}", e))?;

    generator::generate_all(module, config, out_dir)?;
    drop(_gen_span);

    // ================================================================
    // Step 2: 编译 C++
    // ================================================================
    let _build_span = timer::span("cppbuild");
    build::write_ninja_file(module, config, out_dir)?;
    build::run_build(config, out_dir)?;
    drop(_build_span);

    // ================================================================
    // Step 3: 运行编译产物
    // ================================================================
    let _exec_span = timer::span("cppexec");
    build::run_executable(out_dir)
}
