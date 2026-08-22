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

//! Diagnostic emitter
//!
//! Unified collection and output of Lex, Parser, and Sema phase errors

use crate::base::{SourceDb, StringPool};
use crate::lex::LexError;
use crate::parser::ParserError;
use crate::sema::SemaError;

/// Diagnostic emitter
///
/// Collects errors from all phases and outputs them in a unified way
pub struct DiagnosticEmitter<'a> {
    db: &'a SourceDb,
    string_pool: &'a StringPool,
    has_errors: bool,
    error_count: usize,
    warning_count: usize,
}

impl<'a> DiagnosticEmitter<'a> {
    pub fn new(db: &'a SourceDb, string_pool: &'a StringPool) -> Self {
        DiagnosticEmitter {
            db,
            string_pool,
            has_errors: false,
            error_count: 0,
            warning_count: 0,
        }
    }

    // ========================================================================
    // Error emission
    // ========================================================================

    pub fn emit_lex_error(&mut self, error: &LexError) {
        self.has_errors = true;
        self.error_count += 1;
        let diag = error.to_diagnostic(self.string_pool);
        diag.emit(self.db);
    }

    pub fn emit_lex_errors(&mut self, errors: &[LexError]) {
        for error in errors {
            self.emit_lex_error(error);
        }
    }

    pub fn emit_lex_errors_collector(
        &mut self,
        collector: &crate::lex::LexErrorCollector,
    ) {
        for error in collector.iter() {
            self.emit_lex_error(error);
        }
    }

    pub fn emit_parser_error(&mut self, error: &ParserError) {
        self.has_errors = true;
        self.error_count += 1;
        let diag = error.to_diagnostic(self.string_pool);
        diag.emit(self.db);
    }

    pub fn emit_parser_errors(&mut self, errors: &[ParserError]) {
        for error in errors {
            self.emit_parser_error(error);
        }
    }

    pub fn emit_parser_errors_collector(
        &mut self,
        collector: &crate::parser::error::ParserErrorCollector,
    ) {
        for error in collector.iter() {
            self.emit_parser_error(error);
        }
    }

    pub fn emit_sema_error(&mut self, error: &SemaError) {
        self.has_errors = true;
        self.error_count += 1;
        let diag = error.to_diagnostic();
        diag.emit(self.db);
    }

    pub fn emit_sema_errors(&mut self, errors: &[SemaError]) {
        for error in errors {
            self.emit_sema_error(error);
        }
    }

    pub fn emit_sema_errors_collector(
        &mut self,
        collector: &crate::sema::SemaErrorCollector,
    ) {
        for error in collector.iter() {
            self.emit_sema_error(error);
        }
    }

    // ========================================================================
    // Status queries
    // ========================================================================

    /// Whether there were any errors
    pub fn has_errors(&self) -> bool {
        self.has_errors
    }

    /// Number of errors
    pub fn error_count(&self) -> usize {
        self.error_count
    }

    /// Number of warnings
    pub fn warning_count(&self) -> usize {
        self.warning_count
    }

    /// Reset state
    pub fn reset(&mut self) {
        self.has_errors = false;
        self.error_count = 0;
        self.warning_count = 0;
    }

    /// Print statistics summary
    pub fn emit_summary(&self) {
        if self.error_count > 0 {
            eprintln!(
                "{}",
                crate::base::StyledString::styled(
                    format!(
                        "Compilation failed: {} errors, {} warnings",
                        self.error_count, self.warning_count
                    ),
                    crate::base::Style::error()
                )
            );
        } else if self.warning_count > 0 {
            eprintln!(
                "{}",
                crate::base::StyledString::styled(
                    format!(
                        "Compilation successful with {} warnings",
                        self.warning_count
                    ),
                    crate::base::Style::warning()
                )
            );
        } else {
            eprintln!("Compilation successful");
        }
    }
}
