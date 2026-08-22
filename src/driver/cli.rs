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

use crate::base::global::GlobalContext;
use crate::cpp_gen::CppGenConfig;
use crate::driver::{self, CompileConfig, CompileCtx};
use crate::jit::SimdBackend;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::Arc;

// ================================================================
// Configuration
// ================================================================

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub files: Vec<String>,
    pub mode: RunMode,
    pub simd_backend: SimdBackend,
    pub opt_level: driver::OptLevel,
    pub timing: bool,
    pub max_time: Option<usize>,
    pub cpp_config: CppGenConfig,
    pub netlist_out: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunMode {
    /// Compile only, no simulation and no netlist output
    Compile,
    /// JIT interpreted execution
    Simulate,
    /// C++ code generation + compile + run
    Cpp,
    /// Output RTLIL netlist
    Rtlil,
    /// Output FIRRTL netlist
    Firrtl,
}

// ================================================================
// Entry point (called from main.rs)
// ================================================================

pub fn hdlsim_main() -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let config = match parse_args(&args) {
        Ok(c) => c,
        Err(msg) => {
            eprintln!("hdlsim: {}", msg);
            return 2;
        }
    };

    if config.timing {
        crate::base::timer::init();
    }

    match config.mode {
        RunMode::Compile => run_compile(&config),
        RunMode::Simulate => run_simulate(&config),
        RunMode::Cpp => run_cpp(&config),
        RunMode::Rtlil => {
            run_netlist(&config, crate::lir::NetlistFormat::Rtlil)
        }
        RunMode::Firrtl => {
            run_netlist(&config, crate::lir::NetlistFormat::Firrtl)
        }
    }
}

// ================================================================
// Mode implementations
// ================================================================

fn run_compile(app: &AppConfig) -> i32 {
    for file in &app.files {
        let ctx = CompileCtx::with_config(CompileConfig {
            input_path: PathBuf::from(file),
            opt_level: app.opt_level,
            simd_backend: app.simd_backend,
            parallel_threads: None,
            synthesis_mode: false,
        });
        match driver::run(ctx) {
            Ok(_) => {
                if app.timing {
                    eprintln!("  ok: {}", file);
                }
            }
            Err(e) => {
                eprintln!("hdlsim: error compiling {}: {}", file, e);
                return 1;
            }
        }
    }
    0
}

fn run_simulate(app: &AppConfig) -> i32 {
    use crate::base::timer;
    use crate::mir;
    use rayon::prelude::*;

    // Compile all files in parallel
    let _compile_span = timer::span("compile");
    let modules: Vec<(&str, mir::MIRModule, Arc<GlobalContext>)> = app
        .files
        .par_iter()
        .filter_map(|file| {
            let ctx = CompileCtx::with_config(CompileConfig {
                input_path: PathBuf::from(file),
                opt_level: app.opt_level,
                simd_backend: app.simd_backend,
                parallel_threads: None,
                synthesis_mode: false,
            });
            match driver::run(ctx) {
                Ok(result) => {
                    // Run through the full MIR pipeline
                    let reader = result.hir_pool.view();
                    let mut scanner = mir::scanner::MIRScanner::new(&reader);
                    let (_hierarchy, cfg_infos) = scanner.scan();

                    if cfg_infos.is_empty() {
                        return None;
                    }

                    let (reader, mut processes) = result.hir_pool.split();
                    let mut module = mir::MIRModule::new();
                    for func in crate::driver::pipeline::build_mir_functions(
                        &reader,
                        &mut processes,
                        &cfg_infos,
                        result.ctx.clone(),
                    ) {
                        module.add_function(func);
                    }
                    Some((file.as_str(), module, result.ctx))
                }
                Err(e) => {
                    eprintln!("hdlsim: error compiling {}: {}", file, e);
                    None
                }
            }
        })
        .collect();
    drop(_compile_span);

    // Interpret and execute in parallel (convergent simulation)
    let _sim_span = timer::span("simulation");
    let outputs: Vec<(&str, Vec<String>, Option<(String, String)>)> = modules
        .par_iter()
        .map(|(file, module, ctx)| {
            let mut interp = crate::jit::Interpreter::new(module);
            interp.set_context(ctx.clone());
            interp.simd_backend = app.simd_backend;
            if let Some(max_time) = app.max_time {
                interp.set_max_time(max_time);
            }
            let _stats = interp.simulate(app.max_time.unwrap_or(1024));
            let out = interp.take_syscall_output();
            let vcd = interp.vcd_dump_path().map(|path| {
                (path.to_string(), interp.vcd_content().unwrap_or_default())
            });
            (*file, out, vcd)
        })
        .collect();
    drop(_sim_span);

    // Print system task output in file order, then write VCD dumps.
    for (file, out, vcd) in outputs {
        for line in out {
            print!("{line}");
        }
        if let Some((path, content)) = vcd {
            if !content.is_empty() {
                if let Err(e) = std::fs::write(&path, content) {
                    eprintln!("hdlsim: error writing VCD {}: {}", path, e);
                    return 1;
                }
            }
        }
        let _ = file;
    }

    timer::report();
    0
}

