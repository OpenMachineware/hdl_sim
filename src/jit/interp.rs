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

//! Interpreter
//!
//! Traverses each function in a MIR module, interpreting instructions
//! with four-state semantics one by one.
//!
//! # Usage
//!
//! **Mode 1: Convergent simulation (simulate)** — auto-parallel
//! execution of all functions until signals converge
//!
//! ```ignore
//! let mut interp = Interpreter::new(&module);
//! let stats = interp.simulate(100);
//! ```
//!
//! **Mode 2: Single-function execution (execute)** — manual
//! per-function execution (backward compatible)
//!
//! ```ignore
//! let mut interp = Interpreter::new(&module);
//! for func in &module.functions {
//!     interp.execute(func);
//! }
//! ```

use std::collections::VecDeque;
use std::sync::Arc;

use rayon::prelude::*;
use rustc_hash::FxHashMap;

use crate::base::FourStateValue;
use crate::base::SymbolId;
use crate::base::global::GlobalContext;
use crate::mir::{BlockId, MIRBlock, MIRFunction, MIRInst, MIRModule};

use super::{SignalStore, SimdBackend};

/// A system task invocation encountered while executing a function.
#[derive(Debug, Clone)]
pub struct SystemCallEvent {
    /// System task name (e.g. `"display"`, `"finish"`, `"dumpfile"`).
    pub name: String,
    /// First string-literal argument (format string / file path).
    pub fmt: Option<String>,
    /// Evaluated argument values.
    pub args: Vec<FourStateValue>,
    /// Bit width of each argument (for formatted output).
    pub widths: Vec<u32>,
}

/// Thread-local write buffer
#[derive(Debug, Clone, Default)]
pub struct LocalInterp {
    pub writes: Vec<(usize, FourStateValue)>,
    pub syscalls: Vec<SystemCallEvent>,
}

impl LocalInterp {
    #[inline]
    pub fn push_write(&mut self, signal_idx: usize, val: FourStateValue) {
        self.writes.push((signal_idx, val));
    }

    pub fn take_writes(&mut self) -> Vec<(usize, FourStateValue)> {
        std::mem::take(&mut self.writes)
    }

    pub fn take_syscalls(&mut self) -> Vec<SystemCallEvent> {
        std::mem::take(&mut self.syscalls)
    }
}

/// Simulation statistics
#[derive(Debug, Clone, Default)]
pub struct SimulationStats {
    pub iterations: usize,
}

/// Interpreter
///
/// Signal storage uses SoA layout (`SignalStore`);
/// supports both convergent simulation and per-function execution.
pub struct Interpreter<'a> {
    pub module: Option<&'a MIRModule>,
    /// SoA signal storage (public, backward-compatible)
    pub signals: SignalStore,
    /// Trace / debug flag
    pub trace: bool,
    /// Register buffer (reused)
    regs: Vec<FourStateValue>,
    /// Thread-local write buffer (reused, non-parallel mode)
    local: LocalInterp,
    /// Max time / iterations
    max_time: usize,
    /// SIMD backend used for batch signal operations
    pub simd_backend: SimdBackend,
    /// System task output lines (collected from `$display` etc.)
    syscall_output: Vec<String>,
    /// `$finish` was called
    finish: bool,
    /// Path from `$dumpfile(...)`, if any
    vcd_path: Option<String>,
    /// `$dumpvars` was called
    dump_vars: bool,
    /// Shared context for symbol-name resolution (VCD output)
    ctx: Option<Arc<GlobalContext>>,
}

impl<'a> Interpreter<'a> {
    /// [New API] Create interpreter and allocate all signals
    ///
    /// Takes a MIR module; auto-assigns signal indices.
    pub fn new(module: &'a MIRModule) -> Self {
        let mut signals = SignalStore::new();

        // scan Load/Store from all instructions to collect signals
        for func in &module.functions {
            for block in &func.blocks {
                for inst in &block.insts {
                    match inst {
                        MIRInst::Load { symbol, .. }
                        | MIRInst::Store { symbol, .. } => {
                            if signals.index_of(*symbol).is_none() {
                                signals.allocate(*symbol);
                            }
                        }
                        _ => {}
                    }
                }
            }
            // also check func.signals
            for &sym in &func.signals {
                if signals.index_of(sym).is_none() {
                    signals.allocate(sym);
                }
            }
        }

        // Apply signal initializers (e.g. `logic a = 8'h0f`) before the
        // first convergence round, matching Icarus time-0 semantics.
        for &(symbol, value) in &module.init {
            if signals.index_of(symbol).is_none() {
                signals.allocate(symbol);
            }
            signals.set(symbol, value);
        }

        Interpreter {
            module: Some(module),
            signals,
            trace: false,
            regs: Vec::new(),
            local: LocalInterp::default(),
            max_time: usize::MAX,
            simd_backend: SimdBackend::Auto,
            syscall_output: Vec::new(),
            finish: false,
            vcd_path: None,
            dump_vars: false,
            ctx: None,
        }
    }

