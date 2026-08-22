// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu & HDLSim Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later
//
// This file is part of hdl_sim.
//
// hdl_sim is free software: you can redistribute it and/or modify
// it under the terms of the GNU Affero General Public License as
// published by the Free Software Foundation, either version 3 of
// the License, or (at your option) any later version.
//
// hdl_sim is also available under a commercial license.
// See COMMERCIAL-LICENSE.md for details.
// For commercial licensing inquiries, please contact the author.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
// GNU Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! Diagnostic system - user-facing error reporting
//!
//! Inspired by rustc style, with restrained use of color

use crate::base::color::{Style, StyledString};
use crate::base::source_db::SourceDb;
use crate::base::span::Span;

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
        SpanLabel { span, label: label.into(), primary: true }
    }

    pub fn secondary(span: Span, label: impl Into<String>) -> Self {
        SpanLabel { span, label: label.into(), primary: false }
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

    pub fn emit(&self, db: &SourceDb) {
        self.emit_internal(db, "");
    }

    fn emit_internal(&self, db: &SourceDb, indent: &str) {
        // header line
        let header = self.format_header();
        eprintln!("{}{}", indent, header);

        // primary Span
        if let Some(span) = &self.primary_span {
            self.emit_span(db, span, indent);
        }

        // extra Span labels
        for label in &self.span_labels {
            if !label.primary {
                self.emit_span_label(db, label, indent);
            }
        }

        // notes
        for note in &self.notes {
            let note_str = StyledString::styled(
                format!(
                    "{} {}",
                    StyledString::styled("note:", Style::note()).to_string(),
                    note
                ),
                Style::new(),
            );
            eprintln!("{}{}", indent, note_str);
        }

        // help messages
        for help in &self.helps {
            let help_str = StyledString::styled(
                format!(
                    "{} {}",
                    StyledString::styled("help:", Style::help()).to_string(),
                    help
                ),
                Style::new(),
            );
            eprintln!("{}{}", indent, help_str);
        }

        // suggestions
        for suggestion in &self.suggestions {
            eprintln!("{}{}", indent, self.format_suggestion(suggestion, db));
        }

        // child diagnostics
        for child in &self.children {
            child.emit_internal(db, &format!("{}  ", indent));
        }
    }

    fn format_header(&self) -> String {
        let icon = self.level.icon();
        let label =
            StyledString::styled(self.level.label(), self.level.style());

        let code =
            self.code.as_ref().map(|c| format!("[{}]", c)).unwrap_or_default();

        let msg = StyledString::styled(&self.message, Style::new());

        if icon.is_empty() {
            format!("{} {}{} {}", icon, label, code, msg)
        } else {
            format!("{} {}{}", label, code, msg)
        }
    }

    fn emit_span(&self, db: &SourceDb, span: &Span, indent: &str) {
        if !span.is_valid() || !db.file(span.file).is_some() {
            return;
        }

        let file_name = span.file_display_name(db).unwrap_or("<unknown>");
        let (line, col) = span.line_col(db).unwrap_or((0, 0));

        let loc = StyledString::styled(
            format!(" --> {}:{}:{}", file_name, line + 1, col + 1),
            Style::location(),
        );
        eprintln!("{}{}", indent, loc);
        eprintln!("{}  |", indent);

        if let Some(line_content) = span.line_content(db) {
            let line_num =
                StyledString::styled(format!("{} |", line + 1), Style::new());
            eprintln!("{}  {}", indent, line_num);

            // highlight the current line
            let content = StyledString::styled(line_content, Style::new());
            eprintln!("{}  {} {}", indent, line_num, content);
        }

        // underline marker
        let start_col = span.start_col(db).unwrap_or(0);
        let len = span.len().min(80); // cap length to prevent overflow
        let indent_str = " ".repeat(start_col + 4);
        let underline = "^".repeat(len);

        let mark = StyledString::styled(underline, self.level.style());
        eprintln!("{}{}{}", indent, indent_str, mark);
        eprintln!("{}  |", indent);
    }

    fn emit_span_label(&self, db: &SourceDb, label: &SpanLabel, indent: &str) {
        if !label.span.is_valid() {
            return;
        }

        let (_line, _col) = label.span.line_col(db).unwrap_or((0, 0));
        let start_col = label.span.start_col(db).unwrap_or(0);
        let indent_str = " ".repeat(start_col + 4);
        let dash = "-".repeat(label.span.len().min(40));

        let mark = StyledString::styled(
            format!("{}{} {}", indent_str, dash, label.label),
            Style::note(),
        );
        eprintln!("{}  {}", indent, mark);
    }

    fn format_suggestion(
        &self,
        suggestion: &Suggestion,
        _db: &SourceDb,
    ) -> String {
        let label = StyledString::styled("suggestion:", Style::suggestion());
        let repl = StyledString::styled(&suggestion.replacement, Style::code());

        format!("{} {} → {}", label, repl, suggestion.label)
    }
}

// ============================================================================
// DiagnosticBuilder - builder pattern
// ============================================================================

pub struct DiagnosticBuilder {
    diag: Diagnostic,
}

impl DiagnosticBuilder {
    pub fn new(level: DiagnosticLevel, message: impl Into<String>) -> Self {
        DiagnosticBuilder { diag: Diagnostic::new(level, message) }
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

    pub fn emit(self, db: &SourceDb) {
        self.diag.emit(db);
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::source_db::SourceDb;

    fn setup() -> (SourceDb, Span) {
        let mut db = SourceDb::new();
        let id = db.add_memory_file(
            std::path::PathBuf::from("test.sv"),
            "module test;\n    logic x;\nendmodule".to_string(),
        );
        let span = Span::new(id, 7, 12); // "logic"
        (db, span)
    }

    #[test]
    fn test_diagnostic_creation() {
        let diag = Diagnostic::error("something went wrong").with_code("E0001");

        assert_eq!(diag.level, DiagnosticLevel::Error);
        assert_eq!(diag.code, Some("E0001".to_string()));
        assert_eq!(diag.message, "something went wrong");
    }

    #[test]
    fn test_diagnostic_builder() {
        let (db, span) = setup();

        DiagnosticBuilder::new(DiagnosticLevel::Error, "type not found")
            .code("E0433")
            .span(span)
            .note("perhaps you meant `logic`")
            .help("import the correct type")
            .emit(&db);
    }
}
