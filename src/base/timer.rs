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

//! Performance timing
//!
//! Records elapsed time per phase, for evaluating optimization impact.
//! Enabled via `--timing` command-line flag.
//!
//! # Usage
//! ```ignore
//! timing::init();
//! {
//!     let _t = timing::span("compile");
//!     // ... code being timed ...
//! }
//! timing::report();  // print report and reset
//! ```
//!
//! When `init()` has not been called, `span()` returns a zero-overhead
//! SpanGuard (no `Instant::now()` call).

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

// ============================================================
// Global state
// ============================================================

static ENABLED: AtomicBool = AtomicBool::new(false);
static RECORDS: Mutex<BTreeMap<&'static str, Duration>> =
    Mutex::new(BTreeMap::new());

// ============================================================
// Public API
// ============================================================

/// Enable timing.
pub fn init() {
    ENABLED.store(true, Ordering::Release);
}

/// Create a timing span.
///
/// When timing is disabled, returns a zero-overhead SpanGuard
/// (no `Instant::now()` call).
/// When timing is enabled, the SpanGuard auto-records the elapsed
/// time from creation to drop.
#[inline]
pub fn span(label: &'static str) -> SpanGuard {
    if ENABLED.load(Ordering::Relaxed) {
        SpanGuard { label: Some(label), start: Some(Instant::now()) }
    } else {
        SpanGuard { label: None, start: None }
    }
}

/// Timing span RAII guard.
///
/// When timing is enabled, drop automatically accumulates the
/// elapsed time under the corresponding label.
/// When timing is disabled, drop is a no-op.
pub struct SpanGuard {
    label: Option<&'static str>,
    start: Option<Instant>,
}

impl Drop for SpanGuard {
    fn drop(&mut self) {
        let Some(label) = self.label else {
            return;
        };
        let dur = self.start.unwrap().elapsed();
        if let Ok(mut guard) = RECORDS.lock() {
            *guard.entry(label).or_insert(Duration::ZERO) += dur;
        }
    }
}

/// Print the timing report and reset.
pub fn report() {
    ENABLED.store(false, Ordering::Release);

    let records = {
        let mut guard = RECORDS.lock().unwrap();
        std::mem::take(&mut *guard)
    };

    if records.is_empty() {
        return;
    }

    let mut entries: Vec<_> = records.into_iter().collect();
    entries.sort_by_key(|(_, d)| std::cmp::Reverse(*d));

    let total: Duration = entries.iter().map(|(_, d)| *d).sum();
    let total_ms = total.as_secs_f64() * 1000.0;

    let mut out = String::new();
    out.push_str("\n┌─ Timing Report ───────────────────────────────────┐\n");
    for (label, dur) in &entries {
        let ms = dur.as_secs_f64() * 1000.0;
        let pct = dur.as_secs_f64() / total.as_secs_f64() * 100.0;
        out.push_str(&format!(
            "│ {:<30} {:>10.2}ms  {:>5.1}% │\n",
            *label, ms, pct,
        ));
    }
    out.push_str("├─────────────────────────────────────────────────────┤\n");
    out.push_str(
        &format!("│ {:<30} {:>10.2}ms        │\n", "total", total_ms,),
    );
    out.push_str("└─────────────────────────────────────────────────────┘\n");
    eprint!("{}", out);
}

// ============================================================
// Tests
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn test_disabled_no_call() {
        // when not initialized, span should record nothing
        {
            let _t = span("disabled_test");
            thread::sleep(Duration::from_micros(100));
        }
        // report should not panic
        report();
    }

    #[test]
    fn test_enabled_records() {
        init();
        {
            let _t = span("test_phase");
            thread::sleep(Duration::from_millis(5));
        }
        let records = RECORDS.lock().unwrap();
        assert!(records.contains_key("test_phase"));
        assert!(records["test_phase"] >= Duration::from_millis(5));
    }
}
