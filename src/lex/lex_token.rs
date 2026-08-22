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

//! LexToken - the single dispatch center for lexical analysis
//! Responsibility: drives the Preprocessor scan, processes preprocessor
//! results, and drives the Lexer to tokenize.
//! Maps to SV-2017 chapter 22 preprocessing + section 22.3 lexical rules.

use crate::base::{FileId, SourceDb, Span, SymbolPool};
use crate::lex::char_stream::CharStream;
use crate::lex::error::{LexError, LexErrorCollector, LexErrorKind};
use crate::lex::lexer::Lexer;
use crate::lex::preprocessor::{MacroCall, PreprocessResult, Preprocessor};
use crate::lex::token::{Token, TokenKind};
use std::collections::VecDeque;
use std::path::PathBuf;

// ========================================================================
// File stack entry: saves the state before switching files, supports
// nested includes. Maps to SV-2017 section 22.4 `include rules.
// ========================================================================
#[derive(Debug)]
struct FileStackEntry {
    file_id: FileId,
    pos: usize,
    line: usize,
    col: usize,
    scan_buffer: VecDeque<String>,
    current_text: String,
    current_pos: usize,
}

// ========================================================================
// LexToken: the single dispatch entry point
// ========================================================================
//
// Dual lifetimes:
// - `'a`: borrow of db / CharStream / Preprocessor, also the lifetime of the
//         AST arena (the Parser passes `'a` into AstNode<'a>).
// - `'s`: mutable borrow of the SymbolPool, independent of `'a`.
//
// Reason for splitting: after parsing, `Vec<AstNode<'a>>` only carries `'a`
// (the arena) and no longer holds the SymbolPool, allowing the driver to
// re-borrow `&mut symbols` during the sema phase.
pub struct LexToken<'a, 's> {
    /// Character stream: manages file content and position uniformly,
    /// maps to SV-2017 section 22.2 source character handling rules
    stream: CharStream<'a>,
    /// Preprocessor: purely scans preprocessor units, no dispatch logic
    preprocessor: Preprocessor<'a>,
    /// Lexer: tokenizes, maps to SV-2017 section 22.3 lexical rules
    lexer: Lexer,
    /// Symbol pool: manages all identifiers/strings uniformly
    symbols: &'s mut SymbolPool<'a>,
    /// Pending re-scan buffer: holds macro expansion results / include file
    /// contents, supports nested scanning. Maps to SV-2017 section 22.5.1
    /// macro expansion re-scan rules
    scan_buffer: VecDeque<String>,
    /// Text currently being tokenized
    current_text: String,
    current_text_span: Span, // position of current_text in the source file
    current_pos: usize,
    /// File stack: supports nested includes, maps to SV-2017 section 22.4
    /// `include rules
    file_stack: Vec<FileStackEntry>,
    /// Pending include request
    pending_include: Option<(PathBuf, Span)>,
    /// Whether EOF has been reached while scanning
    eof: bool,
    eof_returned: bool, // whether Eof has already been returned to the caller
    /// Collected errors
    errors: LexErrorCollector,
}

impl<'a, 's> LexToken<'a, 's> {
    pub fn new(
        db: &'a SourceDb,
        file_id: FileId,
        symbols: &'s mut SymbolPool<'a>,
    ) -> Self {
        let stream = CharStream::new(db, file_id);
        LexToken {
            stream,
            preprocessor: Preprocessor::new(),
            lexer: Lexer::new(),
            symbols,
            scan_buffer: VecDeque::new(),
            current_text: String::new(),
            current_text_span: Span::new(file_id, 0, 0),
            current_pos: 0,
            file_stack: Vec::new(),
            pending_include: None,
            eof: false,
            eof_returned: false,
            errors: LexErrorCollector::new(),
        }
    }

    // ========================================================================
    // Public interface: automatically handles include pause/resume
    // ========================================================================
    pub fn next_token_drive<F>(
        &mut self,
        mut resolve: F,
    ) -> Option<Result<Token, LexError>>
    where
        F: FnMut(&PathBuf) -> Option<FileId>,
    {
        // Eof has already been returned; return None to terminate the
        // caller's loop.
        if self.eof_returned {
            return None;
        }

        loop {
            let maybe_token = self.next_token();
            // On each loop, merge the errors collected by the preprocessing
            // phase into LexToken.
            for e in self.preprocessor.take_errors() {
                self.errors.push(e);
            }
            if let Some(token) = maybe_token {
                return Some(token);
            }
            // Handle the pending include.
            if let Some((path, _span)) = self.pending_include.take() {
                if let Some(id) = resolve(&path) {
                    self.push_include_file(id);
                    continue;
                }
                // Resolution failed; keep the error state.
                return None;
            }
            // The eof check is handled uniformly by load_next_text, so just
            // return None here.
            return None;
        }
    }

