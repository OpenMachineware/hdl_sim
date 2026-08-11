# HDLSim FPGA Vendor Integration Guide

> How to use HDLSim as the synthesis frontend for your FPGA toolchain

---

## Overview

HDLSim provides a complete SystemVerilog frontend and produces
LIR (Low-level Intermediate Representation) as a
technology-independent netlist. FPGA tool vendors can map LIR
primitives to their device-specific primitives to build a
customised synthesis flow.

This document assumes you are an FPGA software vendor (e.g.
Xilinx, Intel, Gowin, Efinix, Lattice) and want to integrate
HDLSim as the HDL frontend.

---

## 1. Architecture

```
SystemVerilog Source
        │
        ▼
   HDLSim Frontend
   ┌──────────────┐
   │ lex + parser  │
   │     sema      │
   │  HIR → MIR    │
   │     LIR       │ ← technology-independent netlist
   └──────┬─────────┘
          │
          ▼
   Your FPGA Mapper
   ┌──────────────┐
   │ LIR → DSP48   │
   │ LIR → BRAM    │
   │ LIR → LUT     │
   │ LIR → FF      │
   │ LIR → Carry   │
   └──────┬─────────┘
          │
          ▼
   Place & Route
```

---

## 2. Quick Start

### Add Dependency

```toml
[dependencies]
hdlsim = { path = "/path/to/hdlsim" }
```

### Minimum Pipeline

```rust
use hdlsim::driver::{CompileConfig, CompileCtx, OptLevel, run};

fn synthesize_to_fpga(
    source: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let config = CompileConfig {
        input_path: source.into(),
        opt_level: OptLevel::O2,
        simd_backend: Default::default(),
        parallel_threads: None,
        synthesis_mode: true, // required for netlist output
    };

    let ctx = CompileCtx::with_config(config);
    let result = run(ctx)?;

    // Map LIR cells to your FPGA primitives
    map_lir_to_fpga(&result.lir_pool)?;

    Ok(())
}
```

---

## 3. LIR Cell → FPGA Primitive Mapping

LIR produces technology-independent cells. Your mapper needs to
convert these to your FPGA's native primitives.

### Combinational Logic

| LIR Cell | Xilinx | Intel (Altera) | Gowin | Generic FPGA |
|----------|--------|----------------|-------|-------------|
| `And` | LUT | LUT | LUT | LUT |
| `Or` | LUT | LUT | LUT | LUT |
| `Xor` | LUT | LUT | LUT | LUT |
| `Nand` | LUT | LUT | LUT | LUT |
| `Nor` | LUT | LUT | LUT | LUT |
| `Xnor` | LUT | LUT | LUT | LUT |
| `Not` | LUT | LUT | LUT | LUT |
| `Mux` | LUT / F7MUX / F8MUX | LUT | LUT / MUX2 | LUT |

### Arithmetic

| LIR Cell | Xilinx | Intel | Gowin | Generic |
|----------|--------|-------|-------|---------|
| `Add` | CARRY4 + LUT | CARRY + LUT | ALU | Carry chain |
| `Sub` | CARRY4 + LUT | CARRY + LUT | ALU | Carry chain |
| `Mul` | DSP48 | DSP | MULT | DSP |
| `Eq` / `Neq` | LUT + CARRY | LUT + CARRY | LUT | LUT |
| `Lt` / `Gt` / `Le` / `Ge` | LUT + CARRY | LUT + CARRY | LUT | LUT |
| `PAdd` / `PSub` (pipelined) | DSP48 | DSP | MULT | DSP |

### Sequential Elements

| LIR Cell | Xilinx | Intel | Gowin | Generic |
|----------|--------|-------|-------|---------|
| `Dff` | FDRE / FDSE | DFFE | DFF | FF |
| `Dffs` (sync reset) | FDRE | DFFE | DFF | FF + sync reset |
| `Dffa` (async reset) | FDCE | DFF | DFFP | FF + async reset |
| `Adff` | FDCE / FDPE | DFF | DFFP | FF + async reset |
| `Sdff` | FDRE | DFFE | DFF | FF + sync reset |
| `Sdffce` (clock enable) | FDRE_1 | DFFEAS | DFFCE | FF + CE + reset |
| `Dlatch` | LDCE | LAT | DL | Latch |
| `Dlatchsr` (SR latch) | LDCPE | LAT | - | SR Latch |

### Memory

| LIR Cell | Xilinx | Intel | Gowin | Generic |
|----------|--------|-------|-------|---------|
| `Ram` | BRAM / URAM | M9K / M20K | BSRAM | Block RAM |
| `Rom` | BRAM (ROM mode) | M9K (ROM) | BSRAM (ROM) | Block ROM |

### Special Primitives

| LIR Cell | Xilinx | Intel | Gowin | Generic |
|----------|--------|-------|-------|---------|
| `Buf` | BUFG | GLOBAL | - | Clock buffer |
| `BufIf` | BUFGCE | GLOBAL | - | Gated clock buffer |
| `Tristate` | IOBUF | IOE | IOBUF | IO buffer |
| `Const` | VCC / GND | VCC / GND | VCC / GND | Constant |

---

## 4. Example: Mapping a Module

