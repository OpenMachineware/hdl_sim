# HDLSim EDA Vendor Integration Guide

> How to build your own synthesis tool on top of HDLSim

---

## Overview

HDLSim provides a complete SystemVerilog frontend and multi-level
IR infrastructure. EDA vendors can use it as a pre-synthesis
platform to build customized synthesis tools, formal verification
engines, or lint tools.

This document covers the full integration path — from extending the
frontend to customising the backend.

---

## 1. Architecture Integration Points

```
SystemVerilog Source
       │
       ▼
┌──────────────┐
│ lex + parser │  ← Extend: add language constructs
├──────────────┤
│    sema      │  ← Extend: custom semantic checks / lint rules
├──────────────┤
│  HIR → MIR   │  ← Extend: add custom IR nodes or passes
├──────────────┤
│     LIR      │  ← Core: netlist representation
├──────────────┤
│   netlist    │  ← Customise: RTLIL / FIRRTL / Internal DB
└──────────────┘
       │
       ▼
  Your Synthesis Engine
```

---

## 2. Using HDLSim as a Library

Add to your `Cargo.toml`:

```toml
[dependencies]
hdlsim = { path = "/path/to/hdlsim" }
```

### Minimal Compilation Pipeline

```rust
use hdlsim::driver::{CompileConfig, CompileCtx, OptLevel, run};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = CompileConfig {
        input_path: "design.sv".into(),
        opt_level: OptLevel::O2,
        simd_backend: Default::default(),
        parallel_threads: None,
        synthesis_mode: true, // mandatory for netlist output
    };

    let ctx = CompileCtx::with_config(config);
    let result = run(ctx)?;

    // result.hir_pool — high-level IR
    // result.mir_pool — mid-level IR (SSA, CFG)
    // result.lir_pool — low-level IR (netlist)

    work_with_lir(&result.lir_pool);
    Ok(())
}
```

---

## 3. Three Product Forms

Based on where you intercept the pipeline:

### 3.1 "HDLSim Lint" — Source-Level Analysis

**Integration point**: HIR after semantic analysis

**Application scenarios**:
- Custom coding style checks
- Design rule violations
- Clock domain crossing analysis
- Reset tree analysis

**How to use**:

```rust
let result = run(ctx)?;
let hir = &result.hir_pool;

// Traverse HIR modules
for module in hir.modules() {
    // Check module structure
    // Check port directions
    // Check signal naming
}
```

**What is accessible**:
- All top-level modules and their instantiation relationships
- Module ports, parameters, internal signals
- Complete signal type information (width, signedness, dimension)
- `always_comb` / `always_ff` / `always_latch` distinction
- Module hierarchy graph

**What is not accessible**:
- Low-level logic (HIR does not matter about gates)

---

### 3.2 "HDLSim Synthesis" — Logic Synthesis

**Integration point**: LIR (Low-level IR) output

**Application scenarios**:
- Standard cell mapping
- FPGA LUT mapping
- RTLIL → Yosys pass chain
- Custom technology mapping

**How to use**:

```rust
let result = run(ctx)?;
let lir = &result.lir_pool;

for cell in lir.cells() {
    match cell.kind {
        LIRCellKind::And => { /* map to technology */ }
        LIRCellKind::Mux => { /* map to MUX */ }
        LIRCellKind::Dff => { /* map to flip-flop */ }
        LIRCellKind::Add => { /* map to adder */ }
        // ...
    }
}
```

**LIRCellKind — current netlist primitives**:

| Category | Cell Kinds |
|----------|-----------|
| Logic | `Not`, `And`, `Or`, `Xor`, `Nand`, `Nor`, `Xnor`, `AndNot`, `OrNot` |
| Arithmetic | `Add`, `Sub`, `Mul`, `Div`, `Mod`, `Neg`, `UAdd`, `USub`, `Eq`, `Neq`, `Lt`, `Le`, `Gt`, `Ge`, `ULt`, `ULe`, `UGt`, `UGe`, `Pow`, `PAdd`, `PSub` (`P` prefix = partially-pipelined) |
| Shifts | `Shl`, `Shr`, `SShl`, `SShr`, `PShl`, `PShr`, `PSShl`, `PSShr` (`S` prefix = signed, `P` = pipelined) |
| Reduction | `RedAnd`, `RedOr`, `RedXor`, `RedNand`, `RedNor`, `RedXnor` |
| Muxes | `Mux`, `Pmux`, `SyncMux` |
| Sequential | `Dff`, `Dffs` (sync reset), `Dffa` (async reset), `Adff`, `Adffs`, `Sdff`, `Sdffce`, `Dlatch`, `Dlatchsr` |
| Memory | `Ram`, `Rom` |
| Special | `Buf`, `BufIf`, `Const`, `Concat`, `Slice`, `Extend`, `Extract`, `Tristate` |
| FSMs | `Fsm`, `FsmOnehot` |
| Comparison | `Assert`, `Assume`, `Live`, `Fair`, `Cover` |
| Arithmetic | `Alu`, `Fa` (full adder) |
| Multiplexers | `Bmux` (wide mux), `Demux` (demux) |
| Counters | `Counter`, `UpCounter`, `DownCounter` |

### 3.3 "HDLSim Formal" — Formal Verification

**Integration point**: MIR (Mid-level IR) after analysis

**Application scenarios**:
- `assert` / `assume` / `cover` property verification
- Model checking
- Equivalence checking

