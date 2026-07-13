//! 计时器 - 性能测量

use std::collections::HashMap;
use std::time::{Duration, Instant};

// ============================================================================
// Timer
// ============================================================================

pub struct Timer {
    start: Instant,
    label: String,
    parent: Option<String>,
}

impl Timer {
    pub fn new(label: impl Into<String>) -> Self {
        Timer {
            start: Instant::now(),
            label: label.into(),
            parent: None,
        }
    }

    pub fn with_parent(mut self, parent: impl Into<String>) -> Self {
        self.parent = Some(parent.into());
        self
    }

    pub fn elapsed(&self) -> Duration {
        self.start.elapsed()
    }

    pub fn elapsed_ms(&self) -> f64 {
        self.elapsed().as_secs_f64() * 1000.0
    }

    pub fn elapsed_us(&self) -> f64 {
        self.elapsed().as_secs_f64() * 1_000_000.0
    }

    pub fn elapsed_ns(&self) -> u128 {
        self.elapsed().as_nanos()
    }
}

impl Drop for Timer {
    fn drop(&mut self) {
        let ms = self.elapsed_ms();
        let label = &self.label;
        let parent = self.parent.as_ref()
            .map(|p| format!(" [{}]", p))
            .unwrap_or_default();
        println!("⏱️  {}{}: {:.2}ms", label, parent, ms);
    }
}

// ============================================================================
// TimerGuard - 手动控制的计时器
// ============================================================================

pub struct TimerGuard {
    start: Instant,
    label: String,
    stopped: bool,
}

impl TimerGuard {
    pub fn new(label: impl Into<String>) -> Self {
        TimerGuard {
            start: Instant::now(),
            label: label.into(),
            stopped: false,
        }
    }

    pub fn stop(&mut self) -> Duration {
        let elapsed = self.start.elapsed();
        self.stopped = true;
        elapsed
    }

    pub fn elapsed(&self) -> Duration {
        self.start.elapsed()
    }

    pub fn elapsed_ms(&self) -> f64 {
        self.elapsed().as_secs_f64() * 1000.0
    }

    pub fn report(&self) -> String {
        format!("{}: {:.2}ms", self.label, self.elapsed_ms())
    }
}

impl Drop for TimerGuard {
    fn drop(&mut self) {
        if !self.stopped {
            let ms = self.elapsed_ms();
            eprintln!("⏱️  {}: {:.2}ms", self.label, ms);
        }
    }
}

// ============================================================================
// GlobalTimer - 全局计时器
// ============================================================================

pub struct GlobalTimer {
    timers: HashMap<String, Duration>,
    current: HashMap<String, Instant>,
}

impl GlobalTimer {
    pub fn new() -> Self {
        GlobalTimer {
            timers: HashMap::new(),
            current: HashMap::new(),
        }
    }

    pub fn start(&mut self, label: impl Into<String>) {
        let label = label.into();
        self.current.insert(label.clone(), Instant::now());
    }

    pub fn stop(&mut self, label: impl Into<String>) -> Duration {
        let label = label.into();
        if let Some(start) = self.current.remove(&label) {
            let elapsed = start.elapsed();
            *self.timers.entry(label).or_insert(Duration::ZERO) += elapsed;
            elapsed
        } else {
            Duration::ZERO
        }
    }

    pub fn get(&self, label: &str) -> Option<Duration> {
        self.timers.get(label).copied()
    }

    pub fn get_ms(&self, label: &str) -> Option<f64> {
        self.get(label).map(|d| d.as_secs_f64() * 1000.0)
    }

    pub fn report(&self) {
        println!("=== Timing Report ===");
        let mut entries: Vec<_> = self.timers.iter().collect();
        entries.sort_by(|a, b| b.1.cmp(a.1));

        let total: Duration = entries.iter().map(|(_, d)| **d).sum();

        for (label, duration) in entries {
            let ms = duration.as_secs_f64() * 1000.0;
            let pct = if total > Duration::ZERO {
                (duration.as_secs_f64() / total.as_secs_f64()) * 100.0
            } else {
                0.0
            };
            println!("  {:>20}: {:>8.2}ms ({:>5.1}%)", label, ms, pct);
        }

        println!("  {:>20}: {:>8.2}ms", "TOTAL", total.as_secs_f64() * 1000.0);
    }
}

impl Default for GlobalTimer {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// 宏：计时宏
// ============================================================================

#[macro_export]
macro_rules! time {
    ($label:expr, $block:block) => {{
        let _timer = $crate::timer::Timer::new($label);
        $block
    }};
}

#[macro_export]
macro_rules! time_guard {
    ($label:expr) => {
        $crate::timer::TimerGuard::new($label)
    };
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn test_timer() {
        let timer = Timer::new("test");
        thread::sleep(Duration::from_millis(10));
        assert!(timer.elapsed_ms() >= 10.0);
    }

    #[test]
    fn test_timer_guard() {
        let mut guard = TimerGuard::new("test");
        thread::sleep(Duration::from_millis(10));
        let elapsed = guard.stop();
        assert!(elapsed.as_millis() >= 10);
    }

    #[test]
    fn test_global_timer() {
        let mut timer = GlobalTimer::new();

        timer.start("phase1");
        thread::sleep(Duration::from_millis(10));
        timer.stop("phase1");

        timer.start("phase2");
        thread::sleep(Duration::from_millis(20));
        timer.stop("phase2");

        assert!(timer.get_ms("phase1").unwrap() >= 10.0);
        assert!(timer.get_ms("phase2").unwrap() >= 20.0);
    }

    #[test]
    fn test_time_macro() {
        let result = time!("test", {
            thread::sleep(Duration::from_millis(10));
            42
        });
        assert_eq!(result, 42);
    }
}
