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

//! Source database — unified source file storage and query.
//!
//! Merged from the old `FileMgr` + `FileRepo` split: a single owner for file
//! storage (`Vec<SourceFile>`), path→FileId index (`HashMap`), FileId
//! allocation (= Vec index, no `AtomicU32`), and disk IO.
//!
//! All queries are O(1) index or O(log n) binary search, returning zero-copy
//! `&str`. `FileId` is a stable handle equal to the `files` Vec index.
//!
//! # Line/column convention
//! Lines and columns are 0-based throughout. Diagnostics/IDE convert to
//! 1-based at the display boundary. Do NOT add `+1` here.
//!
//! # Future: preprocessing
//! Virtual files use the `<name>` path convention today. When real macro
//! expansion / include remap lands, add a `remap: HashMap<FileId, FileId>`
//! field here — preprocessing state is contained inside `SourceDb`;
//! the backing storage (the `files` Vec) is never mutated by remap.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

// ============================================================================
// FileId
// ============================================================================

/// File ID — stable handle = index into `SourceDb::files`.
///
/// INVALID (`u32::MAX`) is reserved for "no file" sentinels (e.g. dummy
/// spans). Hot-path query methods index directly and assume validity;
/// reaching them with INVALID is a bug and will panic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FileId(pub u32);

impl FileId {
    pub const INVALID: Self = FileId(u32::MAX);

    #[inline]
    pub fn is_valid(&self) -> bool {
        self.0 != u32::MAX
    }

    #[inline]
    fn as_usize(self) -> usize {
        self.0 as usize
    }
}

impl std::fmt::Display for FileId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "file_{}", self.0)
    }
}

// ============================================================================
// SourceFile — pure data
// ============================================================================

/// Single source file — path + text + precomputed line-start offsets.
#[derive(Debug, Clone)]
pub struct SourceFile {
    path: PathBuf,
    text: String,
    line_starts: Vec<usize>,
}

impl SourceFile {
    pub fn new(path: PathBuf, text: String) -> Self {
        let line_starts = compute_line_starts(&text);
        Self { path, text, line_starts }
    }

    pub fn from_disk(path: &Path) -> std::io::Result<Self> {
        let text = std::fs::read_to_string(path)?;
        Ok(Self::new(path.to_path_buf(), text))
    }

    #[inline]
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn display_name(&self) -> &str {
        self.path.file_name().and_then(|n| n.to_str()).unwrap_or("<unknown>")
    }

    #[inline]
    pub fn num_lines(&self) -> usize {
        self.line_starts.len()
    }

    /// 0-based line content. `None` if `n` is out of range.
    /// Trailing `'\n'` is excluded; trailing `'\r'` is left as-is.
    pub fn line(&self, n: usize) -> Option<&str> {
        if n >= self.line_starts.len() {
            return None;
        }
        let start = self.line_starts[n];
        let end = if n + 1 < self.line_starts.len() {
            self.line_starts[n + 1] - 1 // exclude the '\n'
        } else {
            self.text.len()
        };
        Some(&self.text[start..end])
    }

    /// 0-based `(line, col)` for `offset`. `None` if `offset > text.len()`.
    /// O(log n) binary search on `line_starts`.
    pub fn line_col(&self, offset: usize) -> Option<(usize, usize)> {
        if offset > self.text.len() {
            return None;
        }
        // partition_point = count of line_starts entries <= offset.
        // That count - 1 (clamped) is the line index owning this offset.
        let line_idx = self
            .line_starts
            .partition_point(|&s| s <= offset)
            .saturating_sub(1);
        let col = offset - self.line_starts[line_idx];
        Some((line_idx, col))
    }
}

fn compute_line_starts(text: &str) -> Vec<usize> {
    let mut starts = Vec::with_capacity(64);
    starts.push(0);
    for (i, b) in text.as_bytes().iter().enumerate() {
        if *b == b'\n' {
            starts.push(i + 1);
        }
    }
    starts
}

// ============================================================================
// SourceDb
// ============================================================================

#[derive(Debug, Clone)]
pub struct SourceDb {
    files: Vec<SourceFile>,
    path_index: HashMap<PathBuf, FileId>,
}

impl SourceDb {
    pub fn new() -> Self {
        Self {
            files: Vec::with_capacity(32),
            path_index: HashMap::with_capacity(32),
        }
    }

    // ------------------------------------------------------------------
    // Loading (mutation)
    // ------------------------------------------------------------------

    /// Register a memory-backed file. Real paths dedup to the existing id;
    /// virtual paths (`<name>`) must be unique or this panics.
    pub fn add_memory_file(
        &mut self,
        path: PathBuf,
        content: String,
    ) -> FileId {
        if let Some(&id) = self.path_index.get(&path) {
            if path.to_string_lossy().starts_with('<') {
                panic!("virtual file path must be unique: {:?}", path);
            }
            return id;
        }
        let id = FileId(self.files.len() as u32);
        self.files.push(SourceFile::new(path.clone(), content));
        self.path_index.insert(path, id);
        id
    }

