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

//! Lex-phase error definitions
//!
//! Role: defines all error types the lex phase can produce.
//! Not responsible for: formatting, color output, diagnostic suggestions.
//! Error classification + context collection.

use crate::base::Span;
use crate::base::string_pool::StringId;

// ============================================================================
// LexError
// ============================================================================

/// Lex-phase error (pure data, no output logic)
#[derive(Debug, Clone)]
pub struct LexError {
    pub kind: LexErrorKind,
    pub span: Span,
    pub context: LexErrorContext,
}

/// Error context (aids diagnostics)
#[derive(Debug, Clone, Default)]
pub struct LexErrorContext {
    /// current token text being processed (if any)
    pub current_text: Option<StringId>,
    /// current line content
    pub line_content: Option<StringId>,
    /// additional position information
    pub secondary_span: Option<Span>,
    /// current file path
    pub file_path: Option<StringId>,
}

// ============================================================================
// LexErrorKind
// ============================================================================

#[derive(Debug, Clone)]
pub enum LexErrorKind {
    // ========================================================================
    // Character-related
    // ========================================================================
    /// Invalid character
    InvalidCharacter {
        char: char,
    },
    /// Unclosed string
    UnclosedString,
    /// Unclosed escaped identifier
    UnclosedEscapedIdentifier,
    /// Unclosed block comment
    UnclosedBlockComment,
    /// Unclosed macro call
    UnclosedMacroCall,
    /// Unclosed group (( { [)
    UnclosedGroup {
        expected: char,
    },

    // ========================================================================
    // Operator-related
    // ========================================================================
    /// Invalid operator (^^)
    InvalidOperator {
        operator: String,
    },

    // ========================================================================
    // Number-related
    // ========================================================================
    NumberParseError(NumberErrorKind),

    // ========================================================================
    // String-related
    // ========================================================================
    InvalidEscapeSequence {
        sequence: String,
    },
    InvalidEscapedIdentifier,
    InvalidSystemName,

    // ========================================================================
    // Preprocessing-related
    // ========================================================================
    /// Unknown preprocessor directive
    UnknownPreprocessorDirective {
        name: String,
    },
    /// Macro expansion depth exceeded
    MacroExpansionDepthExceeded {
        name: String,
    },
    /// Recursive macro definition
    MacroRecursiveDef {
        name: String,
    },
    /// Include file not found
    IncludeFileNotFound {
        path: String,
    },
    /// Mismatched conditional compilation (ifdef/else/endif)
    MismatchedConditionalCompilation,
    /// Preprocessor directive inside macro expansion
    PreprocessorDirectiveInMacro {
        directive: String,
    },
    UndefinedMacro {
        name: String,
    },
    MacroRedefined {
        name: String,
    },
    /// Macro expanded to an `include directive (unsupported, ignored)
    MacroExpandsToInclude {
        macro_name: String,
    },
    InvalidTimescale,

    // ========================================================================
    // General errors
    // ========================================================================
    /// Unexpected token
    UnexpectedToken {
        expected: Vec<String>,
        found: String,
    },
    /// Unterminated preprocessor directive
    UnterminatedPreprocessor,

    // ========================================================================
    // Version control
    // ========================================================================
    /// Unsupported language version
    UnsupportedVersion {
        version: String,
    },

    // ========================================================================
    // Macro-related
    // ========================================================================
    /// Macro argument count mismatch
    MacroArgCountMismatch {
        name: String,
        expected: usize,
        found: usize,
    },
    /// No macro parameters, arguments should not be present
    UnexpectedMacroArguments,
    /// Invalid macro argument
    InvalidMacroArgument,
    /// Unclosed macro argument
    MacroArgUnclosed,
    /// Invalid macro operator (`", `\``, etc.)
    InvalidMacroOperator {
        operator: String,
    },
    NestedMacroNotSupported,
}

// ============================================================================
// NumberErrorKind
// ============================================================================

#[derive(Debug, Clone)]
pub enum NumberErrorKind {
    /// Invalid number base (e.g., non-binary char after `'b`)
    InvalidBaseCharacter,
    /// Number too large (exceeds 64 bits)
    Overflow,
    /// Invalid real number format
    InvalidRealFormat,
    /// Invalid exponent format
    InvalidExponent,
    /// Unknown base (e.g., `'q`)
    UnknownBase,
    /// Number literal with unspecified width
    UnspecifiedWidth,
    /// Empty number base (no character after `'`)
    EmptyBase,
}

// ============================================================================
// LexError impl
// ============================================================================

impl LexError {
    pub fn new(kind: LexErrorKind, span: Span) -> Self {
        LexError { kind, span, context: LexErrorContext::default() }
    }

    pub fn with_context(mut self, context: LexErrorContext) -> Self {
        self.context = context;
        self
    }

    pub fn with_secondary(mut self, span: Span) -> Self {
        self.context.secondary_span = Some(span);
        self
    }

    pub fn with_current_text(mut self, text: impl Into<StringId>) -> Self {
        self.context.current_text = Some(text.into());
        self
    }

    pub fn with_line_content(mut self, content: impl Into<StringId>) -> Self {
        self.context.line_content = Some(content.into());
        self
    }

    pub fn with_file_path(mut self, path: impl Into<StringId>) -> Self {
        self.context.file_path = Some(path.into());
        self
    }

