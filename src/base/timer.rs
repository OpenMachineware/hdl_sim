//! 性能计时
//!
//! 按阶段记录耗时，用于评估优化收益。通过 `--timing` 命令行参数开启。
//!
//! # 使用方式
//! ```ignore
//! timing::init();
//! {
//!     let _t = timing::span("compile");
//!     // ... 执行被计时的代码 ...
//! }
//! timing::report();  // 打印报告并重置
//! ```
//!
//! 当 `init()` 未被调用时，`span()` 返回零开销 SpanGuard（不调用 Instant::now()）。

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

// ============================================================
// 全局状态
// ============================================================

static ENABLED: AtomicBool = AtomicBool::new(false);
static RECORDS: Mutex<BTreeMap<&'static str, Duration>> =
    Mutex::new(BTreeMap::new());

// ============================================================
// 公开 API
// ============================================================

/// 开启计时。
pub fn init() {
    ENABLED.store(true, Ordering::Release);
}

/// 创建一个计时段。
///
/// 计时未开启时，返回零开销 SpanGuard（不调用 Instant::now()）。
/// 计时开启时，SpanGuard 在 drop 时自动记录从创建到 drop 的耗时。
#[inline]
pub fn span(label: &'static str) -> SpanGuard {
    if ENABLED.load(Ordering::Relaxed) {
        SpanGuard { label: Some(label), start: Some(Instant::now()) }
    } else {
        SpanGuard { label: None, start: None }
    }
}

/// 计时段 RAII guard。
///
/// 当计时开启时，drop 自动将耗时累加到对应 label。
/// 当计时未开启时，drop 是 no-op。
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

/// 打印计时报告并重置。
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
// 测试
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn test_disabled_no_call() {
        // 未 init 时，span 不应记录任何内容
        {
            let _t = span("disabled_test");
            thread::sleep(Duration::from_micros(100));
        }
        // report 不应 panic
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
