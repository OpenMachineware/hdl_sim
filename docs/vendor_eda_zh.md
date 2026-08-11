# vendor_eda_zh —— EDA 厂商综合前端接入指南

> **目标读者**：EDA 工具链厂商（如 Synopsys / Cadence / Siemens EDA 等），
> 希望将 HDLSim 作为自研综合器、形式验证工具或设计检查工具的 SystemVerilog 前端，
> 或作为现有综合流程的标准化解析层。

---

## 1. 为什么选择 HDLSim

在 EDA 领域，SystemVerilog 解析和语义分析通常是综合引擎中**最复杂、最不可见**的部分。
HDLSim 将其拆解为清晰的独立阶段，让 EDA 厂商可以：

| 需求 | HDLSim 提供的方案 |
|------|-------------------|
| 标准 SV 解析 | 完整的 202x 标准子集解析器，支持 `interface`、`generate`、`assert` 等 |
| 语义分析 | 类型推导、符号表、驱动/负载分析、读写方向检查 |
| 不可综合检查 | `synthesis_mode` 标志，一行启用，37 个错误类别 |
| 中间表示 | HIR（Sea-of-Nodes）、MIR（CFG+SSA）、LIR（网表），三层可选 |
| 可定制性 | Rust trait 驱动的插件体系，可注入自定义 pass |
| 许可证 | MIT，适合商业闭源产品集成 |

---

## 2. 编译管线全景

HDLSim 的管线按内存和用途分为五个阶段，EDA 厂商可以在任意阶段介入：

```text
┌─────────────────────────────────────────────────────────────────┐
│                     Phase 1: Parse                               │
│  FileReader → LexToken → Parser → AstNode (DroplessArena)       │
│  产物: Vec<AstNode> + ParserErrorCollector                       │
│  内存: Arena 分配，零额外堆分配                                   │
├─────────────────────────────────────────────────────────────────┤
│                     Phase 2: Sema                                │
│  SemaVisitor 遍历 AST → 类型推导、符号解析、作用域管理            │
│  产物: SemaContext (types, symbols, references)                  │
│  关键: synthesis_mode=true → 不可综合语句在此阶段报错              │
├─────────────────────────────────────────────────────────────────┤
│                     Phase 3: HIR                                 │
│  HIRBuilder → Sea-of-Nodes 图 (HIRPool)                         │
│  产物: 数据流图 + 控制流信息                                     │
│  内存: 独立 HIRPool，Sem 上下文已关闭                             │
├─────────────────────────────────────────────────────────────────┤
│                     Phase 4: MIR (可选)                          │
│  MIRScanner → CFG 发现 → SSABuilder → MIRPool                   │
│  产物: CFG + SSA 格式的三地址 MIR                                │
│  关键: rayon 并行处理多进程                                      │
├─────────────────────────────────────────────────────────────────┤
│                     Phase 5: LIR (可选)                          │
│  LIRBuilder (MIR→LIR) → 优化管线 → RTLIL/FIRRTL                  │
│  产物: 工艺无关网表 (~20 种原语)                                 │
└─────────────────────────────────────────────────────────────────┘
```

**EDA 厂商的灵活接入点**：

- **只需 SV 前端** → 消费 Phase 2 的 `SemaContext`（类型、符号、定义-使用链）
- **需要数据流分析** → 消费 Phase 3 的 `HIRPool`（节点图的类型推导图）
- **需要做综合** → 消费 Phase 4/5 的 `MIRPool` / `LIRModule`

---

## 3. 三阶段接入模型

### 3.1 作为设计检查/Lint 工具前端

如果你们的产品是设计规则检查器（如 SpyGlass、Lint 工具）：

```rust
use hdlsim::driver::{CompileConfig, CompileCtx};

let ctx = CompileCtx::with_config(CompileConfig {
    input_path: "design.sv".into(),
    synthesis_mode: true,
    ..Default::default()
});

let result = hdlsim::driver::run(ctx)?;

// 在 HIRPool 上运行自定义分析 pass
let reader = result.hir_pool.view();
for module_id in &result.module_ids {
    // 遍历每个模块的 HIR 节点，做编码规范检查
    // 例：检查 always_ff 中的非阻塞赋值
    // 例：检查 clock domain crossing
    // 例：检查 reset 同步策略
}
```

**EAD 厂商可以从 `SemaContext` 中获得**：
- 每个 identifier 的类型和定义位置（`syntax_to_type`、`symbol_to_def_syntax`）
- 所有引用关系（`references`：谁引用了谁）
- 模块端口方向、宽度、类型信息

### 3.2 作为综合工具前端

如果你们的产品是综合引擎（如 Design Compiler、Genus 的竞品）：

