//! 开发者日志系统
//!
//! 全彩色输出，用于调试插桩

use crate::color::{Color, Style, StyledString};
use std::time::Instant;

// ============================================================================
// LogLevel
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LogLevel {
    Trace = 0,
    Debug = 1,
    Info = 2,
    Warning = 3,
    Error = 4,
    Success = 5,
}

impl LogLevel {
    pub fn label(&self) -> &'static str {
        match self {
            LogLevel::Trace => "TRACE",
            LogLevel::Debug => "DEBUG",
            LogLevel::Info => "INFO",
            LogLevel::Warning => "WARN",
            LogLevel::Error => "ERROR",
            LogLevel::Success => "SUCCESS",
        }
    }

    pub fn style(&self) -> Style {
        match self {
            LogLevel::Trace => Style::trace(),
            LogLevel::Debug => Style::debug(),
            LogLevel::Info => Style::info(),
            LogLevel::Warning => Style::warning(),
            LogLevel::Error => Style::error(),
            LogLevel::Success => Style::success(),
        }
    }

    pub fn icon(&self) -> &'static str {
        match self {
            LogLevel::Trace => "🔍",
            LogLevel::Debug => "🐛",
            LogLevel::Info => "ℹ️",
            LogLevel::Warning => "⚠️",
            LogLevel::Error => "❌",
            LogLevel::Success => "✅",
        }
    }
}

// ============================================================================
// Logger
// ============================================================================

pub struct Logger {
    min_level: LogLevel,
    show_timestamp: bool,
    show_level: bool,
    show_location: bool,
    show_module: bool,
    module: Option<String>,
    start_time: Instant,
}

impl Logger {
    pub fn new() -> Self {
        Logger {
            min_level: LogLevel::Info,
            show_timestamp: true,
            show_level: true,
            show_location: true,
            show_module: true,
            module: None,
            start_time: Instant::now(),
        }
    }

    pub fn with_min_level(mut self, level: LogLevel) -> Self {
        self.min_level = level;
        self
    }

    pub fn with_module(mut self, module: impl Into<String>) -> Self {
        self.module = Some(module.into());
        self
    }

    pub fn without_timestamp(mut self) -> Self {
        self.show_timestamp = false;
        self
    }

    pub fn without_level(mut self) -> Self {
        self.show_level = false;
        self
    }

    pub fn without_location(mut self) -> Self {
        self.show_location = false;
        self
    }

    pub fn without_module(mut self) -> Self {
        self.show_module = false;
        self
    }

    /// 记录日志
    pub fn log(
        &self,
        level: LogLevel,
        msg: impl AsRef<str>,
        location: Option<(&str, u32, &str)>,
    ) {
        if level < self.min_level {
            return;
        }

        let mut parts: Vec<StyledString> = Vec::new();

        // 时间戳
        if self.show_timestamp {
            let elapsed = self.start_time.elapsed();
            let ts = StyledString::styled(
                format!(
                    "[{:>6}.{:03}s]",
                    elapsed.as_secs(),
                    elapsed.subsec_millis()
                ),
                Style::timestamp(),
            );
            parts.push(ts);
        }

        // 日志级别
        if self.show_level {
            let label = StyledString::styled(
                format!("{} {}", level.icon(), level.label()),
                level.style().bold(),
            );
            parts.push(label);
        }

        // 模块名
        if self.show_module {
            if let Some(module) = &self.module {
                let mod_str = StyledString::styled(
                    format!("[{}]", module),
                    Style::module(),
                );
                parts.push(mod_str);
            }
        }

        // 位置信息
        if self.show_location {
            if let Some((file, line, func)) = location {
                let loc = StyledString::styled(
                    format!("{}:{}", file, line),
                    Style::location(),
                );
                parts.push(loc);

                if !func.is_empty() {
                    let func_str = StyledString::styled(
                        format!("[{}]", func),
                        Style::function(),
                    );
                    parts.push(func_str);
                }
            }
        }

        // 消息
        let msg_str = StyledString::styled(
            msg.as_ref(),
            Style::new().color(Color::White),
        );
        parts.push(msg_str);

        // 输出
        use std::fmt::Write;
        let mut line = String::new();
        for part in parts {
            write!(line, "{} ", part).unwrap();
        }
        println!("{}", line);
    }

    // ========================================================================
    // 便捷方法
    // ========================================================================

    pub fn trace(&self, msg: impl AsRef<str>) {
        self.log(LogLevel::Trace, msg, None);
    }

    pub fn debug(&self, msg: impl AsRef<str>) {
        self.log(LogLevel::Debug, msg, None);
    }

