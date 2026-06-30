//! 终端颜色支持

use std::io::{IsTerminal, stdout};

/// ANSI颜色代码
#[derive(Debug, Clone, Copy)]
pub enum Color {
    Reset,
    Red,
    Green,
    Yellow,
    Blue,
    Magenta,
    Cyan,
    Orange,
    White,
    Bold,
}

impl Color {
    pub fn as_str(&self) -> &'static str {
        match self {
            Color::Reset => "\x1b[0m",
            Color::Red => "\x1b[31m",
            Color::Green => "\x1b[32m",
            Color::Yellow => "\x1b[33m",
            Color::Blue => "\x1b[34m",
            Color::Magenta => "\x1b[35m",
            Color::Cyan => "\x1b[36m",
            Color::Orange => "\x1b[38;5;208m",  // 256色橙
            Color::White => "\x1b[37m",
            Color::Bold => "\x1b[1m",
        }
    }
}

/// 颜色化字符串
pub fn colorize(text: &str, color: Color) -> String {
    format!("{}{}{}", color.as_str(), text, Color::Reset.as_str())
}

/// 检查是否支持颜色（终端环境）
pub fn supports_color() -> bool {
    // 使用标准库 IsTerminal trait 检测
    stdout().is_terminal()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_colorize() {
        let text = colorize("test", Color::Red);
        assert!(text.contains("\x1b[31m"));
        assert!(text.contains("test"));
        assert!(text.contains("\x1b[0m"));
    }

    #[test]
    fn test_supports_color() {
        let _ = supports_color();
    }
}
