//! 文件管理器 - 管理源文件加载、缓存和包含路径

use crate::base::{FileId, SourceMap, Diagnostics};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::fs;

/// 文件加载错误
#[derive(Debug, Clone)]
pub enum FileError {
    NotFound(String),
    IoError(String),
    RecursionDetected(String),
    MaxDepthExceeded(String),
    InvalidPath(String),
}

impl std::fmt::Display for FileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FileError::NotFound(path) => write!(f, "File not found: {}", path),
            FileError::IoError(msg) => write!(f, "I/O error: {}", msg),
            FileError::RecursionDetected(path) => write!(f, "Recursive include detected: {}", path),
            FileError::MaxDepthExceeded(path) => write!(f, "Include depth exceeded: {}", path),
            FileError::InvalidPath(path) => write!(f, "Invalid path: {}", path),
        }
    }
}

impl std::error::Error for FileError {}

/// 文件管理器
pub struct FileManager {
    loaded_files: HashMap<FileId, String>,
    path_to_id: HashMap<PathBuf, FileId>,
    include_paths: Vec<PathBuf>,
    file_cache: HashMap<PathBuf, String>,
    current_depth: usize,
    max_depth: usize,
    file_stack: VecDeque<PathBuf>,
}

impl FileManager {
    pub fn new() -> Self {
        Self {
            loaded_files: HashMap::new(),
            path_to_id: HashMap::new(),
            include_paths: Vec::new(),
            file_cache: HashMap::new(),
            current_depth: 0,
            max_depth: 64,
            file_stack: VecDeque::new(),
        }
    }

    pub fn add_include_path(&mut self, path: impl Into<PathBuf>) {
        let p = path.into();
        if p.exists() && p.is_dir() {
            self.include_paths.push(p);
        }
    }

    pub fn set_max_depth(&mut self, depth: usize) {
        self.max_depth = depth;
    }

    /// 加载文件并返回 FileId
    pub fn load_file(
        &mut self,
        path: impl AsRef<Path>,
        source_map: &mut SourceMap,
        _diagnostics: &mut Diagnostics,
    ) -> Result<FileId, FileError> {
        let path = path.as_ref();

        // 检查递归
        if self.file_stack.contains(&path.to_path_buf()) {
            return Err(FileError::RecursionDetected(path.display().to_string()));
        }

        // 检查深度
        if self.current_depth >= self.max_depth {
            return Err(FileError::MaxDepthExceeded(path.display().to_string()));
        }

        // 检查是否已加载
        if let Some(&id) = self.path_to_id.get(path) {
            return Ok(id);
        }

        // 解析路径
        let resolved_path = self.resolve_path(path)?;

        // 读取文件
        let content = self.read_file(&resolved_path)?;

        // 添加到 SourceMap
        let file_id = source_map.add_file(path.display().to_string(), content.clone());

        // 记录
        self.loaded_files.insert(file_id, content);
        self.path_to_id.insert(resolved_path, file_id);

        Ok(file_id)
    }

    pub fn load_file_content(
        &mut self,
        path: impl AsRef<Path>,
        source_map: &mut SourceMap,
        diagnostics: &mut Diagnostics,
    ) -> Result<(FileId, String), FileError> {
        let file_id = self.load_file(path, source_map, diagnostics)?;
        let content = self.loaded_files.get(&file_id).unwrap().clone();
        Ok((file_id, content))
    }

    fn resolve_path(&self, path: &Path) -> Result<PathBuf, FileError> {
        if path.exists() && path.is_file() {
            return Ok(path.to_path_buf());
        }

        for include_path in &self.include_paths {
            let candidate = include_path.join(path);
            if candidate.exists() && candidate.is_file() {
                return Ok(candidate);
            }
        }

        if let Ok(current_dir) = std::env::current_dir() {
            let candidate = current_dir.join(path);
            if candidate.exists() && candidate.is_file() {
                return Ok(candidate);
            }
        }

        Err(FileError::NotFound(path.display().to_string()))
    }

    fn read_file(&mut self, path: &Path) -> Result<String, FileError> {
        if let Some(content) = self.file_cache.get(path) {
            return Ok(content.clone());
        }

        match fs::read_to_string(path) {
            Ok(content) => Ok(content),
            Err(e) => Err(FileError::IoError(e.to_string())),
        }
    }

    pub fn enter_file(&mut self, path: &Path) {
        self.current_depth += 1;
        self.file_stack.push_back(path.to_path_buf());
    }

    pub fn exit_file(&mut self) {
        self.current_depth = self.current_depth.saturating_sub(1);
        self.file_stack.pop_back();
    }

    pub fn get_content(&self, file_id: FileId) -> Option<&str> {
        self.loaded_files.get(&file_id).map(|s| s.as_str())
    }

    pub fn get_path(&self, file_id: FileId) -> Option<&Path> {
        self.path_to_id
            .iter()
            .find(|(_, id)| **id == file_id)  // 修复：使用 **id 解引用
            .map(|(path, _)| path.as_path())
    }

    pub fn is_loaded(&self, path: &Path) -> bool {
        self.path_to_id.contains_key(path)
    }

    pub fn loaded_count(&self) -> usize {
        self.loaded_files.len()
    }

    pub fn clear_cache(&mut self) {
        self.loaded_files.clear();
        self.path_to_id.clear();
        self.file_cache.clear();
        self.file_stack.clear();
        self.current_depth = 0;
    }
}

impl Default for FileManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_file_manager_new() {
        let fm = FileManager::new();
        assert_eq!(fm.loaded_count(), 0);
        assert_eq!(fm.current_depth, 0);
        assert_eq!(fm.max_depth, 64);
    }

    #[test]
    fn test_add_include_path() {
        let mut fm = FileManager::new();
        let current_dir = std::env::current_dir().unwrap();
        fm.add_include_path(current_dir.clone());
        fm.add_include_path("/nonexistent/path");
        assert_eq!(fm.include_paths.len(), 1);
    }

    #[test]
    fn test_set_max_depth() {
        let mut fm = FileManager::new();
        fm.set_max_depth(128);
        assert_eq!(fm.max_depth, 128);
    }

    #[test]
    fn test_enter_exit_file() {
        let mut fm = FileManager::new();
        let path = PathBuf::from("test.v");

        assert_eq!(fm.current_depth, 0);
        assert!(fm.file_stack.is_empty());

        fm.enter_file(&path);
        assert_eq!(fm.current_depth, 1);
        assert_eq!(fm.file_stack.len(), 1);

        fm.exit_file();
        assert_eq!(fm.current_depth, 0);
        assert!(fm.file_stack.is_empty());
    }

    #[test]
    fn test_path_resolution() {
        let mut fm = FileManager::new();
        let current_dir = std::env::current_dir().unwrap();
        fm.add_include_path(current_dir);

        let result = fm.resolve_path(Path::new("Cargo.toml"));
        assert!(result.is_ok());
    }
}
