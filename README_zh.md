# HDLSim

[![英文文档](https://img.shields.io/badge/English_Docs-Click_here-brightgreen?style=for-the-badge)](./README.md)

[![CLA](https://img.shields.io/badge/CLA-Contributor_License_Agreement-green?style=for-the-badge)](CLA_zh.md)
[![License: AGPL-3.0](https://img.shields.io/badge/License-AGPL--3.0-blue?style=for-the-badge)](LICENSE)
[![Commercial License](https://img.shields.io/badge/License-Commercial-red?style=for-the-badge)](COMMERCIAL-LICENSE_zh.md)

HDLSim — 一个 HDL 综合前仿真器：为行为仿真优化，为综合就绪。

## 概述

HDLSim 是一个用 Rust 编写的 SystemVerilog 前端仿真与综合框架。它将
SystemVerilog 源文件解析为 AST，经语义分析、多级中间表示（IR）优化，
最终支持三种输出路径：

- **JIT 解释执行**：在进程内直接仿真，适合快速验证
- **C++ 代码生成**：生成独立可执行文件，适合大规模回归测试
- **网表输出**：输出 RTLIL / FIRRTL 网表，对接下游综合工具

项目采用模块化设计，每个编译阶段有独立的内存池（arena），AST 在流水线
结束后整体释放，HIR 及后续 IR 常驻各自内存池，兼顾性能与内存效率。

## 特性

- 完整的 SystemVerilog 词法分析与预处理（`define` / `ifdef` / `include` / 宏展开）
- 语法解析覆盖大部分可综合子集
- 语义分析（类型推导、符号解析、综合模式下的不可综合语句检查）
- 三级中间表示：HIR（高级）→ MIR（中级，含 SSA 构造与 CFG）→ LIR（低级网表）
- 多级优化 Pass：常量传播、死代码消除、GVN、LICM、CSE 等
- JIT 解释器，支持 SIMD 加速（NEON / AVX2）
- C++ 代码生成，使用 Ninja 构建系统
- RTLIL / FIRRTL 网表输出
- 并行编译支持（rayon）

## 快速开始

### 安装

需要 Rust 1.85+（edition 2024）。

```sh
git clone https://github.com/xxx/hdlsim.git
cd hdlsim
cargo build --release
```

编译产物在 `target/release/hdlsim`。

### 基本用法

```sh
# 仅编译检查
hdlsim input.sv

# JIT 仿真
hdlsim --simulate input.sv

# C++ 代码生成并运行
hdlsim --cpp input.sv

# 输出 RTLIL 网表
hdlsim --netlist rtlil input.sv -o output.rtlil

# 输出 FIRRTL 网表
hdlsim --netlist firrtl input.sv -o output.fir
```

### 命令行参数

| 参数 | 说明 |
|------|------|
| `-O0` / `-O1` / `-O2` / `-O3` | 优化级别（默认 O2） |
| `--simulate`, `--sim` | JIT 解释执行模式 |
| `--cpp` | C++ 代码生成模式 |
| `--netlist <fmt>` | 网表输出：`rtlil` 或 `firrtl` |
| `--netlist-out <path>` | 网表输出路径 |
| `--max-time <n>` | 最大仿真时间步 |
| `--simd <backend>` | SIMD 后端：`auto` / `neon` / `avx2` / `soft` |
| `--cpp-compiler <exe>` | C++ 编译器（默认：clang++） |
| `--cpp-build-tool <exe>` | 构建工具（默认：ninja） |
| `--cpp-out-dir <dir>` | C++ 输出目录（默认：build_cpp） |
| `--cpp-flags <...>` | 额外 C++ 编译 flags |
| `--timing`, `-t` | 打印各阶段耗时 |
| `--help`, `-h` | 显示帮助 |

## 架构概览

```
源文件 (.sv)
  │
  ▼
lex    词法分析 + 预处理（宏展开、条件编译）
  │
  ▼
parser 语法分析 → AST
  │
  ▼
sema   语义分析 → HIR（类型推导、符号解析、综合检查）
  │                        │
  │                    [AST arena 释放]
  ▼
mir    中级 IR → SSA 构造 + CFG + 优化 Pass
  │
  ├──────────────────────────┐
  ▼                          ▼
jit    JIT 解释执行    cpp_gen  C++ 代码生成
  │
  ▼
lir    网表输出（RTLIL / FIRRTL）
```

### 模块说明

| 模块 | 职责 |
|------|------|
| `lex` | 词法分析器与预处理器 |
| `parser` | SystemVerilog 语法解析器 |
| `ast` | 抽象语法树节点定义 |
| `sema` | 语义分析，含综合模式检查 |
| `hir` | 高级中间表示（IR 构建与内存池） |
| `mir` | 中级中间表示（SSA、CFG、优化 Pass） |
| `lir` | 低级中间表示（网表 cell / module） |
| `transform` | 通用优化 Pass（图级、线性级、网表级） |
| `jit` | JIT 解释器与 SIMD 加速 |
| `cpp_gen` | C++ 代码生成器 |
| `base` | 基础设施（arena、span、symbol pool、timer 等） |
| `diagnostics` | 错误诊断转换 |
| `display` | 诊断信息输出（含颜色支持） |
| `driver` | 编译流水线与 CLI 入口 |

## 作为库使用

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

## 参与项目

欢迎贡献！请遵循以下规范：

### 贡献者许可协议（CLA）

所有贡献必须附带签署的贡献者许可协议（CLA），该协议授予维护者
在 AGPL-3.0 和商业许可下分发您的贡献的权利。请阅读完整文本：
[`CLA_zh.md`](CLA_zh.md)。

当您提交拉取请求时，会自动运行 CLA 检查。确认您的同意（例如在
拉取请求上评论"+1"或"我同意"）即可通过检查。

CLA 检查为强制要求：检查通过前，拉取请求无法合并。

### 代码风格

- **代码和注释必须使用英文**。文档可以使用中文。
- **每行严格不超过 80 列**。配置见 `rustfmt.toml`：
  ```toml
  max_width = 80
  reorder_imports = true
  use_small_heuristics = "Max"
  ```
- 提交前运行 `cargo fmt` 和 `cargo clippy`。
- 模块内注释风格参考 `src/lex/lexer.rs` 等现有文件。

### 提交流程

1. Fork 本仓库
2. 创建特性分支：`git checkout -b feature/xxx`
3. 编写代码并添加测试
4. 确保 `cargo test` 全部通过
5. 确保 `cargo fmt --check` 无差异
6. 提交 PR 并描述改动内容

### 测试

```sh
# 运行全部测试
cargo test

# 运行特定模块测试
cargo test --test sema_integration
cargo test --test lir_integration
cargo test --test synth_integration
```

### 开发方向

- 扩展 SystemVerilog 可综合子集覆盖
- 完善 ModelSim 仿真语义兼容性（见 `TODO_zh.md`）
- 新增优化 Pass
- 支持更多网表格式
- 改进错误诊断信息

## 面向厂商开发者

如果你是基于 HDLSim 构建自己的综合器或仿真工具的厂商开发者，
请参阅：

- [`docs/vendor_fpga_zh.md`](docs/vendor_fpga_zh.md) — FPGA 厂商指南
- [`docs/vendor_eda_zh.md`](docs/vendor_eda_zh.md) — EDA 厂商指南

## 更多文档

| 文档 | 说明 |
|------|------|
| [`docs/lex_zh.md`](docs/lex_zh.md) | 词法分析模块 |
| [`docs/span_zh.md`](docs/span_zh.md) | 源码位置追踪 |
| [`docs/arena_zh.md`](docs/arena_zh.md) | Arena 内存管理 |
| [`docs/string_pool_zh.md`](docs/string_pool_zh.md) | 字符串池 |
| [`docs/symbol_pool_zh.md`](docs/symbol_pool_zh.md) | 符号池 |
| [`docs/type_pool_zh.md`](docs/type_pool_zh.md) | 类型池 |
| [`docs/diagnostics_zh.md`](docs/diagnostics_zh.md) | 诊断系统 |
| [`docs/logger_zh.md`](docs/logger_zh.md) | 日志系统 |
| [`docs/timer_zh.md`](docs/timer_zh.md) | 计时器 |
| [`docs/color_zh.md`](docs/color_zh.md) | 终端颜色 |
| [`docs/file_mgr_zh.md`](docs/file_mgr_zh.md) | 文件管理 |
| [`docs/vendor_fpga_zh.md`](docs/vendor_fpga_zh.md) | FPGA 厂商集成指南 |
| [`docs/vendor_eda_zh.md`](docs/vendor_eda_zh.md) | EDA 厂商集成指南 |

## 许可证

HDLSim 采用双许可证：

- **开源版**：以 GNU Affero General Public License v3 (AGPL-3.0)
  发布。详见 [LICENSE](LICENSE) 文件。
- **商业版**：希望在专有、闭源产品中使用 HDLSim 的公司可以购买
  商业许可证。商业许可证允许闭源使用、修改和分发，不受 AGPL-3.0
  的 copyleft 义务约束。详见
  [COMMERCIAL-LICENSE_zh](COMMERCIAL-LICENSE_zh.md) 文件。
