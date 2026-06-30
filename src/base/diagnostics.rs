use super::{Span, SourceMap, color::{self, Color}};

/// 诊断级别
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd)]
pub enum DiagnosticLevel {
    Error,
    Warning,
    Note,
    Help,
}

impl DiagnosticLevel {
    pub fn as_str(&self) -> &'static str {
        match self {
            DiagnosticLevel::Error => "error",
            DiagnosticLevel::Warning => "warning",
            DiagnosticLevel::Note => "note",
            DiagnosticLevel::Help => "help",
        }
    }

    pub fn color(&self) -> Color {
        match self {
            DiagnosticLevel::Error => Color::Red,
            DiagnosticLevel::Warning => Color::Magenta,
            DiagnosticLevel::Note => Color::White,
            DiagnosticLevel::Help => Color::Green,
        }
    }

    pub fn prefix(&self) -> String {
        if color::supports_color() {
            let colored = color::colorize(self.as_str(), self.color());
            let bold = color::colorize(&colored, Color::Bold);
            format!("{}:", bold)
        } else {
            format!("{}:", self.as_str())
        }
    }
}

/// 诊断信息
#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub level: DiagnosticLevel,
    pub message: String,
    pub span: Option<Span>,
    pub code: Option<String>,
}

impl Diagnostic {
    pub fn new(level: DiagnosticLevel, message: impl Into<String>) -> Self {
        Self {
            level,
            message: message.into(),
            span: None,
            code: None,
        }
    }

    pub fn with_span(mut self, span: Span) -> Self {
        self.span = Some(span);
        self
    }

    pub fn with_code(mut self, code: impl Into<String>) -> Self {
        self.code = Some(code.into());
        self
    }
}

/// 诊断收集器
pub struct Diagnostics {
    pub errors: Vec<Diagnostic>,
    pub warnings: Vec<Diagnostic>,
    pub notes: Vec<Diagnostic>,
    pub use_colors: bool,
}

impl Diagnostics {
    pub fn new() -> Self {
        Self {
            errors: Vec::new(),
            warnings: Vec::new(),
            notes: Vec::new(),
            use_colors: color::supports_color(),
        }
    }

    pub fn with_colors(mut self, use_colors: bool) -> Self {
        self.use_colors = use_colors;
        self
    }

    pub fn error(&mut self, message: impl Into<String>, span: Option<Span>) {
        self.errors.push(Diagnostic {
            level: DiagnosticLevel::Error,
            message: message.into(),
            span,
            code: None,
        });
    }

    pub fn warning(&mut self, message: impl Into<String>, span: Option<Span>) {
        self.warnings.push(Diagnostic {
            level: DiagnosticLevel::Warning,
            message: message.into(),
            span,
            code: None,
        });
    }

    pub fn note(&mut self, message: impl Into<String>, span: Option<Span>) {
        self.notes.push(Diagnostic {
            level: DiagnosticLevel::Note,
            message: message.into(),
            span,
            code: None,
        });
    }

    pub fn help(&mut self, message: impl Into<String>, span: Option<Span>) {
        self.notes.push(Diagnostic {
            level: DiagnosticLevel::Help,
            message: message.into(),
            span,
            code: None,
        });
    }

    pub fn has_errors(&self) -> bool {
        !self.errors.is_empty()
    }

    pub fn has_warnings(&self) -> bool {
        !self.warnings.is_empty()
    }

    pub fn error_count(&self) -> usize {
        self.errors.len()
    }

    pub fn warning_count(&self) -> usize {
        self.warnings.len()
    }

    pub fn clear(&mut self) {
        self.errors.clear();
        self.warnings.clear();
        self.notes.clear();
    }

    pub fn print(&self, source_map: &SourceMap) {
        for diag in &self.errors {
            self.print_diagnostic(diag, source_map);
        }
        for diag in &self.warnings {
            self.print_diagnostic(diag, source_map);
        }
        for diag in &self.notes {
            self.print_diagnostic(diag, source_map);
        }
    }

