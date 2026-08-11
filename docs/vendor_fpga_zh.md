# vendor_fpga_zh —— FPGA 厂商综合前端接入指南

> **目标读者**：FPGA 工具链厂商（如 Xilinx / Altera / Gowin / Anlogic 等），
> 希望将 HDLSim 作为自研综合器的 SystemVerilog 前端，输出可映射到 FPGA 原语的网表。

---

## 1. 概述

HDLSim 是一个面向现代 SystemVerilog 的编译器前端，提供从源码到 **LIR（Low-level IR）** 的完整管线。
LIR 是一个与工艺无关的硬件网表 IR，只包含约 20 种基础原语（`$and`, `$add`, `$mux`, `$dff` 等），
可直接映射到 RTLIL `$cell` 或 FIRRTL 原语。

对于 FPGA 厂商，HDLSim 的价值在于：

| 能力 | 说明 |
|------|------|
| 完整 SV 解析 | 支持 202x 标准子集，含 `always_comb/ff/latch`、`logic`、interface、generate 等 |
| 语义分析 | 类型检查、符号解析、驱动/负载分析，在编译期发现问题 |
| 不可综合检查 | `--netlist` 模式下自动报错 `initial`、`#delay`、`fork` 等仿真语句 |
| LIR 优化管线 | identity elimination → const fold → logic merge → CSE → dead cell |
| 可扩展架构 | 模块化设计，Rust trait 驱动，可插入自定义 pass 或后端 |

整个流程：

```text
SystemVerilog 源码
    │
    ▼
┌─────────┐   ┌─────────┐   ┌─────────┐
│  Lex    │ → │ Parse   │ → │  Sema    │
│  (词法)  │   │ (语法树) │   │ (语义分析) │
└─────────┘   └─────────┘   └─────────┘
                                  │
                                  ▼
┌─────────┐   ┌─────────┐   ┌─────────┐
│   HIR   │ → │   MIR   │ → │   LIR   │ →  RTLIL / FIRRTL
│ (Sea of │   │ (CFG +  │   │ (网表IR) │
│  Nodes) │   │   SSA)  │   └─────────┘
└─────────┘   └─────────┘
```

---

## 2. 快速接入 —— 三阶段模型

FPGA 厂商的接入可以分为三个阶段，按需推进：

### 阶段一：替换解析前端（最快）

如果你的工具链已有自己的综合引擎，仅需 SystemVerilog 解析能力：

```rust
use hdlsim::driver::{CompileConfig, CompileCtx};

let ctx = CompileCtx::with_config(CompileConfig {
    input_path: "design.sv".into(),
    synthesis_mode: true,      // ← 自动拒绝不可综合语句
    ..Default::default()
});

let result = hdlsim::driver::run(ctx)?;
// result.hir_pool 包含完整的 Sea-of-Nodes HIR
// result.ctx       包含 StringPool / TypePool / SourceDb
```

拿到 `HIRPool` 后，可以遍历模块、进程和表达式图，生成你们自己的中间表示。

### 阶段二：直接消费 LIR 网表

如果你的工具链接受 RTLIL 或 FIRRTL 格式，可以直接使用 LIR 输出：

```rust
use hdlsim::lir::NetlistFormat;

// 走完整编译管线 → MIR → LIR
let mir_pool = hdlsim::driver::compile_to_mir(ctx)?;

// MIR → LIR lowering + optimisation
let lir_module = hdlsim::lir::builder::LIRBuilder::build(&mir_pool)?;

// 运行 LIR 优化
hdlsim::transform::netlist::run_lir_passes(&mut lir_module, /* max_passes */ 32);

// 序列化输出
let rtlil_text = hdlsim::lir::emit_netlist(&mir_module, NetlistFormat::Rtlil)
    .expect("RTLIL serialisation not yet implemented");
std::fs::write("output.il", rtlil_text)?;
```

