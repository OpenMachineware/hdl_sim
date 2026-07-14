//! 文件管理器 - 管理所有源文件
//!
//! # 职责
//! - 分配唯一的 FileId
//! - 存储文件路径和内容
//! - 提供行号/列号查询
//! - 支持多文件编译

use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

// ============================================================================
// FileId
// ============================================================================

/// 文件 ID - 全局唯一标识符
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FileId(pub u32);

impl FileId {
    pub const INVALID: Self = FileId(u32::MAX);

    pub fn is_valid(&self) -> bool {
        self.0 != u32::MAX
    }
}

impl fmt::Display for FileId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "file_{}", self.0)
    }
}

// ============================================================================
// FileContent - 文件内容
// ============================================================================

/// 文件内容（包含行索引）
#[derive(Debug, Clone)]
pub struct FileContent {
    /// 文件路径
    pub path: PathBuf,
    /// 文件内容（UTF-8 字符串）
    pub text: String,
    /// 行起始偏移量（每行在 text 中的起始字节位置）
    pub line_starts: Vec<usize>,
}

impl FileContent {
    /// 从字符串创建文件内容
    pub fn new(path: PathBuf, text: String) -> Self {
        let line_starts = Self::compute_line_starts(&text);
        FileContent { path, text, line_starts }
    }

    /// 从文件读取
    pub fn from_file(path: &Path) -> std::io::Result<Self> {
        let text = std::fs::read_to_string(path)?;
        Ok(Self::new(path.to_path_buf(), text))
    }

    /// 计算行起始位置
    fn compute_line_starts(text: &str) -> Vec<usize> {
        let mut starts = vec![0];
        for (idx, ch) in text.char_indices() {
            if ch == '\n' {
                starts.push(idx + 1);
            }
        }
        starts
    }

    /// 获取文件中的行数
    pub fn line_count(&self) -> usize {
        self.line_starts.len()
    }

    /// 获取指定行的内容（0-based）
    pub fn get_line(&self, line: usize) -> Option<&str> {
        if line >= self.line_starts.len() {
            return None;
        }

        let start = self.line_starts[line];
        let end = if line + 1 < self.line_starts.len() {
            self.line_starts[line + 1] - 1
        } else {
            self.text.len()
        };

        // 去除行尾的换行符
        let mut end = end;
        while end > start && self.text.as_bytes()[end - 1] == b'\n' {
            end -= 1;
        }
        while end > start && self.text.as_bytes()[end - 1] == b'\r' {
            end -= 1;
        }

        Some(&self.text[start..end])
    }

    /// 将字节偏移转换为行列位置
    pub fn offset_to_line_col(&self, offset: usize) -> Option<(usize, usize)> {
        if offset > self.text.len() {
            return None;
        }

        // 二分查找行
        let line = match self.line_starts.binary_search(&offset) {
            Ok(idx) => idx,
            Err(idx) => idx - 1,
        };

        if line >= self.line_starts.len() {
            return None;
        }

        let col = offset - self.line_starts[line];
        Some((line, col))
    }

    /// 获取文件全路径的显示名称
    pub fn display_name(&self) -> &str {
        self.path.file_name().and_then(|n| n.to_str()).unwrap_or("<unknown>")
    }

    /// 获取文件全路径
    pub fn full_path(&self) -> &Path {
        &self.path
    }

    /// 获取文件内容总字符数
    pub fn len(&self) -> usize {
        self.text.len()
    }

    /// 检查文件是否为空
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }
}

// ============================================================================
// FileMgr - 文件管理器
// ============================================================================

/// 文件管理器
pub struct FileMgr {
    /// 所有文件的存储
    files: Vec<FileContent>,
    /// 从路径到 FileId 的映射
    path_to_id: HashMap<PathBuf, FileId>,
    /// FileId 生成器
    next_id: AtomicU32,
}

impl FileMgr {
    /// 创建新的文件管理器
    pub fn new() -> Self {
        FileMgr {
            files: Vec::with_capacity(32),
            path_to_id: HashMap::with_capacity(32),
            next_id: AtomicU32::new(0),
        }
    }

    // ========================================================================
    // 文件添加
    // ========================================================================

    /// 添加内存中的文件（从字符串）
    pub fn add_memory_file(
        &mut self,
        path: PathBuf,
        content: String,
    ) -> FileId {
        // 检查是否已存在
        if let Some(&id) = self.path_to_id.get(&path) {
            // 防呆：虚拟文件不允许 dedup
            if path.to_string_lossy().starts_with('<') {
                panic!("virtual file path must be unique: {:?}", path);
            }
            return id;
        }

        let id = self.alloc_id();
        let file = FileContent::new(path.clone(), content);
        self.files.push(file);
        self.path_to_id.insert(path, id);
        id
    }

    /// 添加磁盘文件
    pub fn add_disk_file(&mut self, path: &Path) -> std::io::Result<FileId> {
        let canonical = path.canonicalize()?;

        // 检查是否已存在
        if let Some(&id) = self.path_to_id.get(&canonical) {
            return Ok(id);
        }

        let id = self.alloc_id();
        let file = FileContent::from_file(path)?;
        self.files.push(file);
        self.path_to_id.insert(canonical, id);
        Ok(id)
    }