    /// Load a disk file (canonicalized for dedup).
    pub fn add_disk_file(&mut self, path: &Path) -> std::io::Result<FileId> {
        let canonical = path.canonicalize()?;
        if let Some(&id) = self.path_index.get(&canonical) {
            return Ok(id);
        }
        let id = FileId(self.files.len() as u32);
        self.files.push(SourceFile::from_disk(path)?);
        self.path_index.insert(canonical, id);
        Ok(id)
    }

    /// Register a virtual file under `<name>`.
    pub fn add_virtual_file(&mut self, name: &str, content: String) -> FileId {
        let path = PathBuf::from(format!("<{}>", name));
        self.add_memory_file(path, content)
    }

    // ------------------------------------------------------------------
    // Lookup
    // ------------------------------------------------------------------

    /// Path → FileId via the HashMap index. O(1).
    #[inline]
    pub fn find_by_path(&self, path: &Path) -> Option<FileId> {
        self.path_index.get(path).copied()
    }

    /// Defensive access — INVALID or out-of-range ids return `None`.
    /// Hot paths should use `content()` / `line_col()` instead.
    pub fn file(&self, id: FileId) -> Option<&SourceFile> {
        if !id.is_valid() {
            return None;
        }
        self.files.get(id.as_usize())
    }

    // ------------------------------------------------------------------
    // Content queries (hot path, direct index)
    // ------------------------------------------------------------------
    // Caller guarantees `id` is valid; INVALID here is a bug → panic is the
    // correct signal. Zero-copy `&str` returns.

    #[inline]
    pub fn content(&self, id: FileId) -> &str {
        &self.files[id.as_usize()].text
    }

    #[inline]
    pub fn path(&self, id: FileId) -> &Path {
        &self.files[id.as_usize()].path
    }

    #[inline]
    pub fn display_name(&self, id: FileId) -> &str {
        self.files[id.as_usize()].display_name()
    }

    #[inline]
    pub fn num_lines(&self, id: FileId) -> usize {
        self.files[id.as_usize()].num_lines()
    }

    #[inline]
    pub fn line(&self, id: FileId, n: usize) -> Option<&str> {
        self.files[id.as_usize()].line(n)
    }

    #[inline]
    pub fn line_col(
        &self,
        id: FileId,
        offset: usize,
    ) -> Option<(usize, usize)> {
        self.files[id.as_usize()].line_col(offset)
    }

    #[inline]
    pub fn num_files(&self) -> usize {
        self.files.len()
    }
}

impl Default for SourceDb {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (SourceDb, FileId) {
        let mut db = SourceDb::new();
        let id = db.add_memory_file(
            PathBuf::from("test.sv"),
            "module test;\n    logic x;\nendmodule".to_string(),
        );
        (db, id)
    }

    #[test]
    fn test_line_starts() {
        let (db, id) = setup();
        // "module test;\n    logic x;\nendmodule"
        // 0..12 "module test;", 12 '\n', 13..25 "    logic x;", 25 '\n', 26..
        assert_eq!(db.num_lines(id), 3);
    }

    #[test]
    fn test_line_col_binary_search() {
        let (db, id) = setup();

        // line 0
        assert_eq!(db.line_col(id, 0), Some((0, 0)));
        assert_eq!(db.line_col(id, 6), Some((0, 6))); // 'e' in "module"
        assert_eq!(db.line_col(id, 12), Some((0, 12))); // the '\n'

        // line 1 ("    logic x;" starts at 13)
        assert_eq!(db.line_col(id, 13), Some((1, 0)));
        assert_eq!(db.line_col(id, 17), Some((1, 4))); // 'l' in "logic"
        assert_eq!(db.line_col(id, 25), Some((1, 12))); // '\n'

        // line 2 ("endmodule" starts at 26)
        assert_eq!(db.line_col(id, 26), Some((2, 0)));
        assert_eq!(db.line_col(id, 35), Some((2, 9))); // EOF position
    }

    #[test]
    fn test_line_col_out_of_range() {
        let (db, id) = setup();
        assert_eq!(db.line_col(id, 36), None); // > text.len()
    }

    #[test]
    fn test_line_0_based() {
        let (db, id) = setup();
        assert_eq!(db.line(id, 0), Some("module test;"));
        assert_eq!(db.line(id, 1), Some("    logic x;"));
        assert_eq!(db.line(id, 2), Some("endmodule"));
        assert_eq!(db.line(id, 3), None);
    }

    #[test]
    fn test_dedup() {
        let mut db = SourceDb::new();
        let id1 = db.add_memory_file(PathBuf::from("a.sv"), "x".to_string());
        let id2 = db.add_memory_file(PathBuf::from("a.sv"), "y".to_string());
        assert_eq!(id1, id2); // dedup, content unchanged
        assert_eq!(db.content(id1), "x");
    }

    #[test]
    #[should_panic(expected = "virtual file path must be unique")]
    fn test_virtual_file_unique() {
        let mut db = SourceDb::new();
        db.add_virtual_file("gen", "a".to_string());
        db.add_virtual_file("gen", "b".to_string());
    }

    #[test]
    fn test_find_by_path() {
        let (db, _id) = setup();
        assert!(db.find_by_path(Path::new("test.sv")).is_some());
        assert!(db.find_by_path(Path::new("nope.sv")).is_none());
    }

    #[test]
    fn test_file_invalid() {
        let (db, _id) = setup();
        assert!(db.file(FileId::INVALID).is_none());
    }
}
