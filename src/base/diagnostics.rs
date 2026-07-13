//! 诊断系统 - 面向用户的错误报告
//!
//! 参考 rustc 风格，克制彩色使用

use crate::color::{Style, StyledString};
use crate::file_mgr::FileMgr;
use crate::span::{Span};

// ============================================================================
// DiagnosticLevel
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticLevel {
    Bug,
    Error,
    Warning,
    Note,
    Help,
    Suggestion,
}

impl DiagnosticLevel {
    pub fn label(&self) -> &'static str {
        match self {
            DiagnosticLevel::Bug => "bug",
            DiagnosticLevel::Error => "error",
            DiagnosticLevel::Warning => "warning",
            DiagnosticLevel::Note => "note",
            DiagnosticLevel::Help => "help",
            DiagnosticLevel::Suggestion => "suggestion",
        }
    }

    pub fn style(&self) -> Style {
        match self {
            DiagnosticLevel::Bug => Style::error().bold(),
            DiagnosticLevel::Error => Style::error(),
            DiagnosticLevel::Warning => Style::warning(),
            DiagnosticLevel::Note => Style::note(),
            DiagnosticLevel::Help => Style::help(),
            DiagnosticLevel::Suggestion => Style::suggestion(),
        }
    }

    pub fn icon(&self) -> &'static str {
        match self {
            DiagnosticLevel::Bug => "🐛",
            DiagnosticLevel::Error => "💥",
            DiagnosticLevel::Warning => "⚠️",
            DiagnosticLevel::Note => "",
            DiagnosticLevel::Help => "",
            DiagnosticLevel::Suggestion => "",
        }
    }

    pub fn is_error(&self) -> bool {
        matches!(self, DiagnosticLevel::Bug | DiagnosticLevel::Error)
    }
}

// ============================================================================
// SpanLabel
// ============================================================================

#[derive(Debug, Clone)]
pub struct SpanLabel {
    pub span: Span,
    pub label: String,
    pub primary: bool,
}

impl SpanLabel {
    pub fn primary(span: Span, label: impl Into<String>) -> Self {
        SpanLabel {
            span,
            label: label.into(),
            primary: true,
        }
    }

    pub fn secondary(span: Span, label: impl Into<String>) -> Self {
        SpanLabel {
            span,
            label: label.into(),
            primary: false,
        }
    }
}

// ============================================================================
// Diagnostic
// ============================================================================

pub struct Diagnostic {
    level: DiagnosticLevel,
    code: Option<String>,
    message: String,
    primary_span: Option<Span>,
    span_labels: Vec<SpanLabel>,
    notes: Vec<String>,
    helps: Vec<String>,
    suggestions: Vec<Suggestion>,
    children: Vec<Diagnostic>,
}

pub struct Suggestion {
    pub span: Span,
    pub replacement: String,
    pub label: String,
}

impl Diagnostic {
    pub fn new(level: DiagnosticLevel, message: impl Into<String>) -> Self {
        Diagnostic {
            level,
            code: None,
            message: message.into(),
            primary_span: None,
            span_labels: Vec::new(),
            notes: Vec::new(),
            helps: Vec::new(),
            suggestions: Vec::new(),
            children: Vec::new(),
        }
    }

    pub fn bug(message: impl Into<String>) -> Self {
        Self::new(DiagnosticLevel::Bug, message)
    }

    pub fn error(message: impl Into<String>) -> Self {
        Self::new(DiagnosticLevel::Error, message)
    }

    pub fn warning(message: impl Into<String>) -> Self {
        Self::new(DiagnosticLevel::Warning, message)
    }

    pub fn note(message: impl Into<String>) -> Self {
        Self::new(DiagnosticLevel::Note, message)
    }

    pub fn help(message: impl Into<String>) -> Self {
        Self::new(DiagnosticLevel::Help, message)
    }

    pub fn suggestion(message: impl Into<String>) -> Self {
        Self::new(DiagnosticLevel::Suggestion, message)
    }

    pub fn with_code(mut self, code: impl Into<String>) -> Self {
        self.code = Some(code.into());
        self
    }

    pub fn with_span(mut self, span: Span) -> Self {
        self.primary_span = Some(span);
        self
    }

    pub fn with_label(mut self, label: SpanLabel) -> Self {
        if label.primary {
            self.primary_span = Some(label.span);
        }
        self.span_labels.push(label);
        self
    }