    /// 添加虚拟文件（用于宏展开或生成代码）
    pub fn add_virtual_file(&mut self, name: &str, content: String) -> FileId {
        let path = PathBuf::from(format!("<{}>", name));
        self.add_memory_file(path, content)
    }

    // ========================================================================
    // 文件查询
    // ========================================================================

    /// 获取文件内容
    pub fn get_file(&self, id: FileId) -> Option<&FileContent> {
        self.files.get(id.0 as usize)
    }

    /// 通过路径查找文件
    pub fn find_by_path(&self, path: &Path) -> Option<FileId> {
        self.path_to_id.get(path).copied()
    }

    /// 获取文件路径
    pub fn get_path(&self, id: FileId) -> Option<&Path> {
        self.get_file(id).map(|f| f.path.as_path())
    }

    /// 获取文件路径的显示名称
    pub fn get_display_name(&self, id: FileId) -> Option<&str> {
        self.get_file(id).map(|f| f.display_name())
    }

    /// 获取文件内容
    pub fn get_content(&self, id: FileId) -> Option<&str> {
        self.get_file(id).map(|f| f.text.as_str())
    }

    /// 获取文件行数
    pub fn get_line_count(&self, id: FileId) -> Option<usize> {
        self.get_file(id).map(|f| f.line_count())
    }

    /// 将字节偏移转换为行列位置
    pub fn offset_to_line_col(
        &self,
        id: FileId,
        offset: usize,
    ) -> Option<(usize, usize)> {
        self.get_file(id).and_then(|f| f.offset_to_line_col(offset))
    }

    /// 获取指定行的内容
    pub fn get_line(&self, id: FileId, line: usize) -> Option<&str> {
        self.get_file(id).and_then(|f| f.get_line(line))
    }

    /// 获取文件总数
    pub fn num_files(&self) -> usize {
        self.files.len()
    }

    /// 遍历所有文件
    pub fn iter(&self) -> impl Iterator<Item = (FileId, &FileContent)> + '_ {
        self.files
            .iter()
            .enumerate()
            .map(|(id, file)| (FileId(id as u32), file))
    }

    // ========================================================================
    // 内部方法
    // ========================================================================

    fn alloc_id(&self) -> FileId {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        FileId(id)
    }
}

impl Default for FileMgr {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_file_content_line_starts() {
        let text = "line1\nline2\nline3".to_string();
        let file = FileContent::new(PathBuf::from("test.sv"), text);

        assert_eq!(file.line_starts, vec![0, 6, 12]);
        assert_eq!(file.line_count(), 3);
        assert_eq!(file.get_line(0), Some("line1"));
        assert_eq!(file.get_line(1), Some("line2"));
        assert_eq!(file.get_line(2), Some("line3"));
    }

    #[test]
    fn test_file_content_line_col() {
        let text = "line1\nline2\nline3".to_string();
        let file = FileContent::new(PathBuf::from("test.sv"), text);

        assert_eq!(file.offset_to_line_col(0), Some((0, 0))); // 'l'
        assert_eq!(file.offset_to_line_col(5), Some((0, 5))); // '1'
        assert_eq!(file.offset_to_line_col(6), Some((1, 0))); // 'l' of line2
        assert_eq!(file.offset_to_line_col(11), Some((1, 5))); // '2'
        assert_eq!(file.offset_to_line_col(12), Some((2, 0))); // 'l' of line3
    }

    #[test]
    fn test_file_mgr_add_memory_file() {
        let mut mgr = FileMgr::new();

        let id = mgr.add_memory_file(
            PathBuf::from("test.sv"),
            "module test;\nendmodule".to_string(),
        );

        assert!(id.is_valid());
        assert_eq!(mgr.num_files(), 1);
        assert_eq!(mgr.get_display_name(id), Some("test.sv"));
        assert_eq!(mgr.get_line_count(id), Some(2));
        assert_eq!(mgr.get_line(id, 0), Some("module test;"));
        assert_eq!(mgr.get_line(id, 1), Some("endmodule"));
    }

    #[test]
    fn test_file_mgr_dedup() {
        let mut mgr = FileMgr::new();

        let path = PathBuf::from("test.sv");
        let id1 = mgr.add_memory_file(path.clone(), "content1".to_string());
        let id2 = mgr.add_memory_file(path.clone(), "content2".to_string());

        assert_eq!(id1, id2);
        assert_eq!(mgr.num_files(), 1);
        // 内容不会被覆盖
        assert_eq!(mgr.get_content(id1), Some("content1"));
    }

    #[test]
    fn test_virtual_file() {
        let mut mgr = FileMgr::new();

        let id = mgr
            .add_virtual_file("macro_expansion", "generated code".to_string());

        assert!(id.is_valid());
        assert_eq!(mgr.get_display_name(id), Some("<macro_expansion>"));
        assert_eq!(mgr.get_content(id), Some("generated code"));
    }
}
