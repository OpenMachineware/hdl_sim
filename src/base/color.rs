// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! terminal color and style system

use owo_colors::{AnsiColors, DynColors, OwoColorize, Style as OwoStyle};
use std::fmt;

// ============================================================================
// Colors
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Color {
    Black,
    Red,
    Green,
    Yellow,
    Blue,
    Magenta,
    Cyan,
    White,
    BrightBlack,
    BrightRed,
    BrightGreen,
    BrightYellow,
    BrightBlue,
    BrightMagenta,
    BrightCyan,
    BrightWhite,
}

// ============================================================================
// Style attributes
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StyleAttr {
    Bold,
    Dim,
    Italic,
    Underline,
    Blink,
    Reverse,
    Hidden,
    Strikethrough,
}

// ============================================================================
// Style
// ============================================================================

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Style {
    pub color: Option<Color>,
    pub bg_color: Option<Color>,
    pub attrs: Vec<StyleAttr>,
}

impl Style {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn bg(mut self, color: Color) -> Self {
        self.bg_color = Some(color);
        self
    }

    pub fn bold(mut self) -> Self {
        self.attrs.push(StyleAttr::Bold);
        self
    }

    pub fn dim(mut self) -> Self {
        self.attrs.push(StyleAttr::Dim);
        self
    }

    pub fn italic(mut self) -> Self {
        self.attrs.push(StyleAttr::Italic);
        self
    }

    pub fn underline(mut self) -> Self {
        self.attrs.push(StyleAttr::Underline);
        self
    }

    pub fn apply_to(&self, text: &str) -> StyledString {
        StyledString { text: text.to_string(), style: self.clone() }
    }

    /// Check if color is supported
    pub fn supports_color() -> bool {
        supports_color::on(supports_color::Stream::Stdout)
            .map(|level| level.has_basic)
            .unwrap_or(false)
    }

    // ========================================================================
    // Predefined styles
    // ========================================================================

    pub fn error() -> Self {
        Style::new().color(Color::BrightRed).bold()
    }

    pub fn warning() -> Self {
        Style::new().color(Color::Yellow)
    }

    pub fn note() -> Self {
        Style::new().color(Color::Cyan)
    }

    pub fn help() -> Self {
        Style::new().color(Color::Green)
    }

    pub fn suggestion() -> Self {
        Style::new().color(Color::BrightGreen)
    }

    pub fn code() -> Self {
        Style::new().color(Color::BrightWhite).dim()
    }

    pub fn highlight() -> Self {
        Style::new().color(Color::BrightYellow).bold()
    }

    pub fn trace() -> Self {
        Style::new().color(Color::BrightWhite).dim()
    }

    pub fn debug() -> Self {
        Style::new().color(Color::Cyan)
    }

    pub fn info() -> Self {
        Style::new().color(Color::Blue)
    }

    pub fn success() -> Self {
        Style::new().color(Color::BrightGreen).bold()
    }

    pub fn timestamp() -> Self {
        Style::new().color(Color::BrightBlack)
    }

    pub fn location() -> Self {
        Style::new().color(Color::BrightWhite)
    }

    pub fn module() -> Self {
        Style::new().color(Color::BrightMagenta)
    }

    pub fn function() -> Self {
        Style::new().color(Color::BrightCyan)
    }
}

// ============================================================================
// StyledString
// ============================================================================

#[derive(Debug, Clone)]
pub struct StyledString {
    pub text: String,
    pub style: Style,
}

impl StyledString {
    pub fn new(text: impl Into<String>) -> Self {
        StyledString { text: text.into(), style: Style::new() }
    }

    pub fn styled(text: impl Into<String>, style: Style) -> Self {
        StyledString { text: text.into(), style }
    }

    pub fn with_color(mut self, color: Color) -> Self {
        self.style.color = Some(color);
        self
    }

    pub fn with_bg(mut self, color: Color) -> Self {
        self.style.bg_color = Some(color);
        self
    }

    pub fn bold(mut self) -> Self {
        self.style.attrs.push(StyleAttr::Bold);
        self
    }

    pub fn dim(mut self) -> Self {
        self.style.attrs.push(StyleAttr::Dim);
        self
    }

    pub fn italic(mut self) -> Self {
        self.style.attrs.push(StyleAttr::Italic);
        self
    }

    pub fn underline(mut self) -> Self {
        self.style.attrs.push(StyleAttr::Underline);
        self
    }

