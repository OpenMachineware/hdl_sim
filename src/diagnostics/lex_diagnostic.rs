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

//! Lex-phase error to diagnostic conversion

use crate::base::string_pool::StringPool;
use crate::base::{Diagnostic, SpanLabel};
use crate::lex::error::{LexError, LexErrorKind, NumberErrorKind};

impl LexError {
    /// Convert LexError to diagnostic information
    pub fn to_diagnostic(&self, strings: &StringPool) -> Diagnostic {
        let mut diag = match &self.kind {
            LexErrorKind::InvalidCharacter { char } => {
                Diagnostic::error(format!("invalid character '{}'", char))
                    .with_note("SystemVerilog does not allow this character in this context")
            }

            LexErrorKind::UnclosedString => {
                Diagnostic::error("unclosed string literal")
                    .with_note("string must be terminated with a double quote (`\"`)")
                    .with_help("add a closing `\"` before the end of line")
            }

            LexErrorKind::UnclosedEscapedIdentifier => {
                Diagnostic::error("unclosed escaped identifier")
                    .with_note("escaped identifiers start with `\\` and end with a space")
                    .with_help("add a space after the identifier to close it")
            }

            LexErrorKind::UnclosedBlockComment => {
                Diagnostic::error("unclosed block comment")
                    .with_note("block comment started with `/*` but not closed with `*/`")
                    .with_help("add `*/` to close the comment")
            }

            LexErrorKind::UnclosedMacroCall => {
                Diagnostic::error("unclosed macro call")
                    .with_note("macro call must be properly terminated")
                    .with_help("check for missing parentheses or backticks")
            }

            LexErrorKind::UnclosedGroup { expected } => {
                Diagnostic::error(format!("unclosed group, expected '{}'", expected))
                    .with_note("group started with `(`, `{`, or `[` but not closed")
                    .with_help(format!("add closing '{}'", expected))
            }

            LexErrorKind::InvalidOperator { operator } => {
                Diagnostic::error(format!("invalid operator: {}", operator))
                    .with_note("check your operator")
                    .with_help(format!("operator '{}' is not supported", operator))
            }

            LexErrorKind::NumberParseError(kind) => match kind {
                NumberErrorKind::InvalidBaseCharacter => {
                    Diagnostic::error("invalid character in number literal")
                        .with_note("only valid digits for the specified base are allowed")
                        .with_help("check the number base and remove invalid characters")
                }
                NumberErrorKind::Overflow => {
                    Diagnostic::error("number literal too large")
                        .with_note("value exceeds 64-bit range")
                        .with_help("consider using a larger type or splitting the number")
                }
                NumberErrorKind::InvalidRealFormat => {
                    Diagnostic::error("invalid real number format")
                        .with_note("real numbers should be in the form `3.14` or `1.2e-5`")
                }
                NumberErrorKind::InvalidExponent => {
                    Diagnostic::error("invalid exponent in real number")
                        .with_note("exponent should be `e` or `E` followed by an optional sign and digits")
                }
                NumberErrorKind::UnknownBase => {
                    Diagnostic::error("unknown number base")
                        .with_note("valid bases are: `b` (binary), `o` (octal), `d` (decimal), `h` (hex)")
                        .with_help("use `'b`, `'o`, `'d`, or `'h` to specify base")
                }
                NumberErrorKind::UnspecifiedWidth => {
                    Diagnostic::warning("unspecified width number literal")
                        .with_note("width is unspecified, default width will be used")
                        .with_help("specify width like `8'b1010` for clarity")
                }
                NumberErrorKind::EmptyBase => {
                    Diagnostic::error("empty number base")
                        .with_note("found `'` but no base character")
                        .with_help("add a base character: `b`, `o`, `d`, or `h`")
                }
            },

            LexErrorKind::InvalidEscapeSequence { sequence } => {
                Diagnostic::error(format!("invalid escape sequence '{}' in string", sequence))
                    .with_note("valid escapes are: `\\n`, `\\t`, `\\r`, `\\\\`, `\\\"`, `\\'`")
            }

            LexErrorKind::InvalidEscapedIdentifier => {
                Diagnostic::error("invalid escaped identifier")
                    .with_note("valid escapes are: `\\n`, `\\t`, `\\r`, `\\\\`, `\\\"`, `\\'`, and so on")
            }

            LexErrorKind::InvalidSystemName => {
                Diagnostic::error("invalid system task or function name")
            }

            LexErrorKind::UnknownPreprocessorDirective { name } => {
                Diagnostic::error(format!("unknown preprocessor directive `{}`", name))
                    .with_note("preprocessor directives start with `` ` `` and must be defined")
                    .with_help("check for typos or use `define to define the macro")
            }

            LexErrorKind::MacroExpansionDepthExceeded { name } => {
                Diagnostic::error(format!("macro `{}` expansion depth exceeded", name))
                    .with_note("the macro is probably recursively expanding")
                    .with_help("check for recursive macro definitions")
            }

            LexErrorKind::MacroRecursiveDef { name } => {
                Diagnostic::error(format!("recursive macro definition `{}`", name))
                    .with_note("macro cannot be defined in terms of itself")
                    .with_help("remove the recursion or rename the macro")
            }

            LexErrorKind::IncludeFileNotFound { path } => {
                Diagnostic::error(format!("include file not found: {}", path))
                    .with_note("the file does not exist or is not accessible")
                    .with_help("check the file path and include search paths")
            }

            LexErrorKind::MismatchedConditionalCompilation => {
                Diagnostic::error("mismatched conditional compilation directives")
                    .with_note("`ifdef`, `elsif`, `else`, `endif` are not properly nested")
                    .with_help("check for missing or extra `endif` directives")
            }

            LexErrorKind::PreprocessorDirectiveInMacro { directive } => {
                Diagnostic::error(format!("preprocessor directive `{}` inside macro expansion", directive))
                    .with_note("preprocessor directives cannot be used inside macro bodies")
                    .with_help("move the directive outside the macro definition")
            }

            LexErrorKind::UndefinedMacro { name } => {
                Diagnostic::error(format!("preprocessor directive undefined macro `{}` inside macro expansion", name))
                    .with_note("preprocessor directives undefined macro")
            }

            LexErrorKind::MacroRedefined { name } => {
                Diagnostic::error(format!("preprocessor directive redefined macro `{}`", name))
                    .with_note("preprocessor directives redefined macro")
            }

            LexErrorKind::MacroExpandsToInclude { macro_name } => {
                Diagnostic::error(format!(
                    "macro `{}` expands to `include directive (ignored)",
                    macro_name
                ))
                    .with_note("`include inside macro expansion is not supported and will be treated as plain text")
                    .with_help("move the `include directive outside the macro definition")
            }

            LexErrorKind::InvalidTimescale => {
                Diagnostic::error("invalid `timescale format directive")
                    .with_help("check your `timescale command")
            }

            LexErrorKind::UnexpectedToken { expected, found } => {
                Diagnostic::error(format!("unexpected token '{}'", found))
                    .with_note(format!("expected: {}", expected.join(" or ")))
                    .with_help("check the syntax")
            }

            LexErrorKind::UnterminatedPreprocessor => {
                Diagnostic::error("unterminated preprocessor directive")
                    .with_note("preprocessor directive is incomplete")
                    .with_help("check for missing newline or invalid characters")
            }

            LexErrorKind::UnsupportedVersion { version } => {
                Diagnostic::error(format!("unsupported language version: {}", version))
                    .with_note("the specified language version is not supported")
                    .with_help("use a supported version (e.g., `1800-2012`, `1800-2017`)")
            }

            LexErrorKind::MacroArgCountMismatch { name, expected, found } => {
                Diagnostic::error(format!("macro argument count mismatch: expected {}, found {} in {}", expected, found, name))
                    .with_note("the number of arguments does not match the macro definition")
                    .with_help("check the macro definition and call")
            }

            LexErrorKind::UnexpectedMacroArguments => {
                Diagnostic::error("unexpected macro arguments")
                    .with_note("macro argument is unexpected")
                    .with_help("check the macro arguments")
            }

            LexErrorKind::InvalidMacroArgument => {
                Diagnostic::error("invalid macro argument")
                    .with_note("macro argument is invalid")
                    .with_help("check the macro argument")
            }

            LexErrorKind::MacroArgUnclosed => {
                Diagnostic::error("unclosed macro argument")
                    .with_note("macro argument is missing closing delimiter")
                    .with_help("check the macro call for missing parentheses or commas")
            }

            LexErrorKind::InvalidMacroOperator { operator } => {
                Diagnostic::error(format!("invalid macro operator: {}", operator))
                    .with_note("valid macro operators are: `\"`, `\\\"`, and `\\``")
                    .with_help("check the macro usage")
            }

            LexErrorKind::NestedMacroNotSupported => {
                Diagnostic::error("nested macro not supported")
                    .with_note("check the macro")
            }
        };

        // add Span
        diag = diag.with_span(self.span);

        // if there is a secondary Span
        if let Some(secondary) = self.context.secondary_span {
            diag = diag.with_label(SpanLabel::secondary(
                secondary,
                "related location",
            ));
        }

        // add current text context
        if let Some(text) = &self.context.current_text {
            diag = diag.with_note(format!("near: `{}`", strings.get(*text)));
        }

        // add file path
        if let Some(path) = &self.context.file_path {
            diag = diag.with_note(format!("in file: {}", strings.get(*path)));
        }

        diag
    }
}

/// Batch convert errors
pub fn convert_lex_errors(
    errors: Vec<LexError>,
    strings: &StringPool,
) -> Vec<Diagnostic> {
    errors.into_iter().map(|e| e.to_diagnostic(strings)).collect()
}
