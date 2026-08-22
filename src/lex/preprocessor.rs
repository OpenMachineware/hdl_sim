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

//! SystemVerilog preprocessor
//!
//! Responsibility: pure text scanning that recognizes preprocessor units,
//! corresponding to the preprocessing rules of SV-2017 chapter 22.
//! All semantic decisions (such as `timescale validity and
//! `default_nettype values) are deferred to the Parser/Checker.
use crate::base::{Span, SymbolId, SymbolKind, SymbolPool};
use crate::lex::{CharStream, LexError, LexErrorCollector, LexErrorKind};
use rustc_hash::FxHashMap;
use std::marker::PhantomData;
use std::path::PathBuf;

// ============================================================================
// Macro definition
// ============================================================================
#[derive(Debug, Clone)]
pub struct MacroDef {
    pub name: SymbolId,
    pub body: String,
    pub params: Vec<SymbolId>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct MacroCall {
    pub name: SymbolId,
    pub args: Vec<String>,
    pub span: Span,
}

// ============================================================================
// Conditional compilation
// ============================================================================
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IfdefState {
    Active,
    Inactive,
    BranchTaken,
}

#[derive(Debug, Clone)]
struct IfdefStackEntry {
    state: IfdefState,
    parent_active: bool, // active state of the enclosing block when entering this conditional block
    branch_taken: bool, // whether this conditional block already has an active branch
    #[allow(dead_code)]
    span: Span,
}

// ============================================================================
// Preprocessing result
// ============================================================================
#[derive(Debug, Clone)]
pub enum PreprocessResult {
    /// Ordinary text, tokenized by the Lexer
    Text(String, Span),
    /// Macro call, dispatched for expansion by LexToken
    MacroCall(MacroCall),
    /// `include directive, handled by LexToken for file switching
    Include(PathBuf, Span),
    /// End of file reached
    Eof,
    /// Preprocessing error, collected by LexToken
    Error(LexError),
}

// ============================================================================
// Macro expansion stack: detects recursive macro expansion
// ============================================================================
#[derive(Debug, Clone)]
pub struct MacroExpansionState {
    pub stack: Vec<SymbolId>,
    /// Maximum macro expansion depth; exceeding this reports an error
    /// (corresponds to the recursion limit in SV-2017 section 22.5.2)
    pub max_depth: usize,
}

impl MacroExpansionState {
    pub fn new() -> Self {
        Self { stack: Vec::new(), max_depth: 50 }
    }
    pub fn push(&mut self, id: SymbolId) {
        self.stack.push(id);
    }
    pub fn pop(&mut self) {
        self.stack.pop();
    }
    pub fn is_in_expansion(&self) -> bool {
        !self.stack.is_empty()
    }
    pub fn is_overflow(&self) -> bool {
        self.stack.len() >= self.max_depth
    }
}

// ============================================================================
// Preprocessor: pure scanner, no semantic state
// ============================================================================
pub struct Preprocessor<'a> {
    /// Set of defined macros, corresponds to the macro definition rules
    /// of SV-2017 section 22.5
    macros: FxHashMap<SymbolId, MacroDef>,
    /// Conditional compilation stack, corresponds to the conditional
    /// compilation rules of SV-2017 section 22.6
    ifdef_stack: Vec<IfdefStackEntry>,
    /// Whether the current conditional compilation branch is active
    active: bool,
    /// Macro expansion stack: detects directly recursive macros (e.g.
    /// `define A `A), corresponds to the recursion limit in SV-2017
    /// section 22.5.2
    pub(crate) expansion: MacroExpansionState,
    /// Errors collected during the preprocessing phase
    errors: LexErrorCollector,
    /// Explicit lifetime binding, ensures the Preprocessor lifetime does
    /// not exceed the SymbolPool
    _marker: PhantomData<&'a ()>,
}

