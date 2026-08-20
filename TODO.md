# TODO

[![Chinese Docs](https://img.shields.io/badge/Chinese_Docs-Click_here-blue?style=for-the-badge)](./TODO_zh.md)

## ModelSim Compatibility

Simulation semantics targeting ModelSim / QuestaSim as reference.
Gradually align behavioural differences.

### Event Scheduling

- [ ] Complete SystemVerilog stratified event queue (active / inactive /
  NBA / observed / reactive / postponed)
- [ ] Align `$strobe` and `$monitor` trigger timing
- [ ] Support intra-assignment delay in the NBA region
- [ ] Verify `#0` delay behaviour in the inactive region
- [ ] Align fork-join per-branch scheduling within the same time slot

### Timing Control

- [ ] Complete `wait` edge-sensitive and level-sensitive semantics
- [ ] Support `wait_order` full semantics and timeout detection
- [ ] Align multi-edge event control `@(posedge a or negedge b)`
- [ ] Complete `repeat (n) @(event)` repeated event control

### System Tasks and Functions

- [ ] Implement format support for `$display` / `$write` / `$strobe` /
  `$monitor`
- [ ] Support `$time` / `$realtime` / `$stime` time queries
- [ ] Support `$random` / `$urandom` random number generation
- [ ] Support `$readmemb` / `$readmemh` memory initialisation
- [ ] Support `$fopen` / `$fclose` / `$fdisplay` file I/O
- [ ] Support `$finish` / `$stop` with exit code propagation
- [ ] Support `$test$plusargs` / `$value$plusargs` command-line args

### Data Types and Operations

- [ ] Complete four-state logic (0 / 1 / X / Z) propagation in all
  operations
- [ ] Align default X-optimism and X-pessimism policies
- [ ] Complete part-select and bit-select out-of-bounds behaviour
- [ ] Support dynamic arrays and queues (basic operations only for now)
- [ ] Complete string comparison and concatenation

### Process Control

- [ ] Complete `disable fork` semantics (terminate all children of
  current fork)
- [ ] Support `disable` with named block targeting
- [ ] Complete `fork-join_any` and `fork-join_none` implementation
- [ ] Verify `forever` loop behaviour at simulation end

### Hierarchical References and Configuration

- [ ] Support cross-module hierarchical references (`top.sub.signal`)
- [ ] Support full `generate` block semantics (for / if / case generate)
- [ ] Complete `defparam` and parameter overriding

### VCD / Waveform Output

- [x] Implement VCD (Value Change Dump) file output (JIT interpreter + C++ codegen)
- [x] Support `$dumpvars` / `$dumpfile` (JIT interpreter + C++ codegen)
- [ ] Support `$dumpon` / `$dumpoff` time-gated waveform capture
- [ ] Support FST format output (compressed waveforms)

---

## Language Coverage

### Synthesizable Subset

- [ ] Complete `casex` / `casez` full semantics
- [ ] Support `unique case` / `priority case` / `unique if` violation
  checks
- [ ] Support interface and modport basic usage
- [ ] Support package and import full semantics
- [ ] Support enum / struct / union synthesis mapping
- [ ] Support multi-dimensional arrays and array ports

### Synthesis Checks (Enhanced)

- [ ] Detect non-blocking assignments in combinational blocks in
  synthesis mode
- [ ] Infer and check complete case coverage in synthesis mode
- [ ] Check multi-driver and bus conflicts in synthesis mode

---

## Debugger

HDLSim retains full source-level IR information (span → AST → HIR →
MIR), making it naturally suited for a high-level source-level
debugger.

- [ ] Design debugger architecture: MIR-based interpreted execution +
  breakpoint injection
- [ ] Source-level breakpoints (by file and line number)
- [ ] Single-step execution (step over / step into / step out)
- [ ] Variable inspection (`print` / `display` signals and variables
  in current scope)
- [ ] Call stack trace (across modules / functions / tasks)
- [ ] Conditional breakpoints (condition expressions evaluated by JIT
  interpreter)
- [ ] Watchpoints (pause when a signal value changes)
- [ ] Time-based breakpoints (pause at a specified simulation time)
- [ ] Interactive terminal interface (REPL), similar to GDB
- [ ] DAP (Debug Adapter Protocol) support for VS Code / editors
- [ ] Auto-enter debugger on `$stop` / `$finish`

---

## Optimisation and Performance

- [ ] Implement loop unrolling at MIR level
- [ ] Implement function inlining pass
- [ ] Implement bit-level optimisation (bit-slice merge and split)
- [ ] Improve GVN (global value numbering) cross-block propagation
- [ ] Support LICM invariant hoisting to loop pre-header
- [ ] Implement netlist-level resource sharing

---

## Netlist and Backend

- [ ] Complete RTLIL output cell type mapping (`$dlatch`,
  `$dlatchsr`, etc.)
- [ ] Complete FIRRTL type system alignment
- [ ] Support Verilog netlist writeback (netlist → .v)
- [ ] Support BLIF netlist format output
- [ ] Complete C++ codegen timing control structures (wait / event
  control)

---

## Developer Experience

- [ ] Support incremental compilation (file-level caching)
- [ ] Improve diagnostic source location references (multi-file
  scenarios)
- [ ] Support JSON-format diagnostic output (for IDE integration)
- [ ] Improve documentation with module usage examples
- [ ] Add more integration test cases (especially corner cases)
- [ ] CI/CD pipeline configuration (GitHub Actions)

---

## Platform Support

The author uses macOS (Apple Silicon) only. Linux / Windows items
are left for community contributions.

- [ ] macOS ARM64 (Apple Silicon) NEON compatibility verification and
  performance tuning
- [ ] Linux x86_64 compilation and testing
- [ ] Linux ARM64 SIMD (NEON) path verification
- [ ] Windows (MSVC) compilation and testing
- [ ] Provide macOS prebuilt binary releases (Homebrew / standalone dmg)