fn run_cpp(app: &AppConfig) -> i32 {
    use crate::base::timer;
    use crate::mir;
    use rayon::prelude::*;

    // Compile in parallel -> MIR module
    let _compile_span = timer::span("compile");
    let results: Vec<(&str, Result<mir::MIRModule, String>)> = app
        .files
        .par_iter()
        .filter_map(|file| {
            let ctx = CompileCtx::with_config(CompileConfig {
                input_path: PathBuf::from(file),
                opt_level: app.opt_level,
                simd_backend: app.simd_backend,
                parallel_threads: None,
                synthesis_mode: false,
            });
            match driver::run(ctx) {
                Ok(result) => {
                    let reader = result.hir_pool.view();
                    let mut scanner = mir::scanner::MIRScanner::new(&reader);
                    let (_hierarchy, cfg_infos) = scanner.scan();

                    if cfg_infos.is_empty() {
                        return Some((
                            file.as_str(),
                            Ok(mir::MIRModule::new()),
                        ));
                    }

                    let (reader, mut processes) = result.hir_pool.split();
                    let mut module = mir::MIRModule::new();
                    for func in crate::driver::pipeline::build_mir_functions(
                        &reader,
                        &mut processes,
                        &cfg_infos,
                        result.ctx.clone(),
                    ) {
                        module.add_function(func);
                    }
                    Some((file.as_str(), Ok(module)))
                }
                Err(e) => Some((file.as_str(), Err(e))),
            }
        })
        .collect();
    drop(_compile_span);

    for (_file, result) in &results {
        match result {
            Err(e) => {
                eprintln!("hdlsim-cpp: error: {}", e);
                return 1;
            }
            Ok(module) if module.functions.is_empty() => {
                eprintln!("hdlsim-cpp: warning: no functions, skipping");
            }
            Ok(_) => {}
        }
    }

    // Generate C++ + compile + run (serial, because
    // ninja/build is limited to a single directory)
    for (file, result) in &results {
        if let Ok(module) = result {
            if module.functions.is_empty() {
                continue;
            }
            let mut module = module.clone();

            let stem = Path::new(file)
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy();
            let mut cfg = app.cpp_config.clone();
            cfg.out_dir = format!("{}/{}", cfg.out_dir, stem);

            match crate::cpp_gen::generate_and_build(&mut module, &cfg) {
                Ok(code) => {
                    if code != 0 {
                        eprintln!("hdlsim-cpp: exited with code {}", code);
                    }
                }
                Err(e) => {
                    eprintln!("hdlsim-cpp: error: {}", e);
                    return 1;
                }
            }
        }
    }

    timer::report();
    0
}

fn run_netlist(app: &AppConfig, format: crate::lir::NetlistFormat) -> i32 {
    use crate::base::timer;
    use crate::mir;
    use rayon::prelude::*;
    use std::fs;

    let _compile_span = timer::span("compile");
    let results: Vec<(&str, Result<mir::MIRModule, String>)> = app
        .files
        .par_iter()
        .filter_map(|file| {
            let ctx = CompileCtx::with_config(CompileConfig {
                input_path: PathBuf::from(file),
                opt_level: app.opt_level,
                simd_backend: app.simd_backend,
                parallel_threads: None,
                synthesis_mode: true,
            });
            match driver::run(ctx) {
                Ok(result) => {
                    let reader = result.hir_pool.view();
                    let mut scanner = mir::scanner::MIRScanner::new(&reader);
                    let (_hierarchy, cfg_infos) = scanner.scan();

                    if cfg_infos.is_empty() {
                        return Some((
                            file.as_str(),
                            Ok(mir::MIRModule::new()),
                        ));
                    }

                    let (reader, mut processes) = result.hir_pool.split();
                    let mut module = mir::MIRModule::new();
                    for func in crate::driver::pipeline::build_mir_functions(
                        &reader,
                        &mut processes,
                        &cfg_infos,
                        result.ctx.clone(),
                    ) {
                        module.add_function(func);
                    }
                    Some((file.as_str(), Ok(module)))
                }
                Err(e) => Some((file.as_str(), Err(e))),
            }
        })
        .collect();
    drop(_compile_span);

    for (_file, result) in &results {
        if let Err(e) = result {
            eprintln!("hdlsim-netlist: error: {}", e);
            return 1;
        }
    }

    // Write netlist
    for (file, result) in &results {
        if let Ok(module) = result {
            let out_path = match &app.netlist_out {
                Some(p) => p.clone(),
                None => {
                    let stem = Path::new(file)
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy();
                    let ext = format.extension();
                    PathBuf::from(format!("{}.{}", stem, ext))
                }
            };

            let content = match crate::lir::emit_netlist(&module, format) {
                Some(s) => s,
                None => {
                    eprintln!(
                        "hdlsim-netlist: MIR→LIR lowering not yet implemented"
                    );
                    return 1;
                }
            };

            match fs::write(&out_path, &content) {
                Ok(_) => {
                    if app.timing {
                        eprintln!(
                            "  wrote {} ({})",
                            out_path.display(),
                            format.name()
                        );
                    }
                }
                Err(e) => {
                    eprintln!(
                        "hdlsim-netlist: error writing {}: {}",
                        out_path.display(),
                        e
                    );
                    return 1;
                }
            }
        }
    }

    timer::report();
    0
}

