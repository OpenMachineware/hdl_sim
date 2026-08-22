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

//! Shared helpers for Icarus Verilog compatibility tests.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use hdlsim::base::global::GlobalContext;
use hdlsim::driver::pipeline::compile_to_mir;
use hdlsim::driver::{CompileConfig, CompileCtx};
use hdlsim::jit::Interpreter;

pub const CASES_DIR: &str = "tests/icarus_compat/cases";

/// Compile a SystemVerilog source string to MIR.
/// Uses a unique temp file per call to avoid races when tests
/// run in parallel.
pub fn compile_sv(
    src: &str,
    tag: &str,
) -> (hdlsim::mir::MIRModule, Arc<GlobalContext>) {
    let tmp = std::env::temp_dir().join(format!("hdlsim_icarus_{tag}.sv"));
    std::fs::write(&tmp, src).expect("write temp sv");
    let ctx = CompileCtx::with_config(CompileConfig {
        input_path: tmp,
        opt_level: hdlsim::driver::OptLevel::None,
        simd_backend: hdlsim::jit::SimdBackend::Auto,
        parallel_threads: None,
        synthesis_mode: false,
    });
    let pool =
        compile_to_mir(ctx).unwrap_or_else(|e| panic!("compile failed: {e}"));
    let ctx = pool.ctx.clone();
    (pool.module, ctx)
}

/// Run the interpreter over a module, returning system task output.
pub fn run_sim(
    module: &hdlsim::mir::MIRModule,
    ctx: Arc<GlobalContext>,
) -> String {
    let mut interp = Interpreter::new(module);
    interp.set_context(ctx);
    let _stats = interp.simulate(4096);
    interp.syscall_output().concat()
}

pub fn run_case(name: &str) -> String {
    let sv = std::fs::read_to_string(format!("{CASES_DIR}/{name}.sv"))
        .unwrap_or_else(|e| panic!("read {name}.sv: {e}"));
    let (module, ctx) = compile_sv(&sv, name);
    if module.functions.is_empty() {
        panic!("case {name}: no processes compiled");
    }
    run_sim(&module, ctx)
}

pub fn expected_out(name: &str) -> String {
    std::fs::read_to_string(format!("{CASES_DIR}/{name}.out"))
        .unwrap_or_else(|e| panic!("read {name}.out: {e}"))
        .replace("\r\n", "\n")
}

/// Generic case runner: asserts HDLSim output == expected .out.
pub fn check_case(name: &str) {
    let got = run_case(name);
    let expected = expected_out(name);
    assert_eq!(
        got, expected,
        "case {name}: HDLSim output does not match expected output"
    );
}

// ================================================================
// Cross-checking against Icarus Verilog (if installed)
// ================================================================

#[allow(dead_code)]
pub fn iverilog_available() -> bool {
    Command::new("iverilog")
        .arg("-V")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Compile + run a .sv with Icarus Verilog, returning stdout.
#[allow(dead_code)]
pub fn iverilog_stdout(sv_path: &Path) -> Option<String> {
    if !iverilog_available() {
        return None;
    }
    let dir =
        std::env::temp_dir().join(format!("hdlsim_ivl_{}", std::process::id()));
    std::fs::create_dir_all(&dir).ok()?;
    let out = dir.join("a.out");
    let status = Command::new("iverilog")
        .arg("-g2012")
        .arg("-o")
        .arg(&out)
        .arg(sv_path)
        .output()
        .ok()?;
    if !status.status.success() {
        return None;
    }
    let run = Command::new("vvp").arg(&out).output().ok()?;
    Some(String::from_utf8_lossy(&run.stdout).into_owned())
}

/// Cross-check a case against iverilog output (informational).
#[allow(dead_code)]
pub fn check_case_with_iverilog(name: &str) {
    check_case(name);
    let sv_path = PathBuf::from(format!("{CASES_DIR}/{name}.sv"));
    let got = run_case(name);
    if let Some(icarus) = iverilog_stdout(&sv_path) {
        let icarus_normalized: String = icarus
            .lines()
            .filter(|l| !l.contains("$finish called at"))
            .map(|l| {
                if let Some(pos) = l.find(": $finish") {
                    l[pos..].to_string()
                } else if let Some(pos) = l.find(".sv:") {
                    let after = &l[pos + 4..];
                    if let Some(colon) = after.find(": ") {
                        after[colon + 2..].to_string()
                    } else {
                        l.to_string()
                    }
                } else {
                    l.to_string()
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        let hdlsim_normalized: String = got
            .lines()
            .filter(|l| !l.contains("$finish called at"))
            .map(|l| l.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        if hdlsim_normalized.trim() != icarus_normalized.trim() {
            eprintln!(
                "note: case {name}: HDLSim and iverilog differ \
                 (expected for convergent model)"
            );
        }
    }
}