    pub fn with_note(mut self, note: impl Into<String>) -> Self {
        self.notes.push(note.into());
        self
    }

    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.helps.push(help.into());
        self
    }

    pub fn with_child(mut self, child: Diagnostic) -> Self {
        self.children.push(child);
        self
    }

    pub fn emit(&self, file_mgr: &FileMgr) {
        self.emit_internal(file_mgr, "");
    }

    fn emit_internal(&self, file_mgr: &FileMgr, indent: &str) {
        // 标题行
        let header = self.format_header();
        eprintln!("{}{}", indent, header);

        // 主要 Span
        if let Some(span) = &self.primary_span {
            self.emit_span(file_mgr, span, indent);
        }

        // 额外 Span labels
        for label in &self.span_labels {
            if !label.primary {
                self.emit_span_label(file_mgr, label, indent);
            }
        }

        // Notes
        for note in &self.notes {
            let note_str = StyledString::styled(
                format!("{} {}",
                        StyledString::styled("note:", Style::note()).to_string(),
                        note
                ),
                Style::new(),
            );
            eprintln!("{}{}", indent, note_str);
        }

        // Helps
        for help in &self.helps {
            let help_str = StyledString::styled(
                format!("{} {}",
                        StyledString::styled("help:", Style::help()).to_string(),
                        help
                ),
                Style::new(),
            );
            eprintln!("{}{}", indent, help_str);
        }

        // Suggestions
        for suggestion in &self.suggestions {
            eprintln!("{}{}", indent, self.format_suggestion(suggestion, file_mgr));
        }

        // Children
        for child in &self.children {
            child.emit_internal(file_mgr, &format!("{}  ", indent));
        }
    }

    fn format_header(&self) -> String {
        let icon = self.level.icon();
        let label = StyledString::styled(
            self.level.label(),
            self.level.style(),
        );

        let code = self.code.as_ref()
            .map(|c| format!("[{}]", c))
            .unwrap_or_default();

        let msg = StyledString::styled(&self.message, Style::new());

        if icon.is_empty() {
            format!("{} {}{} {}", icon, label, code, msg)
        } else {
            format!("{} {}{}", label, code, msg)
        }
    }

    fn emit_span(&self, file_mgr: &FileMgr, span: &Span, indent: &str) {
        if !span.is_valid() || !file_mgr.get_file(span.file).is_some() {
            return;
        }

        let file_name = span.file_display_name(file_mgr).unwrap_or("<unknown>");
        let (line, col) = span.line_col(file_mgr).unwrap_or((0, 0));

        let loc = StyledString::styled(
            format!(" --> {}:{}:{}", file_name, line + 1, col + 1),
            Style::location(),
        );
        eprintln!("{}{}", indent, loc);
        eprintln!("{}  |", indent);

        if let Some(line_content) = span.line_content(file_mgr) {
            let line_num = StyledString::styled(
                format!("{} |", line + 1),
                Style::new(),
            );
            eprintln!("{}  {}", indent, line_num);

            // 高亮当前行
            let content = StyledString::styled(line_content, Style::new());
            eprintln!("{}  {} {}", indent, line_num, content);
        }

        // 下划线标记
        let start_col = span.start_col(file_mgr).unwrap_or(0);
        let len = span.len().min(80); // 限制长度防止溢出
        let indent_str = " ".repeat(start_col + 4);
        let underline = "^".repeat(len);

        let mark = StyledString::styled(
            underline,
            self.level.style(),
        );
        eprintln!("{}{}{}", indent, indent_str, mark);
        eprintln!("{}  |", indent);
    }

    fn emit_span_label(&self, file_mgr: &FileMgr, label: &SpanLabel, indent: &str) {
        if !label.span.is_valid() {
            return;
        }

        let (_line, _col) = label.span.line_col(file_mgr).unwrap_or((0, 0));
        let start_col = label.span.start_col(file_mgr).unwrap_or(0);
        let indent_str = " ".repeat(start_col + 4);
        let dash = "-".repeat(label.span.len().min(40));

        let mark = StyledString::styled(
            format!("{}{} {}", indent_str, dash, label.label),
            Style::note(),
        );
        eprintln!("{}  {}", indent, mark);
    }

    fn format_suggestion(&self, suggestion: &Suggestion, _file_mgr: &FileMgr) -> String {
        let label = StyledString::styled("suggestion:", Style::suggestion());
        let repl = StyledString::styled(&suggestion.replacement, Style::code());

        format!("{} {} → {}", label, repl, suggestion.label)
    }
}

// ============================================================================
// DiagnosticBuilder - 构建器模式
// ============================================================================

pub struct DiagnosticBuilder {
    diag: Diagnostic,
}

impl DiagnosticBuilder {
    pub fn new(level: DiagnosticLevel, message: impl Into<String>) -> Self {
        DiagnosticBuilder {
            diag: Diagnostic::new(level, message),
        }
    }

    pub fn code(mut self, code: impl Into<String>) -> Self {
        self.diag = self.diag.with_code(code);
        self
    }

    pub fn span(mut self, span: Span) -> Self {
        self.diag = self.diag.with_span(span);
        self
    }

    pub fn label(mut self, label: SpanLabel) -> Self {
        self.diag = self.diag.with_label(label);
        self
    }

    pub fn note(mut self, note: impl Into<String>) -> Self {
        self.diag = self.diag.with_note(note);
        self
    }

    pub fn help(mut self, help: impl Into<String>) -> Self {
        self.diag = self.diag.with_help(help);
        self
    }

    pub fn emit(self, file_mgr: &FileMgr) {
        self.diag.emit(file_mgr);
    }
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::file_mgr::FileMgr;

    fn setup() -> (FileMgr, Span) {
        let mut mgr = FileMgr::new();
        let id = mgr.add_memory_file(
            std::path::PathBuf::from("test.sv"),
            "module test;\n    logic x;\nendmodule".to_string(),
        );
        let span = Span::new(id, 7, 12); // "logic"
        (mgr, span)
    }

    #[test]
    fn test_diagnostic_creation() {
        let diag = Diagnostic::error("something went wrong")
            .with_code("E0001");

        assert_eq!(diag.level, DiagnosticLevel::Error);
        assert_eq!(diag.code, Some("E0001".to_string()));
        assert_eq!(diag.message, "something went wrong");
    }

    #[test]
    fn test_diagnostic_builder() {
        let (mgr, span) = setup();

        DiagnosticBuilder::new(DiagnosticLevel::Error, "type not found")
            .code("E0433")
            .span(span)
            .note("perhaps you meant `logic`")
            .help("import the correct type")
            .emit(&mgr);
    }
}
