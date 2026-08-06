//! 代码位置 - 表示代码范围
//!
//! # 设计
//! - Span 表示一个代码范围 (FileId + 起始/结束偏移)
//! - 支持合并、扩展、转换
//! - 用于错误报告、代码生成、调试信息

use crate::base::source_db::{FileId, SourceDb};
use std::fmt;

// ============================================================================
// Span
// ============================================================================

/// 代码范围
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Span {
    /// 文件 ID
    pub file: FileId,
    /// 起始字节偏移
    pub start: usize,
    /// 结束字节偏移 (exclusive)
    pub end: usize,
}

impl Span {
    /// 创建新的 Span
    #[inline]
    pub fn new(file: FileId, start: usize, end: usize) -> Self {
        debug_assert!(start <= end, "Span start must be <= end");
        Span { file, start, end }
    }

    /// 创建空 Span (位置在文件开头)
    #[inline]
    pub fn empty(file: FileId) -> Self {
        Span { file, start: 0, end: 0 }
    }

    /// 创建单个字节的 Span
    #[inline]
    pub fn byte(file: FileId, offset: usize) -> Self {
        Span { file, start: offset, end: offset + 1 }
    }

    /// 检查 Span 是否为空
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.start == self.end
    }

    /// 检查 Span 是否有效
    #[inline]
    pub fn is_valid(&self) -> bool {
        self.file.is_valid() && self.start <= self.end
    }

    /// 获取 Span 的长度
    #[inline]
    pub fn len(&self) -> usize {
        self.end - self.start
    }

    /// 合并两个 Span (必须在同一文件)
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

    /// 扩展 Span 到包含指定的偏移
    #[inline]
    pub fn extend_to(&self, offset: usize) -> Span {
        Span {
            file: self.file,
            start: self.start.min(offset),
            end: self.end.max(offset),
        }
    }

    /// 通过 SourceDb 获取行号和列号 (0-based)。
    /// INVALID file → None。
    pub fn line_col(&self, db: &SourceDb) -> Option<(usize, usize)> {
        if !self.file.is_valid() {
            return None;
        }
        db.line_col(self.file, self.start)
    }

    /// 通过 SourceDb 获取起止行号
    pub fn start_line(&self, db: &SourceDb) -> Option<usize> {
        self.line_col(db).map(|(line, _)| line)
    }

    /// 通过 SourceDb 获取起止列号
    pub fn start_col(&self, db: &SourceDb) -> Option<usize> {
        self.line_col(db).map(|(_, col)| col)
    }

    /// 获取结束位置的行列
    pub fn end_line_col(&self, db: &SourceDb) -> Option<(usize, usize)> {
        if !self.file.is_valid() {
            return None;
        }
        db.line_col(self.file, self.end)
    }

    /// 获取 Span 所在的文件路径
    pub fn file_path<'a>(
        &self,
        db: &'a SourceDb,
    ) -> Option<&'a std::path::Path> {
        if !self.file.is_valid() {
            return None;
        }
        Some(db.path(self.file))
    }

    /// 获取 Span 所在文件的显示名称
    pub fn file_display_name<'a>(&self, db: &'a SourceDb) -> Option<&'a str> {
        if !self.file.is_valid() {
            return None;
        }
        Some(db.display_name(self.file))
    }

    /// 获取 Span 所在的行内容
    pub fn line_content<'a>(&self, db: &'a SourceDb) -> Option<&'a str> {
        let (line, _) = self.line_col(db)?;
        db.line(self.file, line)
    }

    /// 获取 Span 的代码片段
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
// 常用 Span 常量
// ============================================================================

/// 无效 Span
pub const DUMMY_SPAN: Span = Span { file: FileId::INVALID, start: 0, end: 0 };

// ============================================================================
// Spanned - 带位置的信息
// ============================================================================

/// 带 Span 的包装类型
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
// 测试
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

        // 测试结束位置
        let end_line = span.end_line_col(&db).unwrap();
        assert_eq!(end_line, (0, 5)); // "module" 在第0行，结束于第5列
    }

    #[test]
    fn test_span_snippet() {
        let (db, span) = setup();

        // span 是 0..5，内容是 "modul"
        let snippet = span.snippet(&db).unwrap();
        assert_eq!(snippet, "modul");

        // 测试完整的 "module"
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