```rust
use hdlsim::lir::NetlistFormat;

let ctx = CompileCtx::with_config(CompileConfig {
    input_path: "design.sv".into(),
    synthesis_mode: true,
    opt_level: hdlsim::driver::context::OptLevel::High,
    ..Default::default()
});

// 走完整 MIR + LIR 管线
let mir_pool = hdlsim::driver::compile_to_mir(ctx)?;
let lir_module = LIRBuilder::build(&mir_pool)?;

// LIR 优化（与工艺无关）
hdlsim::transform::netlist::run_lir_passes(&mut lir_module, 32);

// 从这里开始，做你们自己的 tech-mapping
// LIR 原语 → 你们的标准单元库
for cell in &lir_module.cells {
    tech_map_cell(cell, &your_library);
}
```

### 3.3 作为形式验证工具前端

需要设计等价性（equivalence checking）或属性验证：

```rust
// 从 HIR 提取 assertion 信息（Sea-of-Nodes 中的 assert 节点）
let reader = result.hir_pool.view();
for process in reader.processes() {
    for node in process.nodes() {
        match node.kind() {
            HIRKind::Assert { cond, msg } => {
                // 提取断言条件 → 送入 SAT/SMT 引擎
                let btor2 = encode_to_btor2(cond, &reader);
            }
            _ => {}
        }
    }
}
```

Sema 层的 `references` 映射可直接用于提取时序路径上的 flip-flop 依赖链。

---

## 4. 扩展不可综合检查

hdl_sim 内置了 14 种不可综合语句的检查（见 `vendor_fpga_zh.md` 第 3 节）。
但 EDA 级别的综合通常有更严格的规范要求。以下是扩展方法：

### 4.1 在 sema 层扩展

在 `src/sema/visitor.rs` 中添加你们的规则：

```rust
// 例：禁止多驱动（多个 always 块驱动同一信号）
// 在 visit_module() 结尾添加：
fn check_multi_driver(&self, module: &AstModule) {
    let mut driven: FxHashMap<SymbolId, Vec<SyntaxId>> = FxHashMap::default();
    for item in &module.items {
        if let AstModuleItem::Stmt(stmt) = item {
            collect_driven_signals(stmt, &mut driven);
        }
    }
    for (sig, drivers) in driven {
        if drivers.len() > 1 {
            self.ctx.emit_error(
                drivers[0],
                span,
                SemaErrorKind::MultipleDrivers {
                    signal: self.ctx.strings.resolve(sig).to_string(),
                    drivers: drivers.iter().map(|s| format!("{:?}", s)).collect(),
                },
            );
        }
    }
}
```

然后注册新的错误类别：

```rust
// src/sema/error.rs
pub enum SemaErrorKind {
    // ... 已有变体 ...
    MultipleDrivers {
        signal: String,
        drivers: Vec<String>,
    },
}
```

### 4.2 在 LIR 层扩展（后 sema 检查）

某些规则在网表层面才可见（如组合环、浮空节点），应在 LIR pass 中处理：

```rust
// src/transform/netlist/comb_loop.rs
pub fn comb_loop_check(module: &LIRModule) -> Vec<CombLoop> {
    // 从输出端口反向遍历 fan-in，检测组合环
}
```

---

## 5. 自定义优化管线

HDLSim 的 LIR 优化管线由独立的 pass 组成，每个 pass 是纯函数：

```rust
pub fn run(module: &mut LIRModule) -> u32;
// 返回: 该 pass 所做的变换次数
```

**插入自定义 pass**：

```rust
// 定义自己的 pass
pub fn my_timing_aware_merge(module: &mut LIRModule) -> u32 {
    // 例：将相邻的 $and + $or 合并为 $aoi
    // 这可以减少一级门延时
}

// 接入管线
pub fn run_my_lir_passes(module: &mut LIRModule, max_pass: u32) -> LIRPassStats {
    let mut stats = LIRPassStats::default();
    for _ in 0..max_pass {
        stats.const_fold += run_const_fold(module);
        stats.identity_elim += run_identity_elim(module);
        stats.logic_merge += run_logic_merge(module);
        stats.cse += run_cse(module);
        // ↓ 你们自己的 pass
        // my_timing_aware_merge(module);
        stats.dead_cells += run_dead_cell(module);
    }
    stats
}
```

**在 HIR 层插入 pass**（更早的优化机会）：

```rust
// 在 HIRPool 上做节点替换、常量折叠等
// src/transform/hir/my_pass.rs
pub fn run(pool: &mut HIRPool) -> u32 {
    // 例：SEA-of-Nodes 级别的 strength reduction
}
```

---

## 6. 与 Tcl 脚本系统的集成

如果你的综合工具使用 Tcl 作为脚本接口（行业标准），有两种集成模式：

### 模式一：通过二进制调用

```tcl
# your_synth.tcl
proc elaborate {design} {
    exec hdlsim --netlist rtlil --netlist-out /tmp/elab.il $design
    # 读入 RTLIL → 你们的综合引擎
    read_rtlil /tmp/elab.il
}
```

### 模式二：通过 FFI / Rust API 嵌入

```
tcl → FFI (C ABI) → Rust (HDLSim lib) → LIR → 你们的综合器
```

在 Rust 侧暴露 `extern "C"` 接口：

```rust
#[no_mangle]
pub extern "C" fn hdlsim_read_design(
    path: *const c_char,
    opts: *const SynthesisOptions,
) -> *mut DesignHandle {
    // 编译 → 返回不透明句柄
}
```

