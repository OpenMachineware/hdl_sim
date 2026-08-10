use crate::cpp_gen::CppGenConfig;
use crate::driver::{self, CompileConfig, CompileCtx};
use crate::jit::SimdBackend;
use std::path::{Path, PathBuf};
use std::process;

// ================================================================
// 配置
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunMode {
    Compile,
    Simulate,
    Cpp,
}

// ================================================================
// 入口（main.rs 调用）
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
    }
}

// ================================================================
// 模式实现
// ================================================================

fn run_compile(app: &AppConfig) -> i32 {
    for file in &app.files {
        let ctx = CompileCtx::with_config(CompileConfig {
            input_path: PathBuf::from(file),
            opt_level: app.opt_level,
            simd_backend: app.simd_backend,
            parallel_threads: None,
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

    // 并行编译所有文件
    let _compile_span = timer::span("compile");
    let modules: Vec<(&str, mir::MIRModule)> = app
        .files
        .par_iter()
        .filter_map(|file| {
            let ctx = CompileCtx::with_config(CompileConfig {
                input_path: PathBuf::from(file),
                opt_level: app.opt_level,
                simd_backend: app.simd_backend,
                parallel_threads: None,
            });
            match driver::run(ctx) {
                Ok(result) => {
                    // 走完整 MIR 流水线
                    let reader = result.hir_pool.view();
                    let mut scanner = mir::scanner::MIRScanner::new(&reader);
                    let (_hierarchy, cfg_infos) = scanner.scan();

                    if cfg_infos.is_empty() {
                        return None;
                    }

                    let (reader, mut processes) = result.hir_pool.split();
                    let mut module = mir::MIRModule::new();

                    for proc in processes.iter_mut() {
                        let ci = cfg_infos.iter().position(|c| {
                            c.process_node == proc.process_node_id
                        });
                        if let Some(idx) = ci {
                            let cfg = &cfg_infos[idx];
                            let mut opt_pool =
                                crate::hir::OptPool::new(&reader, proc);
                            let get_nodes = |bid: mir::BlockId| {
                                cfg.get_block(bid).map(|b| b.all_node_ids())
                            };
                            let preds_map = cfg.preds_map();
                            let mut ssa_builder = mir::ssa::SSABuilder::new(
                                &mut opt_pool,
                                get_nodes,
                                cfg.block_count(),
                                preds_map,
                            );
                            let ssa_info = ssa_builder.build_ssa();
                            let mut builder = mir::MIRBuilder::new();
                            let proc_name = crate::base::SymbolId(
                                cfg.process_node.0 as u32,
                            );
                            let func = builder.build_from_cfg(
                                &opt_pool,
                                cfg,
                                Some(&ssa_info),
                                proc_name,
                            );
                            module.add_function(func);
                        }
                    }
                    Some((file.as_str(), module))
                }
                Err(e) => {
                    eprintln!("hdlsim: error compiling {}: {}", file, e);
                    None
                }
            }
        })
        .collect();
    drop(_compile_span);

    // 并行解释执行
    let _sim_span = timer::span("simulation");
    modules.par_iter().for_each(|(file, module)| {
        let mut interp = crate::jit::Interpreter::new(module);
        if let Some(max_time) = app.max_time {
            interp.set_max_time(max_time);
        }
        for func in &module.functions.clone() {
            interp.execute(func);
        }
        let _ = file;
    });
    drop(_sim_span);

    timer::report();
    0
}

fn run_cpp(app: &AppConfig) -> i32 {
    use crate::base::timer;
    use crate::mir;
    use rayon::prelude::*;

    // 并行编译 → MIR 模块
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

                    for proc in processes.iter_mut() {
                        let ci = cfg_infos.iter().position(|c| {
                            c.process_node == proc.process_node_id
                        });
                        if let Some(idx) = ci {
                            let cfg = &cfg_infos[idx];
                            let mut opt_pool =
                                crate::hir::OptPool::new(&reader, proc);
                            let get_nodes = |bid: mir::BlockId| {
                                cfg.get_block(bid).map(|b| b.all_node_ids())
                            };
                            let preds_map = cfg.preds_map();
                            let mut ssa_builder = mir::ssa::SSABuilder::new(
                                &mut opt_pool,
                                get_nodes,
                                cfg.block_count(),
                                preds_map,
                            );
                            let ssa_info = ssa_builder.build_ssa();
                            let mut builder = mir::MIRBuilder::new();
                            let proc_name = crate::base::SymbolId(
                                cfg.process_node.0 as u32,
                            );
                            let func = builder.build_from_cfg(
                                &opt_pool,
                                cfg,
                                Some(&ssa_info),
                                proc_name,
                            );
                            module.add_function(func);
                        }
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

    // 生成 C++ + 编译 + 运行（串行，因为 ninja/build 限单目录）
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

// ================================================================
// 参数解析
// ================================================================

fn parse_args(args: &[String]) -> Result<AppConfig, String> {
    let mut files = Vec::new();
    let mut mode = RunMode::Compile;
    let mut simd_backend = SimdBackend::Auto;
    let mut opt_level = driver::OptLevel::None;
    let mut timing = false;
    let mut max_time = None;
    let mut cpp_config = CppGenConfig::default();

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
    })
}

fn print_help() {
    eprintln!("Usage: hdlsim [options] <files...>");
    eprintln!();
    eprintln!("Options:");
    eprintln!("  --simulate, --sim    解释执行（JIT 解释器）");
    eprintln!("  --cpp                C++ 代码生成 + 编译 + 运行");
    eprintln!("  --simd <backend>     SIMD: auto|neon|avx2|soft");
    eprintln!("  -O0,-O1,-O2,-O3     优化级别");
    eprintln!("  --max-time <n>       最大时间步");
    eprintln!();
    eprintln!("C++ 模式:");
    eprintln!("  --cpp-compiler <exe>  编译器（默认: clang++）");
    eprintln!("  --cpp-build-tool <exe> 构建工具（默认: ninja）");
    eprintln!("  --cpp-out-dir <dir>   输出目录（默认: build_cpp）");
    eprintln!("  --cpp-flags <...>     额外编译 flags");
    eprintln!();
    eprintln!("  --timing,-t          打印计时");
    eprintln!("  --help,-h            帮助");
}