    pub fn info(&self, msg: impl AsRef<str>) {
        self.log(LogLevel::Info, msg, None);
    }

    pub fn warning(&self, msg: impl AsRef<str>) {
        self.log(LogLevel::Warning, msg, None);
    }

    pub fn error(&self, msg: impl AsRef<str>) {
        self.log(LogLevel::Error, msg, None);
    }

    pub fn success(&self, msg: impl AsRef<str>) {
        self.log(LogLevel::Success, msg, None);
    }

    // 带位置的版本
    pub fn trace_at(
        &self,
        msg: impl AsRef<str>,
        file: &str,
        line: u32,
        func: &str,
    ) {
        self.log(LogLevel::Trace, msg, Some((file, line, func)));
    }

    pub fn debug_at(
        &self,
        msg: impl AsRef<str>,
        file: &str,
        line: u32,
        func: &str,
    ) {
        self.log(LogLevel::Debug, msg, Some((file, line, func)));
    }

    pub fn info_at(
        &self,
        msg: impl AsRef<str>,
        file: &str,
        line: u32,
        func: &str,
    ) {
        self.log(LogLevel::Info, msg, Some((file, line, func)));
    }

    pub fn warning_at(
        &self,
        msg: impl AsRef<str>,
        file: &str,
        line: u32,
        func: &str,
    ) {
        self.log(LogLevel::Warning, msg, Some((file, line, func)));
    }

    pub fn error_at(
        &self,
        msg: impl AsRef<str>,
        file: &str,
        line: u32,
        func: &str,
    ) {
        self.log(LogLevel::Error, msg, Some((file, line, func)));
    }

    pub fn success_at(
        &self,
        msg: impl AsRef<str>,
        file: &str,
        line: u32,
        func: &str,
    ) {
        self.log(LogLevel::Success, msg, Some((file, line, func)));
    }
}

impl Default for Logger {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// 宏：便捷日志
// ============================================================================

#[macro_export]
macro_rules! log_trace {
    ($logger:expr, $msg:expr) => {
        $logger.trace_at($msg, file!(), line!(), "")
    };
    ($logger:expr, $msg:expr, $func:expr) => {
        $logger.trace_at($msg, file!(), line!(), $func)
    };
}

#[macro_export]
macro_rules! log_debug {
    ($logger:expr, $msg:expr) => {
        $logger.debug_at($msg, file!(), line!(), "")
    };
    ($logger:expr, $msg:expr, $func:expr) => {
        $logger.debug_at($msg, file!(), line!(), $func)
    };
}

#[macro_export]
macro_rules! log_info {
    ($logger:expr, $msg:expr) => {
        $logger.info_at($msg, file!(), line!(), "")
    };
    ($logger:expr, $msg:expr, $func:expr) => {
        $logger.info_at($msg, file!(), line!(), $func)
    };
}

#[macro_export]
macro_rules! log_warn {
    ($logger:expr, $msg:expr) => {
        $logger.warning_at($msg, file!(), line!(), "")
    };
    ($logger:expr, $msg:expr, $func:expr) => {
        $logger.warning_at($msg, file!(), line!(), $func)
    };
}

#[macro_export]
macro_rules! log_error {
    ($logger:expr, $msg:expr) => {
        $logger.error_at($msg, file!(), line!(), "")
    };
    ($logger:expr, $msg:expr, $func:expr) => {
        $logger.error_at($msg, file!(), line!(), $func)
    };
}

#[macro_export]
macro_rules! log_success {
    ($logger:expr, $msg:expr) => {
        $logger.success_at($msg, file!(), line!(), "")
    };
    ($logger:expr, $msg:expr, $func:expr) => {
        $logger.success_at($msg, file!(), line!(), $func)
    };
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_logger_creation() {
        let logger =
            Logger::new().with_module("test").with_min_level(LogLevel::Debug);

        assert_eq!(logger.min_level, LogLevel::Debug);
        assert_eq!(logger.module, Some("test".to_string()));
    }

    #[test]
    fn test_log_level_ordering() {
        assert!(LogLevel::Trace < LogLevel::Debug);
        assert!(LogLevel::Debug < LogLevel::Info);
        assert!(LogLevel::Info < LogLevel::Warning);
        assert!(LogLevel::Warning < LogLevel::Error);
        assert!(LogLevel::Error < LogLevel::Success);
    }

    #[test]
    fn test_log_level_filtering() {
        let logger = Logger::new().with_min_level(LogLevel::Warning);

        // 这些应该被过滤掉
        logger.trace("trace message");
        logger.debug("debug message");
        logger.info("info message");

        // 这些应该输出
        logger.warning("warning message");
        logger.error("error message");
        logger.success("success message");
    }
}