    pub fn plain(&self) -> String {
        self.text.clone()
    }
}

// ============================================================================
// Display impl - must be at module scope, cannot be inside an impl block
// ============================================================================

impl fmt::Display for StyledString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if !Style::supports_color() {
            return write!(f, "{}", self.text);
        }

        let mut owo_style = OwoStyle::new();

        // apply foreground - wrap in AnsiColors → DynColors::Ansi
        if let Some(color) = self.style.color {
            let ansi_color = match color {
                Color::Black => AnsiColors::Black,
                Color::Red => AnsiColors::Red,
                Color::Green => AnsiColors::Green,
                Color::Yellow => AnsiColors::Yellow,
                Color::Blue => AnsiColors::Blue,
                Color::Magenta => AnsiColors::Magenta,
                Color::Cyan => AnsiColors::Cyan,
                Color::White => AnsiColors::White,
                Color::BrightBlack => AnsiColors::BrightBlack,
                Color::BrightRed => AnsiColors::BrightRed,
                Color::BrightGreen => AnsiColors::BrightGreen,
                Color::BrightYellow => AnsiColors::BrightYellow,
                Color::BrightBlue => AnsiColors::BrightBlue,
                Color::BrightMagenta => AnsiColors::BrightMagenta,
                Color::BrightCyan => AnsiColors::BrightCyan,
                Color::BrightWhite => AnsiColors::BrightWhite,
            };
            owo_style = owo_style.color(DynColors::Ansi(ansi_color));
        }

        // apply background color
        if let Some(bg_color) = self.style.bg_color {
            let ansi_color = match bg_color {
                Color::Black => AnsiColors::Black,
                Color::Red => AnsiColors::Red,
                Color::Green => AnsiColors::Green,
                Color::Yellow => AnsiColors::Yellow,
                Color::Blue => AnsiColors::Blue,
                Color::Magenta => AnsiColors::Magenta,
                Color::Cyan => AnsiColors::Cyan,
                Color::White => AnsiColors::White,
                Color::BrightBlack => AnsiColors::BrightBlack,
                Color::BrightRed => AnsiColors::BrightRed,
                Color::BrightGreen => AnsiColors::BrightGreen,
                Color::BrightYellow => AnsiColors::BrightYellow,
                Color::BrightBlue => AnsiColors::BrightBlue,
                Color::BrightMagenta => AnsiColors::BrightMagenta,
                Color::BrightCyan => AnsiColors::BrightCyan,
                Color::BrightWhite => AnsiColors::BrightWhite,
            };
            owo_style = owo_style.on_color(DynColors::Ansi(ansi_color));
        }

        // apply attrs - use Effect enum directly
        for attr in &self.style.attrs {
            owo_style = match attr {
                StyleAttr::Bold => owo_style.bold(),
                StyleAttr::Dim => owo_style.dimmed(),
                StyleAttr::Italic => owo_style.italic(),
                StyleAttr::Underline => owo_style.underline(),
                StyleAttr::Blink => owo_style.blink(),
                StyleAttr::Reverse => owo_style.reversed(),
                StyleAttr::Hidden => owo_style.hidden(),
                StyleAttr::Strikethrough => owo_style.strikethrough(),
            };
        }

        let styled = self.text.style(owo_style);
        write!(f, "{}", styled)
    }
}

// ============================================================================
// Convenience macros
// ============================================================================

#[macro_export]
macro_rules! styled {
    ($text:expr) => {
        $crate::base::color::StyledString::new($text)
    };
    ($text:expr, $style:expr) => {
        $crate::base::color::StyledString::styled($text, $style)
    };
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_styled_string() {
        let s = StyledString::new("hello").with_color(Color::Red).bold();
        assert_eq!(s.text, "hello");
        assert_eq!(s.style.color, Some(Color::Red));
        assert!(s.style.attrs.contains(&StyleAttr::Bold));
    }

    #[test]
    fn test_plain_text() {
        let s = StyledString::new("hello").with_color(Color::Red);
        assert_eq!(s.plain(), "hello");
    }

    #[test]
    fn test_style_composition() {
        let style = Style::new().color(Color::Green).bold().underline();
        let s = style.apply_to("world");
        assert_eq!(s.style.color, Some(Color::Green));
        assert!(s.style.attrs.contains(&StyleAttr::Bold));
        assert!(s.style.attrs.contains(&StyleAttr::Underline));
    }
}
