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

//! Character stream management - zero-copy source file access
use crate::base::{FileId, SourceDb, Span};
use std::ops::Range;

pub struct CharStream<'a> {
    db: &'a SourceDb,
    current_file: FileId,
    pos: usize,
    line: usize,
    col: usize,
    expansion_map: Vec<ExpansionEntry>,
}

#[derive(Debug, Clone)]
pub struct ExpansionEntry {
    pub expanded_range: Range<usize>,
    pub original_span: Span,
    pub macro_def_span: Span,
}

impl<'a> CharStream<'a> {
    pub fn new(db: &'a SourceDb, file_id: FileId) -> Self {
        Self {
            db,
            current_file: file_id,
            pos: 0,
            line: 0,
            col: 0,
            expansion_map: Vec::new(),
        }
    }

    fn content(&self) -> &'a str {
        self.db.content(self.current_file)
    }

    /// Get the associated SourceDb reference (read-only)
    pub fn db(&self) -> &'a SourceDb {
        self.db
    }

    /// Get the text slice for the [start..end) range
    pub fn get_content_slice(&self, start: usize, end: usize) -> &'a str {
        let content = self.content();
        if start < content.len() && end <= content.len() {
            &content[start..end]
        } else {
            ""
        }
    }

    pub fn file_id(&self) -> FileId {
        self.current_file
    }

    pub fn current_file(&self) -> FileId {
        self.current_file
    }

    pub fn pos(&self) -> usize {
        self.pos
    }

    pub fn set_pos(&mut self, pos: usize) {
        // Invariant 1: pos cannot exceed the length of the current file
        debug_assert!(
            pos <= self.content().len(),
            "CharStream::set_pos: pos {} exceeds file length {}",
            pos,
            self.content().len()
        );
        // Invariant 2: pos cannot land on a continuation byte of a UTF-8
        // multi-byte character.
        // UTF-8 spec: continuation bytes have the top two bits set to 10,
        // i.e. (b & 0xC0) == 0x80
        if pos > 0 && pos < self.content().len() {
            let b = self.content().as_bytes()[pos];
            debug_assert!(
                (b & 0xC0) != 0x80,
                "CharStream::set_pos: pos {} lands in middle of UTF-8 character (byte: 0x{:02X})",
                pos,
                b
            );
        }
        self.pos = pos;
    }

    pub fn line(&self) -> usize {
        self.line
    }

    pub fn set_line(&mut self, line: usize) {
        self.line = line;
    }

    pub fn col(&self) -> usize {
        self.col
    }

    pub fn set_col(&mut self, col: usize) {
        self.col = col;
    }

    pub fn get_content(&self) -> &'a str {
        self.content()
    }

    pub fn peek_char(&self) -> Option<char> {
        self.content()[self.pos..].chars().next()
    }

    pub fn next_char(&mut self) -> Option<char> {
        let ch = self.content()[self.pos..].chars().next()?;
        if ch == '\n' {
            self.line += 1;
            self.col = 0;
        } else {
            self.col += 1;
        }
        self.pos += ch.len_utf8();
        Some(ch)
    }

    pub fn lookahead(&self, n: usize) -> Option<char> {
        let mut idx = self.pos;
        for _ in 0..n {
            let ch = self.content()[idx..].chars().next()?;
            idx += ch.len_utf8();
        }
        self.content()[idx..].chars().next()
    }

    pub fn peek_char_at(&self, offset: usize) -> Option<char> {
        let mut idx = self.pos;
        for _ in 0..offset {
            let ch = self.content()[idx..].chars().next()?;
            idx += ch.len_utf8();
        }
        self.content()[idx..].chars().next()
    }

    pub fn span_from_current(&self, len: usize) -> Span {
        Span::new(self.current_file, self.pos, self.pos + len)
    }

    pub fn original_span(&self, span: Span) -> Span {
        for entry in &self.expansion_map {
            if entry.expanded_range.start <= span.start
                && span.end <= entry.expanded_range.end
            {
                let offset = span.start - entry.expanded_range.start;
                return Span::new(
                    entry.original_span.file,
                    entry.original_span.start + offset,
                    entry.original_span.start + offset + span.len(),
                );
            }
        }
        span
    }

    pub fn record_expansion(
        &mut self,
        expanded_range: Range<usize>,
        original_span: Span,
        macro_def_span: Span,
    ) {
        self.expansion_map.push(ExpansionEntry {
            expanded_range,
            original_span,
            macro_def_span,
        });
    }

    /// Switch files - all files live in the same SourceDb, so only the
    /// FileId needs to change
    pub fn switch_file(&mut self, file_id: FileId) {
        self.current_file = file_id;
        self.pos = 0;
        self.line = 0;
        self.col = 0;
    }

    pub fn is_eof(&self) -> bool {
        self.pos >= self.content().len()
    }

    pub fn skip_whitespace(&mut self) {
        while let Some(ch) = self.peek_char() {
            if ch.is_whitespace() && ch != '\n' {
                self.next_char();
            } else {
                break;
            }
        }
    }

    pub fn starts_with_after_backtick(&self, s: &str) -> bool {
        s.chars().enumerate().all(|(i, c)| self.lookahead(i + 1) == Some(c))
    }
}
