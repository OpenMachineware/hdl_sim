//! 文件内容仓库 - 纯只读，零拷贝访问
use crate::base::FileId;
use std::path::{Path, PathBuf};

pub struct FileRepo {
    pub(super) files: Vec<FileContent>,
}

impl FileRepo {
    pub fn new() -> Self {
        Self { files: Vec::with_capacity(32) }
    }

    pub fn add_file(&mut self, path: PathBuf, content: String) -> FileId {
        let id = FileId(self.files.len() as u32);
        self.files.push(FileContent::new(path, content));
        id
    }

    pub fn get(&self, id: FileId) -> &FileContent {
        &self.files[id.0 as usize]
    }

    pub fn get_content(&self, id: FileId) -> &str {
        &self.files[id.0 as usize].text
    }

    pub fn get_path(&self, id: FileId) -> &Path {
        &self.files[id.0 as usize].path
    }

    pub fn get_display_name(&self, id: FileId) -> &str {
        self.get(id).display_name()
    }

    pub fn get_line_count(&self, id: FileId) -> usize {
        self.get(id).line_count()
    }

    pub fn get_line(&self, id: FileId, line: usize) -> Option<&str> {
        self.get(id).get_line(line)
    }

    pub fn offset_to_line_col(
        &self,
        id: FileId,
        offset: usize,
    ) -> Option<(usize, usize)> {
        // Same rule: 0-based line/column.
        // End offset is exclusive; diagnostics will +1 if needed.
        self.get(id).offset_to_line_col(offset)
    }

    pub fn iter(&self) -> impl Iterator<Item = (FileId, &FileContent)> + '_ {
        self.files.iter().enumerate().map(|(i, f)| (FileId(i as u32), f))
    }

    pub fn num_files(&self) -> usize {
        self.files.len()
    }

    /// 根据路径查找对应的FileId
    pub fn get_file_id_by_path(&self, path: &Path) -> Option<FileId> {
        self.files
            .iter()
            .position(|f| f.path == path)
            .map(|idx| FileId(idx as u32))
    }
}

impl Default for FileRepo {
    fn default() -> Self {
        Self::new()
    }
}

/// 文件内容 —— 纯数据
pub struct FileContent {
    pub path: std::path::PathBuf,
    pub text: String,
    pub line_starts: Vec<usize>,
}

impl FileContent {
    pub fn new(path: std::path::PathBuf, text: String) -> Self {
        let line_starts = Self::compute_line_starts(&text);
        Self { path, text, line_starts }
    }

    pub fn from_file(path: &std::path::Path) -> std::io::Result<Self> {
        let text = std::fs::read_to_string(path)?;
        Ok(Self::new(path.to_path_buf(), text))
    }

    fn compute_line_starts(text: &str) -> Vec<usize> {
        let mut starts = vec![0];
        for (i, b) in text.as_bytes().iter().enumerate() {
            if *b == b'\n' {
                starts.push(i + 1);
            }
        }
        starts
    }

    pub fn full_path(&self) -> &std::path::Path {
        &self.path
    }

    pub fn display_name(&self) -> &str {
        self.path.file_name().and_then(|n| n.to_str()).unwrap_or("<unknown>")
    }

    pub fn line_count(&self) -> usize {
        self.line_starts.len()
    }

    pub fn get_line(&self, line: usize) -> Option<&str> {
        let idx = line.saturating_sub(1);
        if idx >= self.line_starts.len() {
            return None;
        }
        let start = self.line_starts[idx];
        let end = if idx + 1 < self.line_starts.len() {
            self.line_starts[idx + 1] - 1
        } else {
            self.text.len()
        };
        Some(&self.text[start..end])
    }

    pub fn offset_to_line_col(&self, offset: usize) -> Option<(usize, usize)> {
        let line_idx = self
            .line_starts
            .iter()
            .position(|&s| s > offset)
            .unwrap_or(self.line_starts.len())
            - 1;
        let col = offset - self.line_starts[line_idx];
        // Line/column are 0-based here.
        //
        // This is intentional:
        // - Span / FileMgr are IR-level constructs
        // - IR should speak machine, not humans
        // - Diagnostics, IDE and error reporting are responsible for +1
        //
        // Do NOT add +1 here, even if it "looks nicer".
        // If you want 1-based numbers, convert at the diagnostic boundary.
        //
        // Some((line_idx + 1, col + 1))
        //
        Some((line_idx, col))
    }
}