// ================================================================
// Argument parsing
// ================================================================

fn parse_args(args: &[String]) -> Result<AppConfig, String> {
    let mut files = Vec::new();
    let mut mode = RunMode::Compile;
    let mut simd_backend = SimdBackend::Auto;
    let mut opt_level = driver::OptLevel::None;
    let mut timing = false;
    let mut max_time = None;
    let mut cpp_config = CppGenConfig::default();
    let mut netlist_out = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-O0" => opt_level = driver::OptLevel::None,
            "-O1" => opt_level = driver::OptLevel::O1,
            "-O2" => opt_level = driver::OptLevel::O2,
            "-O3" => opt_level = driver::OptLevel::O3,
            "--simd" => {
                i += 1;
                if i < args.len() {
                    simd_backend = SimdBackend::from(args[i].as_str());
                } else {
                    return Err("--simd requires an argument".to_string());
                }
            }
            "--simulate" | "--sim" => mode = RunMode::Simulate,
            "--cpp" => mode = RunMode::Cpp,
            "--netlist" => {
                i += 1;
                if i < args.len() {
                    match args[i].as_str() {
                        "rtlil" => mode = RunMode::Rtlil,
                        "firrtl" => mode = RunMode::Firrtl,
                        other => {
                            return Err(format!(
                                "unknown netlist format: {} (expected rtlil or firrtl)",
                                other
                            ));
                        }
                    }
                } else {
                    return Err(
                        "--netlist requires rtlil or firrtl".to_string()
                    );
                }
            }
            "--netlist-out" => {
                i += 1;
                if i < args.len() {
                    netlist_out = Some(PathBuf::from(&args[i]));
                } else {
                    return Err("--netlist-out requires a path".to_string());
                }
            }
            "--max-time" => {
                i += 1;
                if i < args.len() {
                    max_time = Some(args[i].parse().map_err(|_| {
                        format!("invalid --max-time: {}", args[i])
                    })?);
                } else {
                    return Err("--max-time requires an argument".to_string());
                }
            }
            "--cpp-compiler" => {
                i += 1;
                if i < args.len() {
                    cpp_config.compiler = args[i].clone();
                } else {
                    return Err(
                        "--cpp-compiler requires an argument".to_string()
                    );
                }
            }
            "--cpp-build-tool" => {
                i += 1;
                if i < args.len() {
                    cpp_config.build_tool = args[i].clone();
                } else {
                    return Err(
                        "--cpp-build-tool requires an argument".to_string()
                    );
                }
            }
            "--cpp-out-dir" => {
                i += 1;
                if i < args.len() {
                    cpp_config.out_dir = args[i].clone();
                } else {
                    return Err(
                        "--cpp-out-dir requires an argument".to_string()
                    );
                }
            }
            "--cpp-flags" => {
                i += 1;
                if i < args.len() {
                    cpp_config.cxx_flags.extend(
                        args[i].split_whitespace().map(|s| s.to_string()),
                    );
                } else {
                    return Err("--cpp-flags requires an argument".to_string());
                }
            }
            "--timing" | "-t" => timing = true,
            "--help" | "-h" => {
                print_help();
                process::exit(0);
            }
            s if s.starts_with('-') => {
                return Err(format!("unknown flag: {}", s));
            }
            path => files.push(path.to_string()),
        }
        i += 1;
    }

    if files.is_empty() {
        print_help();
        process::exit(2);
    }

    cpp_config.simd_backend = simd_backend;

    Ok(AppConfig {
        files,
        mode,
        simd_backend,
        opt_level,
        timing,
        max_time,
        cpp_config,
        netlist_out,
    })
}

fn print_help() {
    eprintln!("Usage: hdlsim [options] <files...>");
    eprintln!();
    eprintln!("Run modes (mutually exclusive, default: compile only):");
    eprintln!("  --simulate, --sim    Interpreted execution (JIT interpreter)");
    eprintln!("  --cpp                C++ code generation + compile + run");
    eprintln!("  --netlist <fmt>      Output netlist: rtlil | firrtl");
    eprintln!(
        "  --netlist-out <path> Netlist output path (optional, default <stem>.<ext>)"
    );
    eprintln!();
    eprintln!("General options:");
    eprintln!("  --simd <backend>     SIMD: auto|neon|avx2|soft");
    eprintln!("  -O0,-O1,-O2,-O3     Optimization level");
    eprintln!("  --max-time <n>       Maximum time steps");
    eprintln!();
    eprintln!("C++ mode:");
    eprintln!("  --cpp-compiler <exe>   Compiler (default: clang++)");
    eprintln!("  --cpp-build-tool <exe> Build tool (default: ninja)");
    eprintln!("  --cpp-out-dir <dir>    Output directory (default: build_cpp)");
    eprintln!("  --cpp-flags <...>      Extra compile flags");
    eprintln!();
    eprintln!("  --timing,-t          Print timing");
    eprintln!("  --help,-h            Help");
}