impl<'a> Preprocessor<'a> {
    pub fn new() -> Self {
        Preprocessor {
            macros: FxHashMap::default(),
            ifdef_stack: Vec::new(),
            active: true,
            expansion: MacroExpansionState::new(),
            errors: LexErrorCollector::new(),
            _marker: PhantomData,
        }
    }

    /// Take the errors collected during the preprocessing phase; they are
    /// merged in the upper-layer LexToken
    pub fn take_errors(&mut self) -> Vec<LexError> {
        std::mem::take(&mut self.errors).into_errors()
    }

    // ========================================================================
    // Main entry: only scans the character stream and recognizes
    // preprocessor units
    // ========================================================================
    pub fn next(
        &mut self,
        stream: &mut CharStream<'a>,
        symbols: &mut SymbolPool<'a>,
    ) -> PreprocessResult {
        stream.skip_whitespace();
        if stream.is_eof() {
            return PreprocessResult::Eof;
        }

        // ==================== Inactive branch: single pass, no loop =========
        // Core rule: the inactive branch only skips content and produces no
        // valid text/Token.
        // Each call processes only one character or one `directive, then
        // returns empty text and lets the upper layer continue driving.
        if !self.active {
            // Case 1: encounter a directive starting with `
            if let Some('`') = stream.peek_char() {
                let backtick_pos = stream.pos();
                stream.next_char(); // consume the `
                let directive = self.read_identifier(stream);

                match directive {
                    // Conditional compilation directive: use the already-read
                    // directive name directly, no rollback
                    "ifdef" | "ifndef" | "elsif" | "else" | "endif" => {
                        // Do not roll back; use the existing directive directly
                        let span = Span::new(
                            stream.file_id(),
                            backtick_pos, // start from `
                            stream.pos(), // up to the end of the directive name
                        );
                        let res = self
                            .handle_directive(stream, symbols, directive, span);
                        return res;
                    }
                    // Non-conditional-compilation directive (`define/`include
                    // etc.): skip the whole line
                    _ => {
                        self.skip_to_line_end(stream);
                        stream.skip_whitespace();
                        // Return empty text and let the upper layer call next
                        // again to advance the scan
                        let span = Span::new(
                            stream.file_id(),
                            stream.pos(),
                            stream.pos(),
                        );
                        return PreprocessResult::Text(String::new(), span);
                    }
                }
            } else {
                // Case 2: ordinary character, skip and consume it
                stream.next_char();
                let span =
                    Span::new(stream.file_id(), stream.pos(), stream.pos());
                return PreprocessResult::Text(String::new(), span);
            }
        }

        // ==================== Active branch ====================
        // Recognize the preprocessor directive start symbol `
        if let Some('`') = stream.peek_char() {
            stream.next_char();
            let directive = self.read_identifier(stream);

            // Compute the correct span: from ` to the end of the directive
            // name
            let start = stream.pos() - directive.len() - 1; // -1 is the `
            let span = Span::new(stream.file_id(), start, stream.pos());

            return self.handle_directive(stream, symbols, directive, span);
        }

        // Ordinary text: read until the next `
        let start = stream.pos();
        while let Some(ch) = stream.peek_char() {
            if ch == '`' {
                break;
            }
            stream.next_char();
        }

        let end = stream.pos();
        let span = Span::new(stream.file_id(), start, end);
        let text = stream.get_content_slice(start, end).to_string();
        PreprocessResult::Text(text, span)
    }