    pub fn errors(&self) -> &[LexError] {
        self.errors.as_slice()
    }

    pub fn take_errors(&mut self) -> Vec<LexError> {
        std::mem::take(&mut self.errors).into_errors()
    }

    pub fn is_eof(&self) -> bool {
        self.eof
    }

    pub fn current_file_id(&self) -> FileId {
        self.stream.current_file()
    }

    // ========================================================================
    // Core logic: split into single-responsibility functions to avoid
    // hundred-line monoliths
    // ========================================================================
    fn next_token(&mut self) -> Option<Result<Token, LexError>> {
        // Prefer handling tokens in the current text first.
        while self.current_pos < self.current_text.len() {
            let remaining = &self.current_text[self.current_pos..];
            if let Some((token, consumed)) =
                self.lexer.tokenize_single_token_from_str(
                    remaining,
                    self.current_text_span.file,
                    self.current_text_span.start + self.current_pos,
                    self.symbols,
                )
            {
                self.current_pos += consumed;
                return Some(Ok(token));
            } else {
                // Unrecognized character, skip it (the error is already
                // collected by the Lexer).
                let c = remaining.chars().next().unwrap();
                self.current_pos += c.len_utf8();
            }
        }

        // [Key] The current text has been fully processed and MUST be cleared!
        // Otherwise, the next entry would satisfy
        // self.current_pos < self.current_text.len() (0 < 0 is false).
        // But if somewhere current_text is set to an empty string, it would
        // loop forever.
        self.current_text.clear();
        self.current_pos = 0;
        // Reset the span to avoid dangling references (good practice).
        self.current_text_span = Span::new(
            self.stream.file_id(),
            self.stream.pos(),
            self.stream.pos(),
        );

        // Current text processed; load the next piece of text.
        // self.load_next_text()

        loop {
            // New loop: handle the case where load_next_text returns None.
            match self.load_next_text() {
                Some(result) => return Some(result), // got a token, return it
                None => {
                    // load_next_text returned None; check for a pending include.
                    if let Some((path, _span)) = self.pending_include.take() {
                        // Look up the FileId using SourceDb's path index.
                        let db = self.stream.db();
                        let new_file_id = db.find_by_path(&path).expect(
                            &format!("include file not found: {:?}", path),
                        );
                        self.push_include_file(new_file_id);
                        // After switching files, continue the loop to load
                        // the new file's content.
                        continue;
                    } else {
                        // No pending include; this is really EOF.
                        return None;
                    }
                }
            }
        }
    }

    /// Load the next piece of text to scan: prefer the re-scan buffer, then
    /// drive the Preprocessor to scan.
    fn load_next_text(&mut self) -> Option<Result<Token, LexError>> {
        // Already at EOF, return Eof directly without entering any scan logic.
        if self.eof {
            return Some(Ok(Token::eof(
                self.stream.file_id(),
                self.stream.pos(),
            )));
        }

        // Check for EOF after an include, and handle file rollback.
        if self.stream.is_eof() && self.check_include_eof() {
            return self.load_next_text();
        }
        // Prefer the text in the re-scan buffer.
        if let Some(text) = self.scan_buffer.pop_front() {
            self.current_text = text;
            self.current_pos = 0;
            return self.next_token();
        }

        // Drive the Preprocessor to scan the character stream.
        loop {
            match self.preprocessor.next(&mut self.stream, self.symbols) {
                PreprocessResult::Text(text, span) => {
                    // 1. Trim the leading whitespace of the text (including
                    //    newlines, spaces, tabs, etc.).
                    let leading_ws_len = text.len() - text.trim_start().len();
                    let trimmed_text = text.trim_start();

                    // 2. If it's all whitespace, skip it and keep scanning to
                    //    completely avoid spin-waiting.
                    if trimmed_text.is_empty() {
                        continue;
                    }

                    // 3. Correct the span: the start position skips the byte
                    //    length of the leading whitespace.
                    let adjusted_span = Span::new(
                        span.file,
                        span.start + leading_ws_len,
                        span.end,
                    );

                    // 4. Save the trimmed text and the corrected span.
                    self.current_text = trimmed_text.to_string();
                    self.current_text_span = adjusted_span; // new field, stores the source position of the current text
                    self.current_pos = 0;

                    return self.next_token();
                }
                PreprocessResult::MacroCall(call) => {
                    return self.handle_macro_call(call);
                }
                PreprocessResult::Include(path, span) => {
                    self.pending_include = Some((path, span));
                    return None;
                }
                PreprocessResult::Eof => {
                    if self.check_include_eof() {
                        continue;
                    }
                    self.eof = true;
                    self.eof_returned = true;

                    // The Eof Span must join the previous token, not the
                    // stream's stale position.
                    // current_text_span.end is the true end position of the
                    // text currently being scanned.
                    let eof_pos = self.current_text_span.end;

                    return Some(Ok(Token::eof(
                        self.stream.file_id(),
                        eof_pos,
                    )));
                }
                PreprocessResult::Error(err) => {
                    // Save the error for handling in the upper layer.
                    self.errors.push(err);
                    continue; // keep scanning, do not interrupt
                }
            }
        }
    }