    /// [Old API compatible] Create empty interpreter for per-function mode
    ///
    /// Signal slots are auto-allocated on first Store.
    pub fn new_empty() -> Interpreter<'static> {
        Interpreter {
            module: None,
            signals: SignalStore::new(),
            trace: false,
            regs: Vec::new(),
            local: LocalInterp::default(),
            max_time: usize::MAX,
            simd_backend: SimdBackend::Auto,
            syscall_output: Vec::new(),
            finish: false,
            vcd_path: None,
            dump_vars: false,
            ctx: None,
        }
    }

    /// Set signal initial value
    pub fn set_initial(&mut self, sym: SymbolId, val: FourStateValue) {
        // ensure signal has a slot
        if self.signals.index_of(sym).is_none() {
            self.signals.allocate(sym);
        }
        self.signals.set(sym, val);
    }

    /// Read signal value
    pub fn get_signal(&self, sym: SymbolId) -> FourStateValue {
        self.signals.get(sym)
    }

    /// Get a reference to the SoA signal store
    pub fn signal_store(&self) -> &SignalStore {
        &self.signals
    }

    /// Set max time / iteration count
    pub fn set_max_time(&mut self, time: usize) {
        self.max_time = time;
    }

    /// Attach the shared compilation context (needed to resolve symbol
    /// names for VCD output).
    pub fn set_context(&mut self, ctx: Arc<GlobalContext>) {
        self.ctx = Some(ctx);
    }

    /// Lines emitted by `$display` / `$write` system tasks.
    pub fn syscall_output(&self) -> &[String] {
        &self.syscall_output
    }

    /// Take the collected system task output (clears the buffer).
    pub fn take_syscall_output(&mut self) -> Vec<String> {
        std::mem::take(&mut self.syscall_output)
    }

    /// `$finish` was called during simulation.
    pub fn finished(&self) -> bool {
        self.finish
    }

    /// VCD dump path from `$dumpfile`, if `$dumpvars` was also called.
    pub fn vcd_dump_path(&self) -> Option<&str> {
        if self.dump_vars { self.vcd_path.as_deref() } else { None }
    }

    /// Generate VCD content for the final signal state.
    ///
    /// Requires `$dumpfile`/`$dumpvars` to have been called and a
    /// context with a symbol table to be attached. In the convergent
    /// model there is no time axis, so a single `#0` snapshot is
    /// emitted.
    pub fn vcd_content(&self) -> Option<String> {
        if !self.dump_vars {
            return None;
        }
        let ctx = self.ctx.as_ref()?;
        let module = self.module?;

        // Collect signals (SymbolId → name, deduplicated).
        let mut seen: Vec<SymbolId> = Vec::new();
        let mut signals: Vec<(String, SymbolId, u32)> = Vec::new();
        for func in &module.functions {
            for block in &func.blocks {
                for inst in &block.insts {
                    let symbol = match inst {
                        MIRInst::Load { symbol, .. }
                        | MIRInst::Store { symbol, .. } => symbol,
                        _ => continue,
                    };
                    if seen.contains(symbol) {
                        continue;
                    }
                    seen.push(*symbol);
                    if let Some(name) = ctx.symbol_name(*symbol) {
                        // Bit width is not tracked on MIR signals yet;
                        // report the full 64-bit storage width.
                        signals.push((name.to_string(), *symbol, 64));
                    }
                }
            }
        }

        let mut w = crate::vcd::VcdWriter::new();
        w.header("", "hdlsim", "1ns");
        w.scope("module", "top");
        for (name, _, width) in &signals {
            w.declare(name, *width);
        }
        w.upscope();
        w.end_definitions();

        let values: Vec<(String, String)> = signals
            .iter()
            .map(|(name, symbol, width)| {
                let v = self.signals.get(*symbol);
                (
                    name.clone(),
                    crate::vcd::to_vcd_binary(v.value, v.xz_mask, *width),
                )
            })
            .collect();
        w.dump_initial(&values);
        Some(w.into_string())
    }

    // ====================================================================
    // New API: convergent simulation
    // ====================================================================

    /// Run simulation until convergence or max iterations
    ///
    /// Each iteration:
    /// 1. Snapshot current signal state
    /// 2. Execute all functions in parallel, writing to thread-local
    ///    buffers
    /// 3. Merge writes → conflicting bits become X
    /// 4. Check for convergence
    pub fn simulate(&mut self, max_iters: usize) -> SimulationStats {
        let module = match self.module {
            Some(m) => m,
            None => return SimulationStats::default(),
        };
        // ensure all signals are allocated
        for func in &module.functions {
            for block in &func.blocks {
                for inst in &block.insts {
                    if let MIRInst::Load { symbol, .. }
                    | MIRInst::Store { symbol, .. } = inst
                    {
                        if self.signals.index_of(*symbol).is_none() {
                            self.signals.allocate(*symbol);
                        }
                    }
                }
            }
        }

        let effective_max = max_iters.min(self.max_time);
        let mut iterations = 0usize;
        let mut last_syscalls: Vec<SystemCallEvent> = Vec::new();

        for _ in 0..effective_max {
            iterations += 1;
            let snapshot = self.signals.snapshot();

            // execute all functions in parallel
            let all: Vec<(Vec<(usize, FourStateValue)>, Vec<SystemCallEvent>)> =
                module
                    .functions
                    .par_iter()
                    .filter(|f| !f.blocks.is_empty())
                    .map(|func| {
                        let mut regs = vec![
                            FourStateValue::x();
                            func.value_count as usize
                        ];
                        let mut local = LocalInterp::default();
                        Self::execute_function(
                            func,
                            &self.signals,
                            &mut regs,
                            &mut local,
                        );
                        (local.take_writes(), local.take_syscalls())
                    })
                    .collect();

            // merge writes with multi-driver conflict detection: when two
            // functions drive the same signal, disagreeing bits become X.
            let mut merged: FxHashMap<usize, Vec<FourStateValue>> =
                FxHashMap::default();
            let mut round_syscalls: Vec<SystemCallEvent> = Vec::new();
            for (writes, syscalls) in all {
                round_syscalls.extend(syscalls);
                for (idx, val) in writes {
                    merged.entry(idx).or_default().push(val);
                }
            }
            for (idx, vals) in merged {
                let mut v = vals[0];
                for other in vals.iter().skip(1) {
                    v = v.conflict_with(other);
                }
                self.signals.set_idx(idx, v.value, v.xz_mask);
            }
            // $finish/$stop request the simulation to end; we still let the
            // design settle so $display in the final round reads settled
            // values (Icarus reports values after time-0 updates settle).
            if round_syscalls.iter().any(|e| {
                matches!(e.name.trim_start_matches('$'), "finish" | "stop")
            }) {
                self.finish = true;
            }
            last_syscalls = round_syscalls;

            // convergence check
            if self.signals.values_slice() == snapshot.values.as_slice()
                && self.signals.xz_masks_slice() == snapshot.xz_masks.as_slice()
            {
                break;
            }
        }

        // Emit system task output from the final (converged) round, so
        // `$display` sees settled signal values.
        self.emit_syscalls(&last_syscalls);

        SimulationStats { iterations }
    }

    // ====================================================================
    // Old API compatible: single-function execution
    // ====================================================================

    /// Execute a single MIRFunction (backward-compatible)
    ///
    /// Writes directly to signals; no snapshot or conflict detection.
    pub fn execute(&mut self, func: &MIRFunction) {
        if func.blocks.is_empty() {
            return;
        }

        // ensure register capacity
        let vc = func.value_count as usize;
        if self.regs.len() < vc {
            self.regs.resize(vc, FourStateValue::x());
        } else {
            self.regs.fill(FourStateValue::x());
        }

        // pre-scan all signals from instructions and allocate slots
        for block in &func.blocks {
            for inst in &block.insts {
                match inst {
                    MIRInst::Load { symbol, .. }
                    | MIRInst::Store { symbol, .. } => {
                        if self.signals.index_of(*symbol).is_none() {
                            self.signals.allocate(*symbol);
                        }
                    }
                    _ => {}
                }
            }
        }

        // also check func.signals (if the builder has populated it)
        for &sym in &func.signals {
            if self.signals.index_of(sym).is_none() {
                self.signals.allocate(sym);
            }
        }

        self.local = LocalInterp::default();

        // use temp variable to avoid borrow conflicts
        {
            let signals_ref = &self.signals;
            Self::execute_function(
                func,
                signals_ref,
                &mut self.regs,
                &mut self.local,
            );
        }

        // apply writes
        let writes = self.local.take_writes();
        for (idx, val) in writes {
            self.signals.set_idx(idx, val.value, val.xz_mask);
        }

        // handle system tasks
        let syscalls = self.local.take_syscalls();
        self.emit_syscalls(&syscalls);
    }

    // ====================================================================
    // System tasks ($display / $finish / $dumpfile / ...)
    // ====================================================================

    /// Dispatch collected system task events.
    fn emit_syscalls(&mut self, events: &[SystemCallEvent]) {
        for ev in events {
            // Task names are stored with the leading `$` (e.g. "$display").
            let name = ev.name.trim_start_matches('$');
            match name {
                "display" | "strobe" | "monitor" | "info" | "error"
                | "warning" => {
                    // $display appends a newline (unless the format ends
                    // with one); $write does not.
                    let line = super::format_display(
                        ev.fmt.as_deref(),
                        &ev.args,
                        &ev.widths,
                    );
                    self.syscall_output.push(line + "\n");
                }
                "write" => {
                    let line = super::format_display(
                        ev.fmt.as_deref(),
                        &ev.args,
                        &ev.widths,
                    );
                    self.syscall_output.push(line);
                }
                "finish" | "stop" => {
                    self.finish = true;
                    // Emit Icarus-compatible $finish message.
                    self.syscall_output
                        .push("$finish called at 0 (1s)\n".to_string());
                }
                "dumpfile" => {
                    if let Some(path) = &ev.fmt {
                        self.vcd_path = Some(path.clone());
                    }
                }
                "dumpvars" => {
                    self.dump_vars = true;
                }
                _ => {}
            }
        }
    }

    // ====================================================================
    // Internal static methods
    // ====================================================================

    fn execute_function(
        func: &MIRFunction,
        signals: &SignalStore,
        regs: &mut Vec<FourStateValue>,
        local: &mut LocalInterp,
    ) {
        let mut queue = VecDeque::new();
        let mut visited = vec![false; func.blocks.len()];
        queue.push_back(func.entry);

        while let Some(block_id) = queue.pop_front() {
            let bidx = block_id.0 as usize;
            if bidx >= visited.len() || visited[bidx] {
                continue;
            }
            visited[bidx] = true;

            let block = &func.blocks[bidx];
            Self::execute_block(block, signals, regs, local, &mut queue);
        }
    }

    #[allow(clippy::too_many_lines)]
    fn execute_block(
        block: &MIRBlock,
        signals: &SignalStore,
        regs: &mut Vec<FourStateValue>,
        local: &mut LocalInterp,
        queue: &mut VecDeque<BlockId>,
    ) {
        for inst in &block.insts {
            match inst {
                MIRInst::Const { dest, value, .. } => {
                    regs[dest.0 as usize] = *value;
                }
                MIRInst::Copy { dest, src } => {
                    regs[dest.0 as usize] = regs[src.0 as usize];
                }
                MIRInst::BinaryOp { dest, op, lhs, rhs, .. } => {
                    let lv = regs[lhs.0 as usize];
                    let rv = regs[rhs.0 as usize];
                    regs[dest.0 as usize] =
                        crate::mir::inst::eval_binary_fourstate(*op, lv, rv);
                }
                MIRInst::UnaryOp { dest, op, src, .. } => {
                    let sv = regs[src.0 as usize];
                    regs[dest.0 as usize] =
                        crate::mir::inst::eval_unary_fourstate(*op, sv);
                }
                MIRInst::Conditional {
                    dest,
                    cond,
                    true_val,
                    false_val,
                    ..
                } => {
                    let cv = regs[cond.0 as usize];
                    let tv = regs[true_val.0 as usize];
                    let fv = regs[false_val.0 as usize];
                    regs[dest.0 as usize] = mux_fourstate(cv, tv, fv);
                }
                MIRInst::Slice { dest, src, hi, lo, .. } => {
                    let sv = regs[src.0 as usize];
                    let hv = regs[hi.0 as usize].value;
                    let lv = regs[lo.0 as usize].value;
                    regs[dest.0 as usize] =
                        crate::mir::inst::eval_slice(sv, hv, lv);
                }
                MIRInst::Concatenate { dest, operands, widths, .. } => {
                    let ops: Vec<_> =
                        operands.iter().map(|o| regs[o.0 as usize]).collect();
                    regs[dest.0 as usize] =
                        crate::mir::inst::eval_concatenate(&ops, widths);
                }
                MIRInst::Replicate { dest, count, operand, ty } => {
                    let cnt = regs[count.0 as usize].value;
                    let opv = regs[operand.0 as usize];
                    let rw = (ty.0 & 0xFF) as u32;
                    regs[dest.0 as usize] =
                        crate::mir::inst::eval_replicate(cnt, opv, rw);
                }
                MIRInst::Cast { dest, src, from_ty, to_ty } => {
                    let sv = regs[src.0 as usize];
                    let fw = (from_ty.0 & 0xFF) as u32;
                    let tw = (to_ty.0 & 0xFF) as u32;
                    regs[dest.0 as usize] =
                        crate::mir::inst::eval_cast(sv, fw, tw, false);
                }
                MIRInst::Load { dest, symbol, .. } => {
                    regs[dest.0 as usize] = signals.get(*symbol);
                }
                MIRInst::Store { dest, symbol, .. } => {
                    let val = regs[dest.0 as usize];
                    if let Some(&idx) = signals.index_of(*symbol).as_ref() {
                        local.push_write(idx, val);
                    }
                }
                MIRInst::Call { dest, .. } => {
                    // User-function calls are not yet supported: result is X.
                    regs[dest.0 as usize] = FourStateValue::x();
                }
                MIRInst::SystemCall {
                    dest, name, fmt, args, widths, ..
                } => {
                    // Record the invocation for the host to dispatch.
                    let vals: Vec<FourStateValue> =
                        args.iter().map(|a| regs[a.0 as usize]).collect();
                    local.syscalls.push(SystemCallEvent {
                        name: name.clone(),
                        fmt: fmt.clone(),
                        args: vals,
                        widths: widths.clone(),
                    });
                    // `$time` / `$stime` return the current time (0 in the
                    // convergent model); everything else returns X.
                    if name == "time" || name == "stime" {
                        regs[dest.0 as usize] = FourStateValue::from_u64(0);
                    } else {
                        regs[dest.0 as usize] = FourStateValue::x();
                    }
                }
                MIRInst::Phi { .. } => {}

                // ---- Control flow ----
                MIRInst::Jump { target } => {
                    queue.push_back(*target);
                }
                MIRInst::Branch { cond, true_block, false_block } => {
                    let cv = regs[cond.0 as usize];
                    // is_false: known and value == 0
                    if cv.xz_mask == 0 && cv.value == 0 {
                        queue.push_back(*false_block);
                    } else {
                        queue.push_back(*true_block);
                        if cv.xz_mask != 0 {
                            queue.push_back(*false_block);
                        }
                    }
                }
                MIRInst::Switch { expr, cases, default } => {
                    let ev = regs[expr.0 as usize];
                    let mut matched = false;
                    for (val, block) in cases {
                        if regs[val.0 as usize] == ev {
                            queue.push_back(*block);
                            matched = true;
                            break;
                        }
                    }
                    if !matched {
                        if let Some(d) = default {
                            queue.push_back(*d);
                        }
                    }
                }
                MIRInst::Return => return,
                MIRInst::Fork { branches, .. } => {
                    for b in branches {
                        queue.push_back(*b);
                    }
                }
                MIRInst::Join { next_block } => {
                    queue.push_back(*next_block);
                }
                MIRInst::EventControl { target, .. }
                | MIRInst::Delay { target, .. }
                | MIRInst::Wait { target, .. } => {
                    queue.push_back(*target);
                }
                MIRInst::Block => {}
            }
        }
    }
}

/// MUX: result = cond ? a : b (4-state propagation)
#[inline]
fn mux_fourstate(
    cond: FourStateValue,
    a: FourStateValue,
    b: FourStateValue,
) -> FourStateValue {
    let c_known = !cond.xz_mask;
    let c_ones = cond.value & c_known;
    let c_zeros = c_known ^ c_ones;

    let rv = (c_ones & a.value) | (c_zeros & b.value);
    let rx = cond.xz_mask | (c_ones & a.xz_mask) | (c_zeros & b.xz_mask);

    FourStateValue { value: rv, xz_mask: rx }
}
