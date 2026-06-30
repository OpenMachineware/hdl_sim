//! 源码映射 - 管理所有源文件及其位置信息

use std::collections::HashMap;
use super::{FileId, Span, Location};

/// 源文件信息
#[derive(Debug, Clone)]
pub struct SourceFile {
    pub path: String,
    pub content: String,
    /// 每行的起始字节偏移
    pub line_starts: Vec<usize>,
}

/// 源码映射 - 管理所有源文件
pub struct SourceMap {
    files: Vec<SourceFile>,
    /// 从文件路径到FileId的映射（用于快速查找）
    path_to_id: HashMap<String, FileId>,
}

impl SourceMap {
    /// 创建新的SourceMap
    pub fn new() -> Self {
        Self {
            files: Vec::new(),
            path_to_id: HashMap::new(),
        }
    }

    /// 添加源文件
    pub fn add_file(&mut self, path: String, content: String) -> FileId {
        let line_starts = Self::compute_line_starts(&content);

        let file = SourceFile {
            path: path.clone(),
            content,
            line_starts,
        };

        let file_id = FileId(self.files.len());
        self.files.push(file);
        self.path_to_id.insert(path, file_id);

        file_id
    }

    /// 计算每行的起始字节偏移
    fn compute_line_starts(content: &str) -> Vec<usize> {
        let mut starts = vec![0];
        for (idx, ch) in content.char_indices() {
            if ch == '\n' {
                starts.push(idx + 1);
            }
        }
        starts
    }

    /// 获取文件内容
    pub fn get_content(&self, file_id: FileId) -> Option<&str> {
        self.files.get(file_id.0).map(|f| f.content.as_str())
    }

    /// 获取文件路径
    pub fn get_path(&self, file_id: FileId) -> Option<&str> {
        self.files.get(file_id.0).map(|f| f.path.as_str())
    }

    /// 通过路径查找文件ID
    pub fn find_file(&self, path: &str) -> Option<FileId> {
        self.path_to_id.get(path).copied()
    }

    /// 获取Span对应的行号和列号（从1开始）
    pub fn get_location(&self, span: Span) -> Option<Location> {
        let file = self.files.get(span.file_id.0)?;
        let line_starts = &file.line_starts;

        // 找到包含 span.start 的行
        // 二分查找最后一个 <= span.start 的 line_start
        let line_idx = match line_starts.binary_search(&span.start) {
            Ok(idx) => idx,
            Err(idx) => idx - 1,
        };

        if line_idx >= line_starts.len() {
            return None;
        }

        let line_start = line_starts[line_idx];
        let col = span.start - line_start + 1; // 列从1开始

        Some(Location {
            line: line_idx + 1, // 行从1开始
            col,
        })
    }

    /// 获取Span对应的行内容
    pub fn get_line_content(&self, span: Span) -> Option<String> {
        let file = self.files.get(span.file_id.0)?;
        let line_starts = &file.line_starts;

        let line_idx = match line_starts.binary_search(&span.start) {
            Ok(idx) => idx,
            Err(idx) => idx - 1,
        };

        if line_idx >= line_starts.len() {
            return None;
        }

        let line_start = line_starts[line_idx];
        let line_end = if line_idx + 1 < line_starts.len() {
            line_starts[line_idx + 1] - 1 // 不包括换行符
        } else {
            file.content.len()
        };

        Some(file.content[line_start..line_end].to_string())
    }

    /// 获取Span的上下文（包括前后行）
    pub fn get_context(&self, span: Span, lines_around: usize) -> Option<String> {
        let file = self.files.get(span.file_id.0)?;
        let line_starts = &file.line_starts;

        let line_idx = match line_starts.binary_search(&span.start) {
            Ok(idx) => idx,
            Err(idx) => idx - 1,
        };

        let start_line = if line_idx >= lines_around { line_idx - lines_around } else { 0 };
        let end_line = std::cmp::min(line_idx + lines_around + 1, line_starts.len());

        let mut result = String::new();
        for i in start_line..end_line {
            let start = line_starts[i];
            let end = if i + 1 < line_starts.len() {
                line_starts[i + 1] - 1
            } else {
                file.content.len()
            };

            let line_num = i + 1;
            let line_content = &file.content[start..end];
            result.push_str(&format!("{}: {}\n", line_num, line_content));

            // 如果是错误行，添加标记
            if i == line_idx {
                if let Some(location) = self.get_location(span) {
                    let padding = " ".repeat(location.col - 1 + 3); // +3 for line number and colon
                    result.push_str(&format!("{}^\n", padding));
                }
            }
        }

        Some(result)
    }

    /// 获取源文件的数量
    pub fn file_count(&self) -> usize {
        self.files.len()
    }

    /// 获取所有文件路径
    pub fn all_paths(&self) -> Vec<&str> {
        self.files.iter().map(|f| f.path.as_str()).collect()
    }
}

impl Default for SourceMap {
    fn default() -> Self {
        Self::new()
    }
}

// src/base/source_map.rs 的测试部分
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_source_map() {
        let mut source_map = SourceMap::new();

        let content = "module test;\n  wire a;\n  wire b;\nendmodule\n";
        let file_id = source_map.add_file("test.v".to_string(), content.to_string());

        // 测试获取位置
        let span = Span::new(file_id, 15, 16); // "a"的位置
        let location = source_map.get_location(span);
        assert_eq!(location, Some(Location::new(2, 3))); // 第2行，第3列

        // 测试获取行内容
        let line = source_map.get_line_content(span);
        assert_eq!(line, Some("  wire a;".to_string()));

        // 测试获取上下文
        let context = source_map.get_context(span, 1);
        assert!(context.is_some());
        // 不再打印，避免测试输出干扰
    }

    #[test]
    fn test_line_starts() {
        let content = "line1\nline2\nline3";
        let starts = SourceMap::compute_line_starts(content);
        assert_eq!(starts, vec![0, 6, 12]);
    }

    #[test]
    fn test_find_file() {
        let mut source_map = SourceMap::new();
        let file_id = source_map.add_file("test.v".to_string(), "content".to_string());

        let found = source_map.find_file("test.v");
        assert_eq!(found, Some(file_id));

        let not_found = source_map.find_file("nonexistent.v");
        assert_eq!(not_found, None);
    }

    #[test]
    fn test_file_count() {
        let mut source_map = SourceMap::new();
        assert_eq!(source_map.file_count(), 0);

        source_map.add_file("file1.v".to_string(), "".to_string());
        source_map.add_file("file2.v".to_string(), "".to_string());

        assert_eq!(source_map.file_count(), 2);
    }
}
