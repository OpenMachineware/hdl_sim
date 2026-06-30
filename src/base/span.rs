//! 源码位置信息 - 用于错误报告和调试

use std::fmt;

/// 文件ID - 用于标识不同源文件
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FileId(pub usize);

impl FileId {
    pub fn new(id: usize) -> Self {
        Self(id)
    }
}

/// 源码位置范围 - 包含文件ID和字节偏移
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub file_id: FileId,
    pub start: usize,  // 起始字节偏移（包含）
    pub end: usize,    // 结束字节偏移（不包含）
}

impl Span {
    /// 创建新的Span
    pub fn new(file_id: FileId, start: usize, end: usize) -> Self {
        Self { file_id, start, end }
    }

    /// 创建一个"空"的Span（用于没有位置信息的情况）
    pub fn dummy() -> Self {
        Self {
            file_id: FileId(0),
            start: 0,
            end: 0,
        }
    }

    /// 检查Span是否有效
    pub fn is_valid(&self) -> bool {
        self.start < self.end
    }

    /// 获取Span的长度
    pub fn len(&self) -> usize {
        self.end - self.start
    }

    /// 合并两个Span（取最小start和最大end）
    pub fn merge(self, other: Self) -> Self {
        assert_eq!(self.file_id, other.file_id, "Cannot merge spans from different files");
        Self {
            file_id: self.file_id,
            start: std::cmp::min(self.start, other.start),
            end: std::cmp::max(self.end, other.end),
        }
    }

    /// 检查Span是否包含某个位置
    pub fn contains(&self, pos: usize) -> bool {
        self.start <= pos && pos < self.end
    }

    /// 检查两个Span是否重叠
    pub fn overlaps(&self, other: &Self) -> bool {
        if self.file_id != other.file_id {
            return false;
        }
        self.start < other.end && other.start < self.end
    }
}

impl fmt::Display for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_valid() {
            write!(f, "{}:{}..{}", self.file_id.0, self.start, self.end)
        } else {
            write!(f, "<invalid>")
        }
    }
}

/// 位置信息 - 包含行号和列号（从1开始）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Location {
    pub line: usize,
    pub col: usize,
}

impl Location {
    pub fn new(line: usize, col: usize) -> Self {
        Self { line, col }
    }
}

impl fmt::Display for Location {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.line, self.col)
    }
}

// src/base/span.rs 的测试部分（已经正确）
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_span_operations() {
        let file_id = FileId(1);
        let span1 = Span::new(file_id, 10, 20);
        let span2 = Span::new(file_id, 15, 25);

        assert!(span1.is_valid());
        assert_eq!(span1.len(), 10);
        assert!(span1.contains(15));
        assert!(!span1.contains(25));
        assert!(span1.overlaps(&span2));

        let merged = span1.merge(span2);
        assert_eq!(merged.start, 10);
        assert_eq!(merged.end, 25);
    }

    #[test]
    fn test_dummy_span() {
        let span = Span::dummy();
        assert!(!span.is_valid());
        assert_eq!(span.len(), 0);
    }
}