**How to use**:

```rust
let result = run(ctx)?;
let mir = &result.mir_pool;

for unit in mir.units() {
    // Access CFG (control flow graph)
    let cfg = unit.cfg();
    // Access SSA representation
    // Extract assertions and assumptions
}
```

**Available information**:
- Complete SSA form
- Basic block CFG
- `assert` / `assume` / `cover` / `live` / `fair` annotations
- Module hierarchy (instantiation chain)

---

## 4. Extending the Frontend

### 4.1 Adding Syntax Constructs

If you need to support custom pragmas or vendor-specific syntax:

1. Extend the lexer in `src/lex/`
2. Add AST node types in `src/ast/`
3. Extend the parser in `src/parser/`
4. Add semantic rules in `src/sema/`
5. Add HIR/MIR lowering if the construct has runtime semantics

### 4.2 Adding Semantic Checks

Insert custom checks in `src/sema/visitor.rs`:

```rust
// After sema analysis, call custom check
fn visit_module(&mut self, module: &AstModule) {
    self.check_naming_conventions(module);
    self.check_clock_domain_crossings(module);
    // ... existing logic
}
```

### 4.3 Custom Synthesis-Mode Checks

```rust
if self.synthesis_mode {
    self.check_no_initial_blocks(module);
    self.check_no_delays(module);
    self.check_no_forks(module);
    // Your custom checks here
}
```

---

## 5. Extending LIR / Netlist

### What LIR is

LIR is a **technology-independent netlist** consisting of:
- `LIRModule` — top-level module
- `LIRCell` — netlist cells (Dff, And, Mux, etc.)
- `LIRWire` — netlist wires connecting cells
- `LIRPort` — module-level I/O

### Adding a Custom LIR Cell Type

```rust
pub enum LIRCellKind {
    // ... existing
    // Your custom:
    MyCustomDsp,
}
```

Then hook it up in the lowering pass (`src/transform/`).

### Custom Netlist Pass

```rust
use hdlsim::lir::LIRPool;

pub fn my_technology_map(pool: &mut LIRPool) {
    for cell in pool.cells_mut() {
        // Replace generic cells with your technology cells
    }
}
```

---

## 6. Post-Synthesis Flow

### Technology Library Binding

1. Read your technology library (`.lib` / `.db` / custom format)
2. Match LIR cells to technology cells
3. Insert buffers, size gates
4. Optimise (area / timing / power)

### Standard Cell Integration

```rust
pub struct TechLibrary {
    pub cells: FxHashMap<String, TechCell>,
}

pub struct TechCell {
    pub name: String,
    pub function: String,      // Boolean function
    pub area: f64,
    pub timing: Vec<TimingArc>,
    pub pins: Vec<Pin>,
}

pub fn bind_technology(
    lir: &LIRPool,
    tech: &TechLibrary,
) -> TechMappedNetlist {
    // Find the best-matching technology cell for each LIR cell
    // Optimise for target metrics
}
```

### Integration with Industry Tools

**Yosys**: use HDLSim's RTLIL output `hdlsim --netlist rtlil -o design.rtlil`

**OpenROAD**: RTLIL → Yosys → OpenROAD flow

**Custom EDA tool**: consume LIRPool directly for maximum flexibility

---

## 7. Scripting Interface

If your flow relies on Tcl scripting (similar to Genus / Design
Compiler):

```rust
// Pseudocode — your custom Tcl wrapper
fn run_tcl_script(script: &str) {
    // Parse Tcl
    // Translate to HDLSim CompileConfig + custom settings
    // Execute
}
```

Example Tcl commands your script might support:

```tcl
read_hdl top.sv
elaborate
set_optimization -effort high
compile -map_effort high
write_netlist -format verilog output.v
```

---

## 8. Custom Diagnostics

Redefine diagnostic rendering for your tool's naming:

```rust
use hdlsim::diagnostics::sema_diagnostic::SemaDiagnostic;

pub fn render_my_style(
    diag: &SemaDiagnostic,
    file_mgr: &FileMgr,
) -> String {
    // Use your company's diagnostic style
    // Leverage Span and FileMgr for accurate source locations
}
```

---

## 9. Performance Considerations

### Parallelism

HDLSim uses rayon for parallel compilation. You can control it:

```rust
let config = CompileConfig {
    parallel_threads: Some(8), // limit to 8 threads
    // ...
};
```

### Memory Management

Each compilation phase uses independent arenas. The AST arena is
freed after the pipeline. HIR/MIR/LIR pools persist:

```rust
let result = run(ctx)?;
// result.hir_pool — owns its arena
// result.mir_pool — owns its arena
// result.lir_pool — owns its arena
// All freed when result is dropped
```

### Incremental Compilation

If your tool supports incremental compilation:
- Cache file-level parse/Sema results
- Recompute only changed modules
- Re-link netlist at the top level

---

## 10. Summary

| Product | Integration Level | Customisation |
|---------|------------------|---------------|
| Custom Lint | HIR (after sema) | Add semantic checks and lint rules |
| Synthesis | LIR (netlist) | Custom LIRCellKind, technology mapping |
| Formal | MIR (CFG + SSA) | Assert/assume extraction, model checking |
| Full Suite | All levels | Full pipeline customisation |

> One-sentence summary:
>
> HDLSim gives you the complete frontend + IR; you focus on the
> synthesis / formal / lint logic, not on parsing SystemVerilog.