    /// Handle a macro call: after expansion, put the result into the re-scan
    /// buffer for the Preprocessor to re-scan. Maps to SV-2017 section 22.5.1
    /// macro expansion rules; supports nested macros / macros containing
    /// includes.
    fn handle_macro_call(
        &mut self,
        call: MacroCall,
    ) -> Option<Result<Token, LexError>> {
        let macro_name_id = call.name;
        let result = self.preprocessor.expand_macro(&call, self.symbols);
        match result {
            Ok(expanded) => {
                // SV rules: macro expansion results cannot contain `include;
                // check in advance.
                if expanded.contains("`include") {
                    let macro_name =
                        self.symbols.get_name(macro_name_id).to_string();
                    let err = LexError::new(
                        LexErrorKind::MacroExpandsToInclude { macro_name },
                        call.span,
                    );
                    self.errors.push(err);
                    self.preprocessor.expansion.pop();
                    return None;
                }
                // Put the expansion result into the re-scan buffer and re-enter
                // the Preprocessor scan.
                self.scan_buffer.push_back(expanded);
                self.current_text.clear();
                self.current_pos = 0;
                let result = self.load_next_text();
                // After expansion, pop from the stack to prevent stack leaks
                // that could cause depth misjudgment.
                self.preprocessor.expansion.pop();
                result
            }
            Err(err) => {
                self.preprocessor.expansion.pop();
                self.errors.push(err);
                None
            }
        }
    }

    /// Switch include files: save the current state, load the new file, and
    /// do not clear the re-scan buffer. Maps to SV-2017 section 22.4 `include
    /// rules; supports nested includes.
    fn push_include_file(&mut self, new_file_id: FileId) {
        let entry = FileStackEntry {
            file_id: self.stream.current_file(),
            pos: self.stream.pos(),
            line: self.stream.line(),
            col: self.stream.col(),
            scan_buffer: std::mem::take(&mut self.scan_buffer),
            current_text: std::mem::take(&mut self.current_text),
            current_pos: self.current_pos,
        };
        self.file_stack.push(entry);
        self.stream.switch_file(new_file_id);
        self.current_pos = 0;
        self.current_text.clear();
    }

    /// Check for EOF after an include: if it is the EOF of an include file,
    /// roll back to the previous file.
    fn check_include_eof(&mut self) -> bool {
        if !self.stream.is_eof() {
            return false;
        }
        if let Some(entry) = self.file_stack.pop() {
            self.stream.switch_file(entry.file_id);
            self.stream.set_pos(entry.pos);
            self.stream.set_line(entry.line);
            self.stream.set_col(entry.col);
            self.scan_buffer = entry.scan_buffer;
            self.current_text = entry.current_text;
            self.current_pos = entry.current_pos;
            true
        } else {
            false
        }
    }

    pub fn db(&self) -> &'a SourceDb {
        self.stream.db()
    }
}

impl Token {
    pub fn eof(file_id: FileId, pos: usize) -> Self {
        Token::new(TokenKind::Eof, Span::new(file_id, pos, pos))
    }
}
