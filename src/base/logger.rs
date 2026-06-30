use std::fmt;
use super::color::{self, Color};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd)]
pub enum LogLevel {
    Error = 0,
    Warning = 1,
    Info = 2,
    Debug = 3,
    Trace = 4,
}

impl LogLevel {
    pub fn as_str(&self) -> &'static str {
        match self {
            LogLevel::Error => "ERROR",
            LogLevel::Warning => "WARN",
            LogLevel::Info => "INFO",
            LogLevel::Debug => "DEBUG",
            LogLevel::Trace => "TRACE",
        }
    }

    pub fn color(&self) -> Color {
        match self {
            LogLevel::Error => Color::Red,
            LogLevel::Warning => Color::Yellow,
            LogLevel::Info => Color::Cyan,
            LogLevel::Debug => Color::Blue,
            LogLevel::Trace => Color::Orange,
        }
    }
}

pub struct Logger {
    level: LogLevel,
    pub enabled: bool,
    pub use_colors: bool,
}

impl Logger {
    pub fn new(level: LogLevel) -> Self {
        Self {
            level,
            enabled: true,
            use_colors: color::supports_color(),
        }
    }

    pub fn with_colors(mut self, use_colors: bool) -> Self {
        self.use_colors = use_colors;
        self
    }

    pub fn level(&self) -> LogLevel {
        self.level
    }

    pub fn set_level(&mut self, level: LogLevel) {
        self.level = level;
    }

    pub fn enable(&mut self) {
        self.enabled = true;
    }

    pub fn disable(&mut self) {
        self.enabled = false;
    }

    fn format_message(&self, level: LogLevel, msg: &str) -> String {
        let level_str = level.as_str();
        if self.use_colors {
            let colored_level = color::colorize(level_str, level.color());
            format!("[{}] {}", colored_level, msg)
        } else {
            format!("[{}] {}", level_str, msg)
        }
    }

    pub fn error(&self, msg: impl fmt::Display) {
        if self.enabled && self.level >= LogLevel::Error {
            println!("{}", self.format_message(LogLevel::Error, &msg.to_string()));
        }
    }

    pub fn warning(&self, msg: impl fmt::Display) {
        if self.enabled && self.level >= LogLevel::Warning {
            println!("{}", self.format_message(LogLevel::Warning, &msg.to_string()));
        }
    }

    pub fn info(&self, msg: impl fmt::Display) {
        if self.enabled && self.level >= LogLevel::Info {
            println!("{}", self.format_message(LogLevel::Info, &msg.to_string()));
        }
    }

    pub fn debug(&self, msg: impl fmt::Display) {
        if self.enabled && self.level >= LogLevel::Debug {
            println!("{}", self.format_message(LogLevel::Debug, &msg.to_string()));
        }
    }

    pub fn trace(&self, msg: impl fmt::Display) {
        if self.enabled && self.level >= LogLevel::Trace {
            println!("{}", self.format_message(LogLevel::Trace, &msg.to_string()));
        }
    }

    pub fn log(&self, level: LogLevel, msg: impl fmt::Display) {
        match level {
            LogLevel::Error => self.error(msg),
            LogLevel::Warning => self.warning(msg),
            LogLevel::Info => self.info(msg),
            LogLevel::Debug => self.debug(msg),
            LogLevel::Trace => self.trace(msg),
        }
    }
}

impl Default for Logger {
    fn default() -> Self {
        Self::new(LogLevel::Info)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_logger() {
        let logger = Logger::new(LogLevel::Info);
        assert_eq!(logger.level(), LogLevel::Info);
        assert!(logger.enabled);
    }

    #[test]
    fn test_set_level() {
        let mut logger = Logger::new(LogLevel::Info);
        logger.set_level(LogLevel::Debug);
        assert_eq!(logger.level(), LogLevel::Debug);
    }

    #[test]
    fn test_enable_disable() {
        let mut logger = Logger::new(LogLevel::Info);
        assert!(logger.enabled);

        logger.disable();
        assert!(!logger.enabled);

        logger.enable();
        assert!(logger.enabled);
    }

    #[test]
    fn test_log_level_ordering() {
        assert!(LogLevel::Error < LogLevel::Warning);
        assert!(LogLevel::Warning < LogLevel::Info);
        assert!(LogLevel::Info < LogLevel::Debug);
        assert!(LogLevel::Debug < LogLevel::Trace);
    }

    #[test]
    fn test_log_level_as_str() {
        assert_eq!(LogLevel::Error.as_str(), "ERROR");
        assert_eq!(LogLevel::Warning.as_str(), "WARN");
        assert_eq!(LogLevel::Info.as_str(), "INFO");
        assert_eq!(LogLevel::Debug.as_str(), "DEBUG");
        assert_eq!(LogLevel::Trace.as_str(), "TRACE");
    }

    #[test]
    fn test_log_level_filtering() {
        let logger = Logger::new(LogLevel::Info);
        logger.error("test error");
        logger.warning("test warning");
        logger.info("test info");
        logger.debug("test debug");
        logger.trace("test trace");
    }
}
