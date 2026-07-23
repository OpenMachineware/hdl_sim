//! 文件管理器 - 负责分配 FileId 和注册文件内容到 FileRepo
use crate::base::{FileContent, FileRepo};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// 文件 ID - 全局唯一标识符
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FileId(pub u32);

impl FileId {
    pub const INVALID: Self = FileId(u32::MAX);
    pub fn is_valid(&self) -> bool {
        self.0 != u32::MAX
    }
}

impl std::fmt::Display for FileId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "file_{}", self.0)
    }
}

/// 文件管理器
pub struct FileMgr {
    pub(super) repo: FileRepo,
    path_to_id: HashMap<PathBuf, FileId>,
    next_id: AtomicU32,
}

impl FileMgr {
    pub fn new() -> Self {
        Self {
            repo: FileRepo::new(),
            path_to_id: HashMap::with_capacity(32),
            next_id: AtomicU32::new(0),
        }
    }

    /// 暴露只读仓库
    pub fn repo(&self) -> &FileRepo {
        &self.repo
    }

    fn alloc_id(&self) -> FileId {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        FileId(id)
    }

    pub fn add_memory_file(
        &mut self,
        path: PathBuf,
        content: String,
    ) -> FileId {
        if let Some(&id) = self.path_to_id.get(&path) {
            if path.to_string_lossy().starts_with('<') {
                panic!("virtual file path must be unique: {:?}", path);
            }
            return id;
        }
        let id = self.alloc_id();
        self.repo.files.push(FileContent::new(path.clone(), content));
        self.path_to_id.insert(path, id);
        id
    }

    pub fn add_disk_file(&mut self, path: &Path) -> std::io::Result<FileId> {
        let canonical = path.canonicalize()?;
        if let Some(&id) = self.path_to_id.get(&canonical) {
            return Ok(id);
        }
        let id = self.alloc_id();
        let file = FileContent::from_file(path)?;
        self.repo.files.push(file);
        self.path_to_id.insert(canonical, id);
        Ok(id)
    }

    pub fn add_virtual_file(&mut self, name: &str, content: String) -> FileId {
        let path = PathBuf::from(format!("<{}>", name));
        self.add_memory_file(path, content)
    }

    // --- 委托给 repo 的便捷方法 ---
    pub fn get_file(&self, id: FileId) -> Option<&FileContent> {
        self.repo.files.get(id.0 as usize)
    }

    pub fn get_content(&self, id: FileId) -> Option<&str> {
        Some(self.repo.get_content(id))
    }

    pub fn get_path(&self, id: FileId) -> Option<&Path> {
        Some(self.repo.get_path(id))
    }

    pub fn get_display_name(&self, id: FileId) -> Option<&str> {
        Some(self.repo.get_display_name(id))
    }

    pub fn get_line_count(&self, id: FileId) -> Option<usize> {
        Some(self.repo.get_line_count(id))
    }

    pub fn get_line(&self, id: FileId, line: usize) -> Option<&str> {
        self.repo.get_line(id, line)
    }

    pub fn offset_to_line_col(
        &self,
        id: FileId,
        offset: usize,
    ) -> Option<(usize, usize)> {
        // Same rule: 0-based line/column.
        // End offset is exclusive; diagnostics will +1 if needed.
        self.repo.offset_to_line_col(id, offset)
    }

    pub fn find_by_path(&self, path: &Path) -> Option<FileId> {
        self.path_to_id.get(path).copied()
    }

    pub fn num_files(&self) -> usize {
        self.repo.num_files()
    }
}

impl Default for FileMgr {
    fn default() -> Self {
        Self::new()
    }
}