### Input: technology-independent netlist

```
module: counter
  ports: clk(input), rst(input), count(output [7:0])

  cells:
    add_0: Add(8)          # counter + 1
    dff_0: Dff(8)          # register
    const_0: Const(8, 1)   # constant 1
    const_0: Const(8, 0)   # constant 0
```

### Output: FPGA-mapped

```
module: counter (Xilinx 7-Series)
  ports: clk(input), rst(input), count(output [7:0])

  cells:
    carry_0: CARRY4        # 4-bit carry chain (lower)
    carry_1: CARRY4        # 4-bit carry chain (upper)
    dff_0: FDRE × 8        # 8 D-flip-flops with sync reset
    lut_0: LUT6_2 × 2      # logic for carry-in
    vcc: VCC
    gnd: GND

  nets:
    clk → dff_0[0..7].C
    rst → dff_0[0..7].R
    dff_0[0..7].Q → count
    dff_0[0..7].Q → lut_0[0..1].I0..I5
    carry_0.CO → carry_1.CI
    carry_1.CO → [MSB logic]
```

---

## 5. Extending LIRCellKind

If your FPGA has a primitive not yet in LIRCellKind, you can
extend it:

```rust
use hdlsim::lir::LIRCellKind;

// Suggested new cell kinds for FPGA-specific primitives:
//
// - Dsp48      : Xilinx DSP48 block
// - DspMult    : Intel DSP block
// - Bram       : generic block RAM
// - BramRd     : block RAM read port
// - BramWr     : block RAM write port
// - Serdes     : serialiser / deserialiser
// - Pll        : PLL / MMCM
// - Gtx        : high-speed transceiver
// - IOBuf      : IO buffer with direction control
// - Dci        : digitally controlled impedance
// - Xadc       : Xilinx ADC
// - Bscan      : boundary scan
```

---

## 6. Integration into Your Toolchain

### CLI Wrapper

```rust
fn main() {
    let matches = clap::Command::new("myfpga-syn")
        .arg(Arg::new("source").required(true))
        .arg(Arg::new("device").long("device").required(true))
        .get_matches();

    let source = matches.get_one::<String>("source").unwrap();
    let device = matches.get_one::<String>("device").unwrap();

    // 1. HDLSim frontend
    let lir = compile_with_hdlsim(source);

    // 2. Your technology mapper
    let tech = load_device_library(device);
    let mapped = map_lir_to_technology(&lir, &tech);

    // 3. Output for place & route
    write_netlist(&mapped, "output.edf");
}
```

### As a Library

```rust
pub struct MyFpgaSynthesizer {
    device: DeviceInfo,
    constraints: Vec<Constraint>,
}

impl MyFpgaSynthesizer {
    pub fn synthesize(
        &self,
        sv_file: &str,
    ) -> Result<MappedNetlist, SynthError> {
        // HDLSim does the heavy lifting
        let lir = hdlsim_compile(sv_file)?;

        // Your FPGA magic
        self.map_to_device(&lir)
    }
}
```

### Integration with Place & Route

Typical flow:

1. HDLSim → LIR (this crate)
2. LIR → Technology-mapped netlist (your code)
3. Technology netlist → P&R (your existing tool)
4. P&R → Bitstream (your existing tool)

---

## 7. Optimisation Opportunities

### Resource Sharing

HDLSim's MIR-level optimisations (CSE, GVN) already reduce
redundancy. You can add FPGA-specific passes:

```rust
pub fn dsp_inference(pool: &mut LIRPool) {
    // Pattern-match Mul + Add chains → DSP48
    // (a * b) + c → one DSP48 slice
}

pub fn bram_inference(pool: &mut LIRPool) {
    // Detect RAM-like patterns in netlist
    // Large arrays with address-based access → BRAM
}
```

### Pipeline Retiming

The LIR already supports pipelined cells (`PAdd`, `PMux`, etc.).
Your mapper can reposition pipeline registers across
combinational logic to improve frequency.

---

## 8. What You Get For Free

- SystemVerilog parsing (IEEE 1800-2017 synthesizable subset)
- `define` / `ifdef` / `include` preprocessing
- `generate` block expansion
- Parameter / localparam handling
- Type inference, constant evaluation
- Multi-level optimisation (CSE, GVN, LICM, DCE)
- SSA-based analysis (for your own optimisations)
- Source-level error reporting with precise spans

---

## 9. What You Need to Build

- Device-specific cell library (`DSP48`, `CARRY4`, `BRAM`, etc.)
- Technology mapper (LIR cell → your FPGA cell)
- Architecture-specific constraints (timing, placement, IO)
- Place & route (or interface to existing P&R tools)
- Bitstream generation

---

## 10. Summary

| Layer | Provided by | What |
|-------|-------------|------|
| Frontend | **HDLSim** | Parse, elaborate, optimise |
| IR | **HDLSim** | Technology-independent LIR netlist |
| Mapper | **You** | LIR → FPGA primitives |
| P&R | **You** | Place, route, timing |
| Bitstream | **You** | Device programming |

> One-sentence summary:
>
> HDLSim handles all the HDL complexity; you only need to map a
> fixed set of generic cells to your FPGA primitives.