    // ========================================================================
    // Directive dispatch: all core SV preprocessor directives are kept
    // ========================================================================
    fn handle_directive(
        &mut self,
        stream: &mut CharStream<'a>,
        symbols: &mut SymbolPool<'a>,
        name: &str,
        span: Span,
    ) -> PreprocessResult {
        let result = match name {
            "define" => self.handle_define(stream, symbols, span),
            "undef" => self.handle_undef(stream, symbols, span),
            "ifdef" => self.handle_ifdef(stream, symbols, span),
            "ifndef" => self.handle_ifndef(stream, symbols, span),
            "elsif" => self.handle_elsif(stream, symbols, span),
            "else" => self.handle_else(stream, span),
            "endif" => self.handle_endif(stream, span),
            "include" => self.handle_include(stream, span),
            "timescale" => self.handle_timescale(stream, span),
            "default_nettype" => self.handle_default_nettype(stream, span),
            "resetall" => self.handle_resetall(stream, span),
            "celldefine" => self.handle_celldefine(stream, span),
            "endcelldefine" => self.handle_endcelldefine(stream, span),
            "unconnected_drive" => self.handle_unconnected_drive(stream, span),
            "nounconnected_drive" => {
                self.handle_nounconnected_drive(stream, span)
            }
            "pragma" => self.handle_pragma(stream, span),
            "line" => self.handle_line(stream, span),
            "begin_keywords" | "end_keywords" => {
                self.handle_keywords(stream, span)
            }
            _ => self.handle_unknown_or_macro(stream, symbols, name, span),
        };

        // The handler already processed skip_to_line_end, so nothing more
        // is needed here
        result
    }

    // ========================================================================
    // Inactive-branch guard: reduces the repeated patterns in the handlers
    // ========================================================================
    fn skip_if_inactive(
        &self,
        stream: &mut CharStream<'a>,
        span: Span,
    ) -> Option<PreprocessResult> {
        if !self.active {
            self.skip_to_line_end(stream);
            return Some(PreprocessResult::Text(String::new(), span));
        }
        None
    }