### 阶段三：自定义后端直出 FPGA 原语

如果你的工具链有自己的网表格式（而非 RTLIL/FIRRTL），可以：

1. **直接遍历 LIR cells**，将 `LIRCellKind` 映射到 FPGA 原语：

```rust
use hdlsim::lir::cell::LIRCellKind;

for cell in &lir_module.cells {
    match &cell.kind {
        LIRCellKind::And { .. } => emit_lut4(cell),       // → 4-LUT
        LIRCellKind::Add { .. } => emit_carry_chain(cell),  // → CARRY4
        LIRCellKind::Dff { .. }  => emit_flipflop(cell),    // → FDRE
        LIRCellKind::Mux { .. }  => emit_muxf7(cell),       // → MUXF7
        // ...
    }
}
```

2. **插入自定义 LIR pass**，做器件特定的优化：

```rust
// 例：将多路选择器链折叠为专用级联原语
pub fn mux_chain_fold(module: &mut LIRModule) -> u32 {
    let mut rewrites = Vec::new();
    for cell in &module.cells {
        if let LIRCellKind::Mux { .. } = &cell.kind {
            // 识别 MUX 级联模式 → 替换为目标器件原语
        }
    }
    apply_rewrites(module, &rewrites)
}
```

---

## 3. 合成模式与不可综合检查

当用户以 `--netlist rtlil` 或 `--netlist firrtl` 运行 HDLSim 时，
编译器自动进入 **综合模式**（`synthesis_mode = true`）。

在此模式下，Sema 层面会对以下语句报错并终止编译：

| 语句 | 原因 |
|------|------|
| `initial` / `final` | 仿真专用 |
| `always`（无 `_comb/_ff/_latch` 后缀） | 歧义，应显式声明意图 |
| `#delay` | 时序延时不可映射到硬件 |
| `@(event)` 作为语句 | 事件等待不可综合 |
| `wait` / `wait_order` | level-sensitive 等待 |
| `fork...join` | 仿真并发 |
| `force` / `release` / `deassign` | 仿真控制原语 |
| `forever` | 无边界无限循环 |
| `disable fork` | 进程控制 |
| `assert` | 断言不可映射到门级 |

如果你们有额外的不可综合规则（如禁止 `real` 类型、禁止多驱动等），
可以在 `SemaVisitor::visit_stmt()` 中添加对应的 `check_synthesis()` 调用。

---

## 4. LIR 原语 → FPGA 原语映射指南

LIR 定义了约 20 种工艺无关原语。以下是**典型的 FPGA 映射方案**：

```text
LIR 原语           Xilinx 7-Series       Intel Cyclone V     Gowin GW1N
─────────────────────────────────────────────────────────────────────────────
$and / $or / $xor   LUT6 / LUT5           ALM / LUT6          LUT4
$not                 LUT1 (inv)            LUT1 (inv)          LUT1
$add / $sub          CARRY4 + LUT         Adder + LUT         ALU
$mul                 DSP48E1               DSP Block           MULT18X18
$mux                 MUXF7 + MUXF8        MUX21               MUX2
$eq / $ne / $lt      比较器 → LUT          Comparator → LUT    Comparator → LUT
$shl / $shr          移位 → LUT            移位 → LUT           移位 → LUT
$dff                  FDRE / FDSE          DFFE                DFF
$ram                  BRAM36                M9K                 BSRAM
$concat              布线                  布线                 布线
$slice (bit-select)  布线                  布线                 布线
```

**关键点**：

- LIR 不做 tech-mapping，这一层由你们自己的综合器完成。
- LIR 优化管线（CSE、const fold 等）在 lowering 之前运行，减少原语数量。
- 模块层次保留，`LIRInstance` 可以映射到底层 P&R 的 hierarchy。

---

## 5. 扩展 LIR 以支持 FPGA 专用原语

如果你的 FPGA 有 LIR 未覆盖的硬件原语（如 DSP 级联、SERDES、PLL），有两种扩展方式：

