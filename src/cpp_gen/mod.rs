// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! C++ code generation and compilation
//!
//! Converts an MIR module into compilable and runnable C++ code with:
//! - SoA signal storage + SIMD batched four-state operations (NEON/AVX2
//!   auto-detection)
//! - OpenMP multithreaded simulation
//! - Parallel multi-file generation (each MIRFunction -> one .cpp)
//! - Incremental compilation and execution via ninja + clang/gcc

pub mod build;
pub mod generator;

use crate::mir::inst::MIRModule;
use crate::mir::unssa;
use std::path::Path;

/// Generation and compilation configuration
#[derive(Debug, Clone)]
pub struct CppGenConfig {
    /// SIMD backend (auto is detected at compile time by the C++
    /// preprocessor)
    pub simd_backend: crate::jit::SimdBackend,
    /// Output directory
    pub out_dir: String,
    /// C++ compiler path
    pub compiler: String,
    /// Build tool path (ninja or samurai)
    pub build_tool: String,
    /// Extra compile flags
    pub cxx_flags: Vec<String>,
    /// Link flags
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

/// Full flow: UnSSA -> generate C++ -> compile -> run
///
/// Returns the process exit status code.
pub fn generate_and_build(
    module: &mut MIRModule,
    config: &CppGenConfig,
) -> Result<i32, String> {
    use crate::base::timer;

    // ================================================================
    // Step 1: destroy SSA + generate C++ source files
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
    // Step 2: compile C++
    // ================================================================
    let _build_span = timer::span("cppbuild");
    build::write_ninja_file(module, config, out_dir)?;
    build::run_build(config, out_dir)?;
    drop(_build_span);

    // ================================================================
    // Step 3: run the compiled binary
    // ================================================================
    let _exec_span = timer::span("cppexec");
    build::run_executable(out_dir)
}
