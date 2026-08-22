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

//! Source location - represents a range of source code
//!
//! # Design
//! - Span represents a code range (FileId + start/end offset)
//! - Supports merge, extend, and conversion
//! - Used for error reporting, code generation, and debug info

use crate::base::source_db::{FileId, SourceDb};
use std::fmt;

// ============================================================================
// Span
// ============================================================================

/// Source code range
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Span {
    /// file ID
    pub file: FileId,
    /// start byte offset
    pub start: usize,
    /// end byte offset (exclusive)
    pub end: usize,
}

impl Span {
    /// Create a new Span
    #[inline]
    pub fn new(file: FileId, start: usize, end: usize) -> Self {
        debug_assert!(start <= end, "Span start must be <= end");
        Span { file, start, end }
    }

    /// Create an empty Span (position at file start)
    #[inline]
    pub fn empty(file: FileId) -> Self {
        Span { file, start: 0, end: 0 }
    }

    /// Create a single-byte Span
    #[inline]
    pub fn byte(file: FileId, offset: usize) -> Self {
        Span { file, start: offset, end: offset + 1 }
    }

    /// Check if Span is empty
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.start == self.end
    }

    /// Check if Span is valid
    #[inline]
    pub fn is_valid(&self) -> bool {
        self.file.is_valid() && self.start <= self.end
    }

    /// Get the length of this Span
    #[inline]
    pub fn len(&self) -> usize {
        self.end - self.start
    }

    /// Merge two Spans (must be in the same file)
    #[inline]
    pub fn merge(&self, other: &Span) -> Option<Span> {
        if self.file != other.file {
            return None;
        }
        Some(Span {
            file: self.file,
            start: self.start.min(other.start),
            end: self.end.max(other.end),
        })
    }

    /// Extend Span to include the given offset
    #[inline]
    pub fn extend_to(&self, offset: usize) -> Span {
        Span {
            file: self.file,
            start: self.start.min(offset),
            end: self.end.max(offset),
        }
    }

    /// Get line and column (0-based) via SourceDb.
    /// INVALID file → None.
    pub fn line_col(&self, db: &SourceDb) -> Option<(usize, usize)> {
        if !self.file.is_valid() {
            return None;
        }
        db.line_col(self.file, self.start)
    }

    /// Get start line via SourceDb
    pub fn start_line(&self, db: &SourceDb) -> Option<usize> {
        self.line_col(db).map(|(line, _)| line)
    }

    /// Get start column via SourceDb
    pub fn start_col(&self, db: &SourceDb) -> Option<usize> {
        self.line_col(db).map(|(_, col)| col)
    }

    /// Get end line and column
    pub fn end_line_col(&self, db: &SourceDb) -> Option<(usize, usize)> {
        if !self.file.is_valid() {
            return None;
        }
        db.line_col(self.file, self.end)
    }

    /// Get the file path of this Span
    pub fn file_path<'a>(
        &self,
        db: &'a SourceDb,
    ) -> Option<&'a std::path::Path> {
        if !self.file.is_valid() {
            return None;
        }
        Some(db.path(self.file))
    }

    /// Get the display name of the file containing this Span
    pub fn file_display_name<'a>(&self, db: &'a SourceDb) -> Option<&'a str> {
        if !self.file.is_valid() {
            return None;
        }
        Some(db.display_name(self.file))
    }

    /// Get the line content that contains this Span
    pub fn line_content<'a>(&self, db: &'a SourceDb) -> Option<&'a str> {
        let (line, _) = self.line_col(db)?;
        db.line(self.file, line)
    }

    /// Get the source snippet of this Span
    pub fn snippet<'a>(&self, db: &'a SourceDb) -> Option<&'a str> {
        if !self.file.is_valid() {
            return None;
        }
        let content = db.content(self.file);
        let end = self.end.min(content.len());
        if self.start > end {
            return None;
        }
        Some(&content[self.start..end])
    }
}

impl fmt::Display for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}..{}", self.file, self.start, self.end)
    }
}

// ============================================================================
// Common Span constants
// ============================================================================

/// Invalid Span
pub const DUMMY_SPAN: Span = Span { file: FileId::INVALID, start: 0, end: 0 };

// ============================================================================
// Spanned - data with location info
// ============================================================================

/// Wrapper type with a Span
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spanned<T> {
    pub inner: T,
    pub span: Span,
}

impl<T> Spanned<T> {
    pub fn new(inner: T, span: Span) -> Self {
        Spanned { inner, span }
    }

    pub fn map<U, F: FnOnce(T) -> U>(self, f: F) -> Spanned<U> {
        Spanned { inner: f(self.inner), span: self.span }
    }

    pub fn as_ref(&self) -> Spanned<&T> {
        Spanned { inner: &self.inner, span: self.span }
    }
}

impl<T> std::ops::Deref for Spanned<T> {
    type Target = T;
    fn deref(&self) -> &Self::Target {
        &self.inner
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
        let span = Span::new(id, 0, 5); // "module"
        (db, span)
    }

    #[test]
    fn test_span_basic() {
        let (_, span) = setup();

        assert_eq!(span.len(), 5);
        assert!(!span.is_empty());
        assert!(span.is_valid());
        assert_eq!(span.start, 0);
        assert_eq!(span.end, 5);
    }

    #[test]
    fn test_span_merge() {
        let (_, span1) = setup();
        let span2 = Span::new(span1.file, 10, 20);

        let merged = span1.merge(&span2).unwrap();
        assert_eq!(merged.start, 0);
        assert_eq!(merged.end, 20);
    }

    #[test]
    fn test_span_extend() {
        let (_, span) = setup();
        let extended = span.extend_to(10);

        assert_eq!(extended.start, 0);
        assert_eq!(extended.end, 10);
    }

    #[test]
    fn test_span_line_col() {
        let (db, span) = setup();

        let (line, col) = span.line_col(&db).unwrap();
        assert_eq!(line, 0);
        assert_eq!(col, 0);

        // test end position
        let end_line = span.end_line_col(&db).unwrap();
        assert_eq!(end_line, (0, 5)); // "module" at line 0, ends at col 5
    }

    #[test]
    fn test_span_snippet() {
        let (db, span) = setup();

        // span is 0..5, content is "modul"
        let snippet = span.snippet(&db).unwrap();
        assert_eq!(snippet, "modul");

        // test the full "module"
        let full_span = Span::new(span.file, 0, 6);
        let full_snippet = full_span.snippet(&db).unwrap();
        assert_eq!(full_snippet, "module");
    }

    #[test]
    fn test_span_line_content() {
        let (db, span) = setup();

        let content = span.line_content(&db).unwrap();
        assert_eq!(content, "module test;");
    }

    #[test]
    fn test_spanned() {
        let (_, span) = setup();

        let sp = Spanned::new(42, span);
        assert_eq!(*sp, 42);
        assert_eq!(sp.span, span);

        let sp2 = sp.map(|x| x * 2);
        assert_eq!(*sp2, 84);
        assert_eq!(sp2.span, span);
    }
}