### 方式一：在 LIR 外做后处理

保持 LIR 不变，在你们的消费端识别模式并替换：

```text
LIR 输出 (含 $mul + $add) → 你的识别器 → DSP48 级联映射
```

### 方式二：扩展 LIRCellKind

在 `src/lir/cell.rs` 中向 `LIRCellKind` 枚举添加新变体：

```rust
pub enum LIRCellKind {
    // 已有通用原语 ...
    And { width: u32 },
    Add { width: u32 },
    // ...

    // FPGA 专用原语（可选 feature gate）
    #[cfg(feature = "xilinx")]
    Dsp48 { /* ... */ },
    #[cfg(feature = "xilinx")]
    Bufg { /* ... */ },
}
```

然后在 `LIRBuilder` 中做模式匹配，将符合条件的子图替换为专用原语。

> ⚠️ 扩展 LIR 会影响后续格式序列化（RTLIL / FIRRTL），保持 `RTLIL` 和 `FIRRTL` 的发射器不处理专用原语是可行的
> ——你只需要关心自己的后端消费路径。

---

## 6. 集成到现有 Tcl / Make 流程

### CLI 模式

```bash
# 输出 RTLIL（用于 Yosys 或自有后端）
hdlsim --netlist rtlil --netlist-out synth.il design.sv

# 输出 FIRRTL（用于 CIRCT / Chisel 生态）
hdlsim --netlist firrtl --netlist-out synth.fir design.sv
```

### 库模式（嵌入到 Rust 工具链）

```rust
// 作为 Rust crate 使用
hdlsim = { git = "..." }

// 在你的代码中
fn run_synthesis(src: &str) -> Result<LIRModule> {
    let ctx = CompileCtx::with_config(CompileConfig {
        input_path: PathBuf::from(src),
        synthesis_mode: true,
        ..Default::default()
    });
    let mir_pool = hdlsim::driver::compile_to_mir(ctx)?;
    let lir = LIRBuilder::build(&mir_pool)?;
    // ... 自定义优化 + tech mapping
    Ok(lir)
}
```

### 通过 FFI 嵌入到 C/C++ 流程

如果你需要从 C/C++ 或 Tcl 调用 HDLSim，建议暴露一个 C ABI 接口：

```rust
#[no_mangle]
pub extern "C" fn hdlsim_synthesize(
    src_path: *const c_char,
    out_path: *const c_char,
    format: u32,  // 0 = RTLIL, 1 = FIRRTL
) -> i32 {
    // 解析参数、编译、序列化
    // 返回 0 = success, 1 = error
}
```

```c
// 在你的 C/C++ 综合引擎中调用
int rc = hdlsim_synthesize("design.sv", "synth.il", 0);
```

---

## 7. 性能预期与集成建议

| 环节 | 典型耗时（10K 行 SystemVerilog） |
|------|----------------------------------|
| Parse + Sema | < 0.1s |
| HIR 构建 | < 0.05s |
| MIR lowering (CFG + SSA) | < 0.1s |
| LIR lowering | 待实现 |
| LIR 优化（5 轮 pass） | < 0.05s |

- HDLSim 不做 RTL 仿真并行化（那是你们仿真器的事），
  但在编译管线中，MIR 的 SSA 构建已支持 `rayon` 并行。
- LIR 优化管线是无状态的纯函数，可以放心并行处理多个模块。

---

## 8. 总结

```
推荐接入路径（FPGA 厂商）：

  阶段一：接入 HIRPool 作为解析前端  → 1-2 天
  阶段二：消费 LIR → RTLIL / FIRRTL  → 3-5 天
  阶段三：自定义 FPGA 后端 + 原语映射  → 取决于器件复杂度

  全部三阶段使用相同的编译管线，只是消费端不同。
  synthesis_mode=true 自动处理不可综合检查，无需额外工作。
```