    /// Get a basic description of the error (for quick type overview)
    pub fn message(&self) -> String {
        match &self.kind {
            LexErrorKind::InvalidCharacter { char } => {
                format!("invalid character '{}'", char)
            }
            LexErrorKind::UnclosedString => {
                "unclosed string literal".to_string()
            }
            LexErrorKind::UnclosedEscapedIdentifier => {
                "unclosed escaped identifier".to_string()
            }
            LexErrorKind::UnclosedBlockComment => {
                "unclosed block comment".to_string()
            }
            LexErrorKind::UnclosedMacroCall => {
                "unclosed macro call".to_string()
            }
            LexErrorKind::UnclosedGroup { expected } => {
                format!("unclosed group, expected '{}'", expected)
            }
            LexErrorKind::InvalidOperator { operator } => {
                format!("invalid operator: {}", operator)
            }
            LexErrorKind::NumberParseError(kind) => match kind {
                NumberErrorKind::InvalidBaseCharacter => {
                    "invalid character in number literal".to_string()
                }
                NumberErrorKind::Overflow => {
                    "number literal too large".to_string()
                }
                NumberErrorKind::InvalidRealFormat => {
                    "invalid real number format".to_string()
                }
                NumberErrorKind::InvalidExponent => {
                    "invalid exponent in real number".to_string()
                }
                NumberErrorKind::UnknownBase => {
                    "unknown number base".to_string()
                }
                NumberErrorKind::UnspecifiedWidth => {
                    "unspecified width number literal".to_string()
                }
                NumberErrorKind::EmptyBase => "empty number base".to_string(),
            },
            LexErrorKind::InvalidEscapeSequence { sequence } => {
                format!("invalid escape sequence '{}' in string", sequence)
            }
            LexErrorKind::InvalidEscapedIdentifier => {
                "invalid escaped identifier preprocessor directive".to_string()
            }
            LexErrorKind::InvalidSystemName => {
                "invalid system command name".to_string()
            }
            LexErrorKind::UnknownPreprocessorDirective { name } => {
                format!("unknown preprocessor directive `{}`", name)
            }
            LexErrorKind::MacroExpansionDepthExceeded { name } => {
                format!("macro `{}` expansion depth exceeded", name)
            }
            LexErrorKind::MacroRecursiveDef { name } => {
                format!("recursive macro definition `{}`", name)
            }
            LexErrorKind::IncludeFileNotFound { path } => {
                format!("include file not found: {}", path)
            }
            LexErrorKind::MismatchedConditionalCompilation => {
                "mismatched conditional compilation (ifdef/else/endif)"
                    .to_string()
            }
            LexErrorKind::PreprocessorDirectiveInMacro { directive } => {
                format!(
                    "preprocessor directive `{}` inside macro expansion",
                    directive
                )
            }
            LexErrorKind::UndefinedMacro { name } => {
                format!(
                    "undefined macro directive `{}` inside macro expansion",
                    name
                )
            }
            LexErrorKind::MacroRedefined { name } => {
                format!("redefined macro directive `{}`", name)
            }
            LexErrorKind::MacroExpandsToInclude { macro_name } => {
                format!(
                    "macro `{}` expands to `include directive (ignored)",
                    macro_name
                )
            }
            LexErrorKind::InvalidTimescale => {
                "invalid `timescale format directive".to_string()
            }
            LexErrorKind::UnexpectedToken { expected, found } => {
                format!(
                    "unexpected token '{}', expected: {}",
                    found,
                    expected.join(" or ")
                )
            }
            LexErrorKind::UnterminatedPreprocessor => {
                "unterminated preprocessor directive".to_string()
            }
            LexErrorKind::UnsupportedVersion { version } => {
                format!("unsupported language version: {}", version)
            }
            LexErrorKind::MacroArgCountMismatch { name, expected, found } => {
                format!(
                    "macro argument count mismatch: expected {}, found {}, in {}",
                    expected, found, name
                )
            }
            LexErrorKind::UnexpectedMacroArguments => {
                "unexpected macro arguments".to_string()
            }
            LexErrorKind::InvalidMacroArgument => {
                "invalid macro argument".to_string()
            }
            LexErrorKind::MacroArgUnclosed => {
                "unclosed macro argument".to_string()
            }
            LexErrorKind::InvalidMacroOperator { operator } => {
                format!("invalid macro operator: {}", operator)
            }
            LexErrorKind::NestedMacroNotSupported => {
                "nested macro not supported".to_string()
            }
        }
    }

    /// Get error severity (for diagnostics)
    pub fn is_fatal(&self) -> bool {
        matches!(
            &self.kind,
            LexErrorKind::IncludeFileNotFound { .. }
                | LexErrorKind::UnterminatedPreprocessor
                | LexErrorKind::MismatchedConditionalCompilation
        )
    }
}

// ============================================================================
// LexError collector
// ============================================================================

/// Error collector (for the Lex phase)
#[derive(Debug, Clone, Default)]
pub struct LexErrorCollector {
    errors: Vec<LexError>,
    has_fatal: bool,
    count: usize,
}

impl LexErrorCollector {
    pub fn new() -> Self {
        LexErrorCollector { errors: Vec::new(), has_fatal: false, count: 0 }
    }

    pub fn push(&mut self, error: LexError) {
        if error.is_fatal() {
            self.has_fatal = true;
        }
        self.count += 1;
        self.errors.push(error);
    }

    pub fn extend(&mut self, errors: impl IntoIterator<Item = LexError>) {
        for error in errors {
            self.push(error);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.errors.is_empty()
    }

    pub fn has_fatal(&self) -> bool {
        self.has_fatal
    }

    pub fn len(&self) -> usize {
        self.errors.len()
    }

    pub fn iter(&self) -> impl Iterator<Item = &LexError> {
        self.errors.iter()
    }

    pub fn as_slice(&self) -> &[LexError] {
        &self.errors
    }

    pub fn into_errors(self) -> Vec<LexError> {
        self.errors
    }

    /// Merge two collectors
    pub fn merge(&mut self, other: LexErrorCollector) {
        self.extend(other.errors);
        self.has_fatal = self.has_fatal || other.has_fatal;
        self.count += other.count;
    }
}