    // ========================================================================
    // Macro definition: corresponds to the macro definition rules of
    // SV-2017 section 22.5
    // ========================================================================
    fn handle_define(
        &mut self,
        stream: &mut CharStream<'a>,
        symbols: &mut SymbolPool<'a>,
        span: Span,
    ) -> PreprocessResult {
        if let Some(result) = self.skip_if_inactive(stream, span) {
            return result;
        }
        stream.skip_whitespace();

        let name = self.read_identifier(stream);
        // First look up an existing symbol; reuse it if present (report
        // redefinition), otherwise create a new one
        let sym = match symbols.lookup_no_intern(&name) {
            Some(existing) => existing,
            None => symbols.create_symbol(&name, SymbolKind::Macro),
        };

        // Check for redefinition
        if self.macros.contains_key(&sym) {
            return PreprocessResult::Error(LexError::new(
                LexErrorKind::MacroRedefined { name: name.to_string() },
                span,
            ));
        }

        // Parse the parameter list
        let mut params = Vec::new();
        if stream.peek_char() == Some('(') {
            stream.next_char();
            while let Some(ch) = stream.peek_char() {
                if ch == ')' {
                    stream.next_char();
                    break;
                }
                stream.skip_whitespace();
                let param = self.read_identifier(stream);
                params
                    .push(symbols.create_symbol(&param, SymbolKind::Variable));
                if stream.peek_char() == Some(',') {
                    stream.next_char();
                }
            }
        }

        let body = self.read_to_line_end(stream);

        // Detect self-recursive macro definitions (e.g. `define A `A)
        let self_ref = format!("`{}", name);
        if body.contains(&self_ref) {
            self.errors.push(LexError::new(
                LexErrorKind::MacroRecursiveDef { name: name.to_string() },
                span,
            ));
        }

        self.macros.insert(sym, MacroDef { name: sym, body, params, span });
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_undef(
        &mut self,
        stream: &mut CharStream<'a>,
        symbols: &mut SymbolPool<'a>,
        span: Span,
    ) -> PreprocessResult {
        if let Some(result) = self.skip_if_inactive(stream, span) {
            return result;
        }

        // Read the macro name
        stream.skip_whitespace();
        let name = self.read_identifier(stream);
        // Look up an existing symbol (do not create)
        if let Some(sym) = symbols.lookup_no_intern(&name) {
            self.macros.remove(&sym);
        }
        // Even if not found, SV allows silently ignoring it
        // Advance the stream to the line end (critical! Otherwise `FOO
        // would be treated as an ordinary token)
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    // ========================================================================
    // Conditional compilation: corresponds to the conditional compilation
    // rules of SV-2017 section 22.6
    // ========================================================================
    fn handle_ifdef(
        &mut self,
        stream: &mut CharStream<'a>,
        symbols: &mut SymbolPool<'a>,
        span: Span,
    ) -> PreprocessResult {
        stream.skip_whitespace();
        let name = self.read_identifier(stream);
        let sym = symbols.create_symbol(&name, SymbolKind::Macro);
        let exists = self.macros.contains_key(&sym);
        let branch_active = self.active && exists;
        let new_state = if branch_active {
            IfdefState::Active
        } else {
            IfdefState::Inactive
        };
        self.ifdef_stack.push(IfdefStackEntry {
            state: new_state,
            parent_active: self.active, // save the enclosing state on entry
            branch_taken: branch_active, // current branch active means it is occupied
            span,
        });
        self.active = branch_active;
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_ifndef(
        &mut self,
        stream: &mut CharStream<'a>,
        symbols: &mut SymbolPool<'a>,
        span: Span,
    ) -> PreprocessResult {
        stream.skip_whitespace();
        let name = self.read_identifier(stream);
        let sym = symbols.create_symbol(&name, SymbolKind::Macro);
        let exists = self.macros.contains_key(&sym);
        let branch_active = self.active && !exists;
        let new_state = if branch_active {
            IfdefState::Active
        } else {
            IfdefState::Inactive
        };
        self.ifdef_stack.push(IfdefStackEntry {
            state: new_state,
            parent_active: self.active,
            branch_taken: branch_active,
            span,
        });
        self.active = branch_active;
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_elsif(
        &mut self,
        stream: &mut CharStream<'a>,
        symbols: &mut SymbolPool<'a>,
        span: Span,
    ) -> PreprocessResult {
        stream.skip_whitespace();
        if self.ifdef_stack.is_empty() {
            // mismatched `elsif without matching `ifdef/`ifndef
            self.errors.push(LexError::new(
                LexErrorKind::MismatchedConditionalCompilation,
                span,
            ));
            self.skip_to_line_end(stream);
            return PreprocessResult::Text(String::new(), span);
        }
        let name = self.read_identifier(stream);
        let sym = symbols.create_symbol(&name, SymbolKind::Macro);
        let exists = self.macros.contains_key(&sym);
        if let Some(last) = self.ifdef_stack.last_mut() {
            // Consider `elsif only when the current level is active
            if last.branch_taken {
                self.active = false;
            } else if last.parent_active && exists {
                last.branch_taken = true;
                last.state = IfdefState::BranchTaken;
                self.active = true;
            } else {
                self.active = false;
            }
        }
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_else(
        &mut self,
        stream: &mut CharStream<'a>,
        span: Span,
    ) -> PreprocessResult {
        if self.ifdef_stack.is_empty() {
            // mismatched `else without matching `ifdef/`ifndef
            self.errors.push(LexError::new(
                LexErrorKind::MismatchedConditionalCompilation,
                span,
            ));
            self.skip_to_line_end(stream);
            return PreprocessResult::Text(String::new(), span);
        }
        if let Some(last) = self.ifdef_stack.last_mut() {
            // Process `else only when the current level is active
            // If the current level is inactive, `else must also stay
            // inactive
            if last.branch_taken {
                // A branch is already active; `else is forced inactive
                self.active = false;
            } else if last.parent_active {
                // The enclosing level was active and no branch is occupied;
                // `else is active and marked
                last.branch_taken = true;
                // Compatible with the original state enum
                last.state = IfdefState::BranchTaken;
                self.active = true;
            } else {
                // Current level inactive, `else is also inactive
                self.active = false;
            }
        }
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_endif(
        &mut self,
        stream: &mut CharStream<'a>,
        span: Span,
    ) -> PreprocessResult {
        if self.ifdef_stack.pop().is_none() {
            // mismatched `endif without matching `ifdef/`ifndef
            self.errors.push(LexError::new(
                LexErrorKind::MismatchedConditionalCompilation,
                span,
            ));
        }
        // Restore the enclosing active state at the top of the stack; if the
        // stack is empty, default to active
        self.active = self.ifdef_stack.last().map_or(true, |e| e.parent_active);
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    // ========================================================================
    // Include: corresponds to the `include rules of SV-2017 section 22.4
    // ========================================================================
    fn handle_include(
        &mut self,
        stream: &mut CharStream<'a>,
        span: Span,
    ) -> PreprocessResult {
        if let Some(result) = self.skip_if_inactive(stream, span) {
            return result;
        }

        // Skip the `include keyword and whitespace
        self.read_identifier(stream);
        stream.skip_whitespace();
        // Parse the filename
        let filename = if stream.peek_char() == Some('"') {
            stream.next_char();
            let fname_start = stream.pos();
            while let Some(ch) = stream.peek_char() {
                if ch == '"' {
                    break;
                }
                stream.next_char();
            }
            let fname_end = stream.pos();
            stream.next_char();
            let name = stream
                .get_content_slice(fname_start, fname_end)
                .trim()
                .to_string();
            name
        } else {
            let name = self.read_identifier(stream).trim().to_string();
            name
        };

        self.skip_to_line_end(stream);
        PreprocessResult::Include(PathBuf::from(filename), span)
    }

    // ========================================================================
    // Compiler directives: all kept, correspond to the rules of SV-2017
    // sections 22.8 to 22.16
    // ========================================================================
    fn handle_timescale(
        &mut self,
        stream: &mut CharStream<'a>,
        span: Span,
    ) -> PreprocessResult {
        // Corresponds to the `timescale directive rules of SV-2017 section
        // 22.7
        if let Some(result) = self.skip_if_inactive(stream, span) {
            return result;
        }
        stream.skip_whitespace();

        // Read the entire line at once (not including the newline)
        // This way the Lexer never sees `1ps/1ps`
        let content = self.read_to_line_end(stream);

        // Lexical check: must contain '/'
        // This is the minimal responsibility of the preprocessor: check the
        // directive format skeleton
        if !content.contains('/') {
            return PreprocessResult::Error(LexError::new(
                LexErrorKind::InvalidTimescale,
                span,
            ));
        }

        // Consume the newline
        if stream.peek_char() == Some('\n') {
            stream.next_char();
        }

        // Content validity (whether 1ps/1ps is valid) is left to the Parser
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_default_nettype(
        &mut self,
        stream: &mut CharStream<'a>,
        span: Span,
    ) -> PreprocessResult {
        // Corresponds to the `default_nettype directive rules of SV-2017
        // section 22.8
        if let Some(result) = self.skip_if_inactive(stream, span) {
            return result;
        }

        #[allow(unused_variables)]
        let nettype = self.read_identifier(stream);
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_resetall(
        &mut self,
        stream: &mut CharStream<'a>,
        span: Span,
    ) -> PreprocessResult {
        // Corresponds to the `resetall directive rules of SV-2017 section
        // 22.9
        if let Some(result) = self.skip_if_inactive(stream, span) {
            return result;
        }

        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_celldefine(
        &mut self,
        stream: &mut CharStream<'a>,
        span: Span,
    ) -> PreprocessResult {
        // Corresponds to the `celldefine directive rules of SV-2017 section
        // 22.10
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_endcelldefine(
        &mut self,
        stream: &mut CharStream<'a>,
        span: Span,
    ) -> PreprocessResult {
        // Corresponds to the `endcelldefine directive rules of SV-2017
        // section 22.10
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_unconnected_drive(
        &mut self,
        stream: &mut CharStream<'a>,
        span: Span,
    ) -> PreprocessResult {
        // Corresponds to the `unconnected_drive directive rules of SV-2017
        // section 22.11
        if let Some(result) = self.skip_if_inactive(stream, span) {
            return result;
        }

        #[allow(unused_variables)]
        let drive = self.read_identifier(stream);
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_nounconnected_drive(
        &mut self,
        stream: &mut CharStream<'a>,
        span: Span,
    ) -> PreprocessResult {
        // Corresponds to the `nounconnected_drive directive rules of SV-2017
        // section 22.11
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_pragma(
        &mut self,
        stream: &mut CharStream<'a>,
        span: Span,
    ) -> PreprocessResult {
        // Corresponds to the `pragma directive rules of SV-2017 section 22.12
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_line(
        &mut self,
        stream: &mut CharStream<'a>,
        span: Span,
    ) -> PreprocessResult {
        // Corresponds to the `line directive rules of SV-2017 section 22.13
        let _line_num = self.read_identifier(stream);
        if let Some(_filename) = self.read_string(stream) {}
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_keywords(
        &mut self,
        stream: &mut CharStream<'a>,
        span: Span,
    ) -> PreprocessResult {
        // Corresponds to the `begin_keywords/`end_keywords directive rules
        // of SV-2017 section 22.14
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    // ========================================================================
    // Macro call / unknown directive handling
    // ========================================================================
    fn handle_unknown_or_macro(
        &mut self,
        stream: &mut CharStream<'a>,
        symbols: &mut SymbolPool<'a>,
        name: &str,
        span: Span,
    ) -> PreprocessResult {
        // First look up an existing symbol; do not create a new one
        let sym = match symbols.lookup_no_intern(name) {
            Some(id) => id,
            None => {
                // Undefined symbol; still skip to the line end to avoid
                // affecting subsequent parsing
                self.skip_to_line_end(stream);
                // The symbol does not even exist, so it is definitely an
                // undefined macro
                return PreprocessResult::Error(LexError::new(
                    LexErrorKind::UndefinedMacro { name: name.to_string() },
                    span,
                ));
            }
        };

        // Parse the macro arguments
        let mut args = Vec::new();
        let mut found_closing_paren = false;

        if stream.peek_char() == Some('(') {
            stream.next_char(); // consume (
            while let Some(ch) = stream.peek_char() {
                if ch == ')' {
                    stream.next_char();
                    found_closing_paren = true;
                    break;
                }
                let arg = self.read_macro_arg(stream);
                args.push(arg);
                if stream.peek_char() == Some(',') {
                    stream.next_char();
                }
            }
            // Detect an unclosed macro call ( ( exists but ) is missing)
            if !found_closing_paren {
                return PreprocessResult::Error(LexError::new(
                    LexErrorKind::UnclosedMacroCall,
                    span,
                ));
            }
        }

        // Check whether it is a defined macro
        let exists = self.macros.contains_key(&sym);

        if exists {
            // Check the macro expansion depth to prevent infinite recursion
            if self.expansion.is_overflow() {
                return PreprocessResult::Error(LexError::new(
                    LexErrorKind::MacroExpansionDepthExceeded {
                        name: name.to_string(),
                    },
                    span,
                ));
            }
            self.expansion.push(sym);
            PreprocessResult::MacroCall(MacroCall { name: sym, args, span })
        } else {
            // The macro does not exist, but we have already parsed the
            // arguments
            self.skip_to_line_end(stream);
            PreprocessResult::Error(LexError::new(
                LexErrorKind::UndefinedMacro { name: name.to_string() },
                span,
            ))
        }
    }

    // ========================================================================
    // Macro expansion: corresponds to the macro expansion rules of SV-2017
    // section 22.5.1.
    // Only performs a single expansion; recursive expansion is handled by
    // the re-scan mechanism of LexToken.
    // ========================================================================
    pub fn expand_macro(
        &mut self,
        call: &MacroCall,
        symbols: &mut SymbolPool<'a>,
    ) -> Result<String, LexError> {
        let def = match self.macros.get(&call.name) {
            Some(d) => d,
            None => {
                return Err(LexError::new(
                    LexErrorKind::UndefinedMacro {
                        name: symbols.get_name(call.name).to_string(),
                    },
                    call.span,
                ));
            }
        };

        // Argument count validation
        if def.params.len() != call.args.len() {
            return Err(LexError::new(
                LexErrorKind::MacroArgCountMismatch {
                    name: symbols.get_name(call.name).to_string(),
                    expected: def.params.len(),
                    found: call.args.len(),
                },
                call.span,
            ));
        }

        // Argument substitution
        let mut replacements = FxHashMap::default();
        for (i, param) in def.params.iter().enumerate() {
            if i < call.args.len() {
                let param_name = symbols.get_name(*param);
                replacements
                    .insert(param_name.to_string(), call.args[i].clone());
            }
        }

        let mut result = def.body.clone();
        for (param, value) in &replacements {
            result = result.replace(&format!("`{}", param), value);
        }

        // Handle stringified arguments (`"PARAM")
        for (param, value) in &replacements {
            let pattern = format!("`\"{}", param);
            if result.contains(&pattern) {
                result = result.replace(&pattern, &format!("\"{}\"", value));
            }
        }

        Ok(result)
    }

    // ========================================================================
    // Helper methods (all kept, unmodified)
    // ========================================================================
    fn read_identifier(&self, stream: &mut CharStream<'a>) -> &'a str {
        let start = stream.pos();
        while let Some(ch) = stream.peek_char() {
            if !ch.is_alphanumeric() && ch != '_' && ch != '$' {
                break;
            }
            stream.next_char();
        }
        let end = stream.pos();
        stream.get_content_slice(start, end)
    }

    fn read_string(&self, stream: &mut CharStream<'a>) -> Option<String> {
        if stream.peek_char() == Some('"') {
            stream.next_char();
            let start = stream.pos();
            while let Some(ch) = stream.peek_char() {
                if ch == '"' {
                    break;
                }
                stream.next_char();
            }
            let end = stream.pos();
            stream.next_char();
            Some(stream.get_content_slice(start, end).to_string())
        } else {
            None
        }
    }

    fn read_macro_arg(&self, stream: &mut CharStream<'a>) -> String {
        // Macro argument parsing supports nested parentheses, corresponding
        // to the macro argument rules of SV-2017 section 22.5.1
        if stream.peek_char() == Some('`') {
            stream.next_char();
        }

        let start = stream.pos();
        let mut depth = 0;
        while let Some(ch) = stream.peek_char() {
            match ch {
                '(' => depth += 1,
                ')' if depth == 0 => break,
                ')' => depth -= 1,
                ',' if depth == 0 => break,
                _ => {}
            }
            stream.next_char();
        }
        let end = stream.pos();
        stream.get_content_slice(start, end).to_string()
    }

    fn read_to_line_end(&self, stream: &mut CharStream<'a>) -> String {
        let start = stream.pos();
        while let Some(ch) = stream.peek_char() {
            if ch == '\n' {
                break;
            }
            stream.next_char();
        }
        let end = stream.pos();
        stream.get_content_slice(start, end).to_string()
    }

    fn skip_to_line_end(&self, stream: &mut CharStream<'a>) {
        while let Some(ch) = stream.peek_char() {
            if ch == '\n' {
                stream.next_char();
                break;
            }
            stream.next_char();
        }
    }

    pub fn in_macro_expansion(&self) -> bool {
        self.expansion.is_in_expansion()
    }
}