    fn print_diagnostic(&self, diag: &Diagnostic, source_map: &SourceMap) {
        let prefix = if self.use_colors {
            diag.level.prefix()
        } else {
            format!("{}:", diag.level.as_str())
        };

        // 主消息
        if let Some(span) = diag.span {
            if let Some(path) = source_map.get_path(span.file_id) {
                if let Some(location) = source_map.get_location(span) {
                    // 位置行
                    let location_str = if self.use_colors {
                        color::colorize(
                            &format!("{}:{}:{}", path, location.line, location.col),
                            Color::Bold
                        )
                    } else {
                        format!("{}:{}:{}", path, location.line, location.col)
                    };

                    println!("{} {}: {}", location_str, prefix, diag.message);

                    // 打印源码行
                    if let Some(line_content) = source_map.get_line_content(span) {
                        let line_num = location.line;
                        let col = location.col;

                        // 带行号的源码行
                        let line_str = if self.use_colors {
                            format!("{} {}{}",
                                    color::colorize(&format!("{:>4}", line_num), Color::Blue),
                                    color::colorize("|", Color::Blue),
                                    line_content
                            )
                        } else {
                            format!("{:>4} | {}", line_num, line_content)
                        };
                        println!("{}", line_str);

                        // 标注（^）
                        if self.use_colors {
                            let padding = " ".repeat(line_num.to_string().len() + 2 + col - 1);
                            let arrow = color::colorize("^", Color::Red);
                            println!("{}{}", padding, arrow);

                            // 如果有多个字符的span，画下划线
                            let span_len = span.len();
                            if span_len > 1 {
                                let underline = "~".repeat(span_len - 1);
                                let colored_underline = color::colorize(&underline, Color::Red);
                                let padding2 = " ".repeat(line_num.to_string().len() + 2 + col - 1 + 1);
                                println!("{}{}", padding2, colored_underline);
                            }
                        } else {
                            let padding = " ".repeat(line_num.to_string().len() + 2 + col - 1);
                            println!("{}{}", padding, "^");
                        }
                    }
                    return;
                }
            }
        }

        // 如果没有span信息，简单输出
        println!("{} {}", prefix, diag.message);
    }
}

impl Default for Diagnostics {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_diagnostics() {
        let diag = Diagnostics::new();
        assert!(!diag.has_errors());
        assert!(!diag.has_warnings());
        assert_eq!(diag.error_count(), 0);
        assert_eq!(diag.warning_count(), 0);
    }

    #[test]
    fn test_add_error() {
        let mut diag = Diagnostics::new();
        diag.error("test error", None);

        assert!(diag.has_errors());
        assert_eq!(diag.error_count(), 1);
        assert_eq!(diag.errors[0].message, "test error");
        assert_eq!(diag.errors[0].level, DiagnosticLevel::Error);
    }

    #[test]
    fn test_add_warning() {
        let mut diag = Diagnostics::new();
        diag.warning("test warning", None);

        assert!(diag.has_warnings());
        assert_eq!(diag.warning_count(), 1);
        assert_eq!(diag.warnings[0].message, "test warning");
        assert_eq!(diag.warnings[0].level, DiagnosticLevel::Warning);
    }

    #[test]
    fn test_add_note() {
        let mut diag = Diagnostics::new();
        diag.note("test note", None);

        assert_eq!(diag.notes.len(), 1);
        assert_eq!(diag.notes[0].message, "test note");
        assert_eq!(diag.notes[0].level, DiagnosticLevel::Note);
    }

    #[test]
    fn test_clear() {
        let mut diag = Diagnostics::new();
        diag.error("error", None);
        diag.warning("warning", None);
        diag.note("note", None);

        assert_eq!(diag.error_count(), 1);
        assert_eq!(diag.warning_count(), 1);
        assert_eq!(diag.notes.len(), 1);

        diag.clear();
        assert_eq!(diag.error_count(), 0);
        assert_eq!(diag.warning_count(), 0);
        assert_eq!(diag.notes.len(), 0);
    }

    #[test]
    fn test_diagnostic_builder_methods() {
        let diag = Diagnostic::new(DiagnosticLevel::Error, "message")
            .with_span(Span::dummy())
            .with_code("E001");

        assert_eq!(diag.message, "message");
        assert!(diag.span.is_some());
        assert_eq!(diag.code, Some("E001".to_string()));
    }
}
