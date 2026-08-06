//! 开发者日志 —— 插桩找 bug 用，找到就删
//!
//! 用法跟 println! 一模一样，自动带颜色、文件名、行号、函数名
//!
//! ```rust,ignore
//! log_info!("parsed {} tokens", count);
//! log_warn!("suspicious value: {}", v);
//! log_error!("failed at stage {}", stage);
//! ```

use crate::base::color::{Color, Style, StyledString};
use std::fmt::Write;

// ============================================================================
// 内部输出函数 —— 宏调用它，不直接用
// ============================================================================
#[allow(dead_code)]
pub(crate) fn log_raw(
    level: LogLevel,
    file: &str,
    line: u32,
    func: &str,
    args: std::fmt::Arguments,
) {
    let mut line_out = String::new();

    // 时间戳（进程启动到现在）
    static START: std::sync::OnceLock<std::time::Instant> =
        std::sync::OnceLock::new();
    let elapsed = START.get_or_init(std::time::Instant::now).elapsed();
    write!(
        line_out,
        "{} ",
        StyledString::styled(
            format!(
                "[{:>6}.{:03}s]",
                elapsed.as_secs(),
                elapsed.subsec_millis()
            ),
            Style::timestamp(),
        )
    )
    .unwrap();

    // 级别 + 图标
    write!(
        line_out,
        "{} ",
        StyledString::styled(
            format!("{} {}", level.icon(), level.label()),
            level.style().bold(),
        )
    )
    .unwrap();

    // 位置
    write!(
        line_out,
        "{} ",
        StyledString::styled(format!("{}:{}", file, line), Style::location())
    )
    .unwrap();

    // 函数名
    if !func.is_empty() {
        write!(
            line_out,
            "{} ",
            StyledString::styled(format!("[{}]", func), Style::function())
        )
        .unwrap();
    }

    // 用户消息（白色）
    write!(
        line_out,
        "{}",
        StyledString::styled(
            args.to_string(),
            Style::new().color(Color::White)
        )
    )
    .unwrap();

    println!("{}", line_out);
}

// ============================================================================
// LogLevel —— 精简版，只留样式/图标/标签
// ============================================================================
#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub enum LogLevel {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
    Success,
}

impl LogLevel {
    fn label(&self) -> &'static str {
        match self {
            LogLevel::Trace => "TRACE",
            LogLevel::Debug => "DEBUG",
            LogLevel::Info => "INFO",
            LogLevel::Warn => "WARN",
            LogLevel::Error => "ERROR",
            LogLevel::Success => "SUCCESS",
        }
    }

    fn icon(&self) -> &'static str {
        match self {
            LogLevel::Trace => "🔍",
            LogLevel::Debug => "🐛",
            LogLevel::Info => "ℹ️",
            LogLevel::Warn => "⚠️",
            LogLevel::Error => "❌",
            LogLevel::Success => "✅",
        }
    }

    fn style(&self) -> Style {
        match self {
            LogLevel::Trace => Style::trace(),
            LogLevel::Debug => Style::debug(),
            LogLevel::Info => Style::info(),
            LogLevel::Warn => Style::warning(),
            LogLevel::Error => Style::error(),
            LogLevel::Success => Style::success(),
        }
    }
}

// ============================================================================
// 宏 —— 跟 println! 语法完全一致
// ============================================================================

/// `log_info!("hello {}", name);`
#[macro_export]
macro_rules! log_info {
    ($($arg:tt)*) => {
        $crate::base::logger::log_raw(
            $crate::base::logger::LogLevel::Info,
            file!(),
            line!(),
            "",
            format_args!($($arg)*),
        )
    };
}

#[macro_export]
macro_rules! log_debug {
    ($($arg:tt)*) => {
        $crate::base::logger::log_raw(
            $crate::base::logger::LogLevel::Debug,
            file!(),
            line!(),
            "",
            format_args!($($arg)*),
        )
    };
}

#[macro_export]
macro_rules! log_trace {
    ($($arg:tt)*) => {
        $crate::base::logger::log_raw(
            $crate::base::logger::LogLevel::Trace,
            file!(),
            line!(),
            "",
            format_args!($($arg)*),
        )
    };
}

#[macro_export]
macro_rules! log_warn {
    ($($arg:tt)*) => {
        $crate::base::logger::log_raw(
            $crate::base::logger::LogLevel::Warn,
            file!(),
            line!(),
            "",
            format_args!($($arg)*),
        )
    };
}

#[macro_export]
macro_rules! log_error {
    ($($arg:tt)*) => {
        $crate::base::logger::log_raw(
            $crate::base::logger::LogLevel::Error,
            file!(),
            line!(),
            "",
            format_args!($($arg)*),
        )
    };
}

#[macro_export]
macro_rules! log_success {
    ($($arg:tt)*) => {
        $crate::base::logger::log_raw(
            $crate::base::logger::LogLevel::Success,
            file!(),
            line!(),
            "",
            format_args!($($arg)*),
        )
    };
}
