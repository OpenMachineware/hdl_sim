// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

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

use rayon::prelude::*;

use crate::base::FourStateValue;
use crate::base::SymbolId;
use crate::mir::{BlockId, MIRBlock, MIRFunction, MIRInst, MIRModule};

use super::{SignalStore, SimdBackend};

/// Thread-local write buffer
#[derive(Debug, Clone, Default)]
pub struct LocalInterp {
    pub writes: Vec<(usize, FourStateValue)>,
}

impl LocalInterp {
    #[inline]
    pub fn push_write(&mut self, signal_idx: usize, val: FourStateValue) {
        self.writes.push((signal_idx, val));
    }

    pub fn take_writes(&mut self) -> Vec<(usize, FourStateValue)> {
        std::mem::take(&mut self.writes)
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

        Interpreter {
            module: Some(module),
            signals,
            trace: false,
            regs: Vec::new(),
            local: LocalInterp::default(),
            max_time: usize::MAX,
            simd_backend: SimdBackend::Auto,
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

        for _ in 0..effective_max {
            iterations += 1;
            let snapshot = self.signals.snapshot();

            // execute all functions in parallel
            let all_writes: Vec<Vec<(usize, FourStateValue)>> = module
                .functions
                .par_iter()
                .filter(|f| !f.blocks.is_empty())
                .map(|func| {
                    let mut regs =
                        vec![FourStateValue::x(); func.value_count as usize];
                    let mut local = LocalInterp::default();
                    Self::execute_function(
                        func,
                        &self.signals,
                        &mut regs,
                        &mut local,
                    );
                    local.take_writes()
                })
                .collect();

            // merge writes
            for writes in all_writes {
                for (idx, val) in writes {
                    self.signals.set_idx(idx, val.value, val.xz_mask);
                }
            }

            // merge conflicts
            snapshot.merge_into(&mut self.signals, self.simd_backend);

            // convergence check
            if self.signals.values_slice() == snapshot.values.as_slice()
                && self.signals.xz_masks_slice() == snapshot.xz_masks.as_slice()
            {
                break;
            }
        }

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
                MIRInst::Replicate { dest, count, operand, .. } => {
                    let cnt = regs[count.0 as usize].value;
                    let opv = regs[operand.0 as usize];
                    regs[dest.0 as usize] =
                        crate::mir::inst::eval_replicate(cnt, opv);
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
                MIRInst::Call { dest, .. }
                | MIRInst::SystemCall { dest, .. } => {
                    regs[dest.0 as usize] = FourStateValue::x();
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
