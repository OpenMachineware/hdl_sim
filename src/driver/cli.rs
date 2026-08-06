//! CLI entry - 命令行入口
//!
//! `main.rs` 的唯一调用目标：`hdlsim::driver::hdlsim_main()`。
//! 所有副作用（参数解析、打印、进程退出码）集中于此，main.rs 保持单行。
//!
//! v1 最小实现：单文件输入，第一个命令行参数为入口，缺省 `test.sv`。
//! 可演进项：多文件、include 搜索路径、优化等级透传、输出格式选项。

use std::path::Path;
use std::process;

use crate::driver::OptLevel;
use crate::driver::context::{CompileConfig, CompileCtx};
use crate::driver::pipeline::run;

/// 编译器命令行入口。
///
/// 解析参数 → 构造 `CompileCtx` → 运行 pipeline → 按结果退出进程。
/// 该函数发散（`-> !`），内部调用 `process::exit`，故 `main.rs` 只需：
///
/// ```ignore
/// fn main() {
///     hdlsim::driver::hdlsim_main();
/// }
/// ```
pub fn hdlsim_main() -> ! {
    // v1 硬编码入口：优先命令行第一个参数，否则默认 test.sv
    let input =
        std::env::args().nth(1).unwrap_or_else(|| "test.sv".to_string());
    let path = Path::new(&input);
    if !path.exists() {
        eprintln!("error: input file not found: {}", input);
        process::exit(2);
    }

    let config = CompileConfig {
        input_path: path.to_path_buf(),
        opt_level: OptLevel::None,
    };
    let ctx = CompileCtx::with_config(config);

    match run(ctx) {
        Ok(result) => {
            println!(
                "OK: {} modules, {} vhir nodes",
                result.module_ids.len(),
                result.vhir_pool.num_nodes()
            );
            process::exit(0);
        }
        Err(msg) => {
            eprintln!("{}", msg);
            process::exit(1);
        }
    }
}
