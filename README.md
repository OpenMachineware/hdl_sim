# HDLSim

[![Chinese Docs](https://img.shields.io/badge/Chinese_Docs-Click_here-blue?style=for-the-badge)](./README_zh.md)

[![CLA](https://img.shields.io/badge/CLA-Contributor_License_Agreement-green?style=for-the-badge)](CLA.md)
[![License: AGPL-3.0](https://img.shields.io/badge/License-AGPL--3.0-blue?style=for-the-badge)](LICENSE)
[![Commercial License](https://img.shields.io/badge/License-Commercial-red?style=for-the-badge)](COMMERCIAL-LICENSE.md)

HDLSim — An HDL PreSynth Simulator: Optimized for Behavior, Ready for
Synthesis.

## Overview

HDLSim is a SystemVerilog frontend simulation and synthesis framework
written in Rust. It parses SystemVerilog source files into an AST,
performs semantic analysis and multi-level IR optimisation, and
supports three output paths:

- **JIT interpretation**: in-process simulation for rapid verification
- **C++ codegen**: standalone executables for large-scale regression
- **Netlist output**: RTLIL / FIRRTL for downstream synthesis tools

Each compilation phase uses independent memory pools (arenas). The AST
arena is freed after the pipeline completes, while HIR and subsequent
IRs reside in their own pools — balancing performance and memory
efficiency.

## Features

- Full SystemVerilog lexing and preprocessing (`define`, `ifdef`,
  `include`, macro expansion)
- Parser covering most of the synthesizable subset
- Semantic analysis (type inference, symbol resolution,
  synthesizability checks in synthesis mode)
- Three-level IR: HIR (high-level) → MIR (mid-level, SSA + CFG) →
  LIR (low-level netlist)
- Multi-level optimisation passes: constant propagation, DCE, GVN,
  LICM, CSE, etc.
- JIT interpreter with SIMD acceleration (NEON / AVX2)
- C++ codegen using Ninja build system
- RTLIL / FIRRTL netlist output
- Parallel compilation support (rayon)

## Quick Start

### Installation

Requires Rust 1.85+ (edition 2024).

```sh
git clone https://github.com/xxx/hdlsim.git
cd hdlsim
cargo build --release
```

The binary is `target/release/hdlsim`.

### Basic Usage

```sh
# Check only (compile, no sim, no netlist)
hdlsim input.sv

# JIT simulation
hdlsim --simulate input.sv

# C++ codegen and run
hdlsim --cpp input.sv

# Output RTLIL netlist
hdlsim --netlist rtlil input.sv -o output.rtlil

# Output FIRRTL netlist
hdlsim --netlist firrtl input.sv -o output.fir
```

### Command-line Options

| Option | Description |
|--------|-------------|
| `-O0` / `-O1` / `-O2` / `-O3` | Optimisation level (default O2) |
| `--simulate`, `--sim` | JIT interpretation mode |
| `--cpp` | C++ codegen mode |
| `--netlist <fmt>` | Netlist output: `rtlil` or `firrtl` |
| `--netlist-out <path>` | Netlist output path |
| `--max-time <n>` | Maximum simulation time steps |
| `--simd <backend>` | SIMD backend: `auto` / `neon` / `avx2` / `soft` |
| `--cpp-compiler <exe>` | C++ compiler (default: clang++) |
| `--cpp-build-tool <exe>` | Build tool (default: ninja) |
| `--cpp-out-dir <dir>` | C++ output directory (default: build_cpp) |
| `--cpp-flags <...>` | Extra C++ compiler flags |
| `--timing`, `-t` | Print phase timings |
| `--help`, `-h` | Show help |

## Architecture Overview

```
Source (.sv)
  │
  ▼
lex    Lexing + preprocessing (macro expansion, conditional compilation)
  │
  ▼
parser Parsing → AST
  │
  ▼
sema   Semantic analysis → HIR (type inference, symbols, synthesis checks)
  │                        │
  │                   [AST arena freed]
  ▼
mir    Mid-level IR → SSA construction + CFG + optimisation passes
  │
  ├──────────────────────────┐
  ▼                          ▼
jit    JIT interpreter    cpp_gen  C++ codegen
  │
  ▼
lir    Netlist output (RTLIL / FIRRTL)
```

### Module Reference

| Module | Role |
|--------|------|
| `lex` | Lexer and preprocessor |
| `parser` | SystemVerilog parser |
| `ast` | Abstract syntax tree node definitions |
| `sema` | Semantic analysis, including synthesis-mode checks |
| `hir` | High-level IR (builder and memory pool) |
| `mir` | Mid-level IR (SSA, CFG, optimisation passes) |
| `lir` | Low-level IR (netlist cells / modules) |
| `transform` | Generic optimisation passes (graph, linear, netlist) |
| `jit` | JIT interpreter and SIMD acceleration |
| `cpp_gen` | C++ code generator |
| `base` | Infrastructure (arena, span, symbol pool, timer, etc.) |
| `diagnostics` | Diagnostic conversion |
| `display` | Diagnostic output (with color support) |
| `driver` | Compilation pipeline and CLI entry point |

## Library Usage

```rust
use hdlsim::driver::{CompileConfig, CompileCtx, OptLevel, run};

let ctx = CompileCtx::with_config(CompileConfig {
    input_path: "example.sv".into(),
    opt_level: OptLevel::O2,
    simd_backend: Default::default(),
    parallel_threads: None,
    synthesis_mode: false,
});

match run(ctx) {
    Ok(result) => {
        // result.hir_pool, result.mir_pool, result.lir_pool ...
    }
    Err(e) => eprintln!("compile error: {}", e),
}
```

## Contributing

Contributions are welcome! Please follow these guidelines:

### Contributor License Agreement

All contributions must be accompanied by a signed Contributor
License Agreement (CLA), which grants the maintainer the right to
distribute your contributions under both the AGPL-3.0 and the
commercial license. Please read the full text in
[`CLA.md`](CLA.md).

When you open a pull request, a CLA check will run automatically.
Confirm your agreement (for example, by commenting "+1" or "I agree"
on the pull request) to pass the check.

The CLA check is required: pull requests cannot be merged until the
check passes.

### Code Style

- **All code and comments must be written in English.** Documentation
  may be written in Chinese.
- **Strict 80-column limit per line.** See `rustfmt.toml`:
  ```toml
  max_width = 80
  reorder_imports = true
  use_small_heuristics = "Max"
  ```
- Run `cargo fmt` and `cargo clippy` before submitting.
- Refer to existing files such as `src/lex/lexer.rs` for comment style
  conventions.

### Pull Request Workflow

1. Fork the repository
2. Create a feature branch: `git checkout -b feature/xxx`
3. Write code and add tests
4. Ensure `cargo test` passes
5. Ensure `cargo fmt --check` shows no diffs
6. Open a PR describing your changes

### Running Tests

```sh
# Run all tests
cargo test

# Run specific test suites
cargo test --test sema_integration
cargo test --test lir_integration
cargo test --test synth_integration
```

### Development Directions

- Expand SystemVerilog synthesizable subset coverage
- Improve ModelSim simulation semantic compatibility (see `TODO.md`)
- Add new optimisation passes
- Support more netlist formats
- Improve diagnostic messages

## For Vendor Developers

If you are building your own synthesis or simulation tool on top of
HDLSim, see:

- [`docs/vendor_fpga.md`](docs/vendor_fpga.md) — FPGA vendor guide
- [`docs/vendor_eda.md`](docs/vendor_eda.md) — EDA vendor guide

## Further Documentation

| Document | Topic |
|----------|-------|
| [`docs/lex.md`](docs/lex.md) | Lexer module |
| [`docs/span.md`](docs/span.md) | Source location tracking |
| [`docs/arena.md`](docs/arena.md) | Arena memory management |
| [`docs/string_pool.md`](docs/string_pool.md) | String interning pool |
| [`docs/symbol_pool.md`](docs/symbol_pool.md) | Symbol pool |
| [`docs/type_pool.md`](docs/type_pool.md) | Type pool |
| [`docs/diagnostics.md`](docs/diagnostics.md) | Diagnostic system |
| [`docs/logger.md`](docs/logger.md) | Developer logger |
| [`docs/timer.md`](docs/timer.md) | Performance timer |
| [`docs/color.md`](docs/color.md) | Terminal color |
| [`docs/file_mgr.md`](docs/file_mgr.md) | File manager |
| [`docs/vendor_fpga.md`](docs/vendor_fpga.md) | FPGA vendor integration guide |
| [`docs/vendor_eda.md`](docs/vendor_eda.md) | EDA vendor integration guide |

## License

HDLSim is dual-licensed:

- **Open source**: Released under the GNU Affero General Public
  License v3 (AGPL-3.0). See the [LICENSE](LICENSE) file for details.
- **Commercial**: Companies that wish to use HDLSim in proprietary,
  closed-source products can purchase a commercial license. The
  commercial license permits closed-source use, modification, and
  distribution without the copyleft obligations of the AGPL-3.0. See
  the [COMMERCIAL-LICENSE](COMMERCIAL-LICENSE.md) for details.