在 Tcl 侧通过 `load` 或 `ffidl` 调用。

---

## 7. 与标准单元库的对接

将 LIR 原语映射到标准单元库是综合器的核心任务。以下是推荐的对接策略：

### 7.1 工艺库模型

```rust
/// 你们的标准单元描述
struct StandardCell {
    name: String,           // 例: "NAND2_X1"
    function: CellFunction, // 与 LIRCellKind 的映射
    drive_strength: Drive,  // X1, X2, X4, ...
    area: f64,
    timing: TimingArc,
    power: PowerModel,
}

enum CellFunction {
    Nand2, And2, Or2, Nor2, Xor2, Inv,
    Dff { setup: f64, hold: f64 },
    Mux2, Mux4,
    FullAdder,
    // ...
}
```

### 7.2 Tech-Mapping Pass

```rust
pub fn tech_map(module: &mut LIRModule, lib: &CellLibrary) -> MappedNetlist {
    let mut netlist = MappedNetlist::new();

    for cell in &module.cells {
        match &cell.kind {
            LIRCellKind::And { width: 2 } => {
                // NAND + INV = AND
                let nand = lib.find_best("NAND2", cell.timing_constraint);
                let inv  = lib.find_best("INV", cell.timing_constraint);
                netlist.add_cell(nand);
                netlist.add_cell(inv);
            }
            LIRCellKind::Mux { width } => {
                if *width == 2 {
                    let mux = lib.find_best("MUX2", cell.timing_constraint);
                    netlist.add_cell(mux);
                } else {
                    // 树形分解：4:1 MUX = 3 个 2:1 MUX
                    decompose_wide_mux(width, &mut netlist, lib);
                }
            }
            // ... 更多映射规则
        }
    }
    netlist
}
```

### 7.3 时序优化

在 tech-mapping 前后可以做时序驱动的优化：

```rust
// 关键路径分析 + 门尺寸调整
pub fn gate_sizing(netlist: &mut MappedNetlist, timing: &TimingEngine) {
    let paths = timing.find_critical_paths(netlist);
    for path in paths {
        if path.slack < 0.0 {
            netlist.upsize_cells_on(path, /* target_ratio */ 1.2);
        } else {
            netlist.downsize_cells_on(path, /* target_ratio */ 0.8);
        }
    }
}
```

---

## 8. 调试与诊断

### 8.1 查看编译产物

```rust
// 打印 HIR 图（含类型信息）
hdlsim::display::dump_hir(&hir_pool);

// 打印 MIR CFG
hdlsim::display::dump_mir_cfg(&mir_module);

// 打印 LIR 网表
hdlsim::display::dump_lir(&lir_module);
```

### 8.2 追踪源位置

Sema 层的 `syntax_to_type` 和 `symbol_to_def_syntax` 保留了从 AST node →
源文件行列的完整映射链。结合 `GlobalContext` 中的 `SourceDb`，可以在错误消息中
精确标注源码位置。

### 8.3 自定义诊断

```rust
use hdlsim::display::DiagnosticEmitter;

let mut emitter = DiagnosticEmitter::new(&gctx.source_db(), &gctx.strings());

// 发射你们自己的诊断
emitter.emit(
    file_id,
    span,
    format!("foo.v: 检测到潜在的 latch 推断: signal '{}'", sig_name),
    "info",
);
```

---

## 9. 架构设计理念 —— 为 EDA 工具链而生

HDLSim 的架构遵循以下原则，专为 EDA 工具链的高要求设计：

| 设计原则 | 实现方式 |
|----------|----------|
| **零拷贝 AST** | `DroplessArena` 分配，GC-free，析构即释放 |
| **独立 IR 层** | HIR/MIR/LIR 各自有独立的 Pool，不互相引用 |
| **可插拔 Pass** | 每个 Pass 是纯函数 `fn(Module) -> u32` |
| **并行友好** | 无全局锁，MIR SSA 构建支持 `rayon` |
| **错误隔离** | Parser 和 Sema 的错误收集器独立于编译管线 |
| **MIT License** | 无传染性条款，适合商业闭源产品集成 |

---

## 10. 总结

```
推荐的 EDA 厂商接入路径：

  ┌──────────────────────────────────────────────────┐
  │  你的产品是什么？                                  │
  ├────────────┬──────────────┬───────────────────────┤
  │  设计检查   │   综合引擎    │   形式验证             │
  │  (Lint)    │  (Synthesis) │  (Formal)             │
  ├────────────┼──────────────┼───────────────────────┤
  │  消费       │  消费 LIR +  │  消费 HIR +           │
  │  SemaContext│  自定义 Pass │  断言提取             │
  │  类型信息 + │   + 原语映射 │   + 路径编码           │
  │  符号表     │  → CBD/netlist│  → SAT/SMT            │
  └────────────┴──────────────┴───────────────────────┘

  所有模式共享相同的 Phase 1-2（parse + sema），
  差异仅在消费端和后处理管线。
```
