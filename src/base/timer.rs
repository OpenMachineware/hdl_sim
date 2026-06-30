use std::time::Instant;
use std::fmt;

/// 简单的性能计时器
pub struct Timer {
    name: String,
    start: Instant,
}

impl Timer {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            start: Instant::now(),
        }
    }

    pub fn elapsed(&self) -> std::time::Duration {
        self.start.elapsed()
    }

    pub fn elapsed_ms(&self) -> f64 {
        self.elapsed().as_secs_f64() * 1000.0
    }

    pub fn elapsed_us(&self) -> f64 {
        self.elapsed().as_secs_f64() * 1_000_000.0
    }

    pub fn elapsed_ns(&self) -> f64 {
        self.elapsed().as_secs_f64() * 1_000_000_000.0
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn reset(&mut self) {
        self.start = Instant::now();
    }
}

impl Drop for Timer {
    fn drop(&mut self) {
        // 自动记录耗时
        println!("[TIMER] {} took {:.2}ms", self.name, self.elapsed_ms());
    }
}

impl fmt::Display for Timer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {:.2}ms", self.name, self.elapsed_ms())
    }
}

/// 作用域计时器 - 在作用域结束时自动记录
pub struct ScopedTimer<'a> {
    timer: &'a mut Timer,
}

impl<'a> ScopedTimer<'a> {
    pub fn new(timer: &'a mut Timer) -> Self {
        Self { timer }
    }
}

impl Drop for ScopedTimer<'_> {
    fn drop(&mut self) {
        println!("[SCOPED] {}", self.timer);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;
    use std::time::Duration;

    #[test]
    fn test_timer_new() {
        let timer = Timer::new("test");
        assert_eq!(timer.name(), "test");
        assert!(timer.elapsed_ms() >= 0.0);
    }

    #[test]
    fn test_timer_elapsed() {
        let timer = Timer::new("test");
        thread::sleep(Duration::from_millis(50));
        assert!(timer.elapsed_ms() >= 50.0);
    }

    #[test]
    fn test_timer_elapsed_us() {
        let timer = Timer::new("test");
        thread::sleep(Duration::from_micros(100));
        assert!(timer.elapsed_us() >= 100.0);
    }

    #[test]
    fn test_timer_elapsed_ns() {
        let timer = Timer::new("test");
        thread::sleep(Duration::from_nanos(100));
        assert!(timer.elapsed_ns() >= 100.0);
    }

    #[test]
    fn test_timer_reset() {
        let mut timer = Timer::new("test");
        thread::sleep(Duration::from_millis(10));
        let first = timer.elapsed_ms();

        timer.reset();
        let second = timer.elapsed_ms();

        // 重置后的时间应该更小
        assert!(second < first);
    }

    #[test]
    fn test_timer_display() {
        let timer = Timer::new("test");
        let display = format!("{}", timer);
        assert!(display.contains("test"));
        assert!(display.contains("ms"));
    }

    #[test]
    fn test_timer_drop() {
        // Timer会在drop时自动打印，这里只测试不会panic
        {
            let _timer = Timer::new("drop_test");
            thread::sleep(Duration::from_millis(1));
        } // timer dropped here
    }

    #[test]
    fn test_scoped_timer() {
        let mut timer = Timer::new("scoped");
        {
            let _scoped = ScopedTimer::new(&mut timer);
            thread::sleep(Duration::from_millis(10));
        } // scoped timer prints here
    }

    #[test]
    fn test_timer_accuracy() {
        let timer = Timer::new("accuracy");
        thread::sleep(Duration::from_millis(100));
        let elapsed = timer.elapsed_ms();

        // 允许一些误差（比如10ms）
        assert!(elapsed >= 90.0 && elapsed <= 110.0);
    }
}
