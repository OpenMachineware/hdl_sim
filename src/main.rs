// src/main.rs
use hdlsim::driver::{CompileConfig, run};
use std::process;

fn main() {
    let config = CompileConfig::default(); // 先硬编码，后面加 cli 解析
    let input_path = std::path::Path::new("test.sv"); // 先硬编码
    match run(crate::driver::context::CompileCtx::new(input_path).unwrap()) {
        Ok((vhir_pool, module_ids)) => {
            println!("Success! Modules: {:?}", module_ids);
            process::exit(0);
        }
        Err(_) => process::exit(1),
    }
}
