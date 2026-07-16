//! 字符流管理 - 零拷贝源文件访问

use crate::base::{FileId, FileMgr, Span};
use std::ops::Range;

// ============================================================================
// CharStream
// ============================================================================

/// 字符流 - 提供对源文件的零拷贝字符访问
pub struct CharStream<'a> {
    file_mgr: &'a FileMgr,
    current_file: FileId,
    /// 当前读取位置 (字节偏移)
    pos: usize,
    /// 当前行号 (0-based)
    line: usize,
    /// 当前列号 (0-based)
    col: usize,
    /// 宏展开映射: 展开后位置 → 原始位置
    expansion_map: Vec<ExpansionEntry>,
}

/// 宏展开映射条目
#[derive(Debug, Clone)]
pub struct ExpansionEntry {
    /// 展开后的范围 (在展开后的文本中)
    pub expanded_range: Range<usize>,
    /// 原始位置 (在源文件中)
    pub original_span: Span,
    /// 宏定义位置
    pub macro_def_span: Span,
}

impl<'a> CharStream<'a> {
    pub fn new(file_mgr: &'a FileMgr, file_id: FileId) -> Self {
        CharStream {
            file_mgr,
            current_file: file_id,
            pos: 0,
            line: 0,
            col: 0,
            expansion_map: Vec::new(),
        }
    }

    pub fn file_mgr(&self) -> &FileMgr {
        self.file_mgr
    }

    /// 获取当前字符 (不移动位置)
    pub fn peek_char(&self) -> Option<char> {
        let content = self.file_mgr.get_content(self.current_file)?;
        content[self.pos..].chars().next()
    }

    /// 获取当前字符并前进
    pub fn next_char(&mut self) -> Option<char> {
        let content = self.file_mgr.get_content(self.current_file)?;
        let ch = content[self.pos..].chars().next()?;
        if ch == '\n' {
            self.line += 1;
            self.col = 0;
        } else {
            self.col += 1;
        }
        self.pos += ch.len_utf8();
        Some(ch)
    }

    /// 向前看 N 个字符
    pub fn lookahead(&self, n: usize) -> Option<char> {
        let content = self.file_mgr.get_content(self.current_file)?;
        let mut idx = self.pos;
        for _ in 0..n {
            let ch = content[idx..].chars().next()?;
            idx += ch.len_utf8();
        }
        content[idx..].chars().next()
    }

    /// 查看当前偏移后的字符（不消耗）
    pub fn peek_char_at(&self, offset: usize) -> Option<char> {
        let content = self.file_mgr.get_content(self.current_file)?;
        let mut idx = self.pos;
        for _ in 0..offset {
            let ch = content[idx..].chars().next()?;
            idx += ch.len_utf8();
        }
        content[idx..].chars().next()
    }

    /// 获取当前位置的 Span
    pub fn current_span(&self, len: usize) -> Span {
        Span::new(self.current_file, self.pos, self.pos + len)
    }

    /// 获取当前位置的原始 Span (处理宏展开)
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

    /// 记录宏展开映射（仅由 Preprocessor 调用）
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

    /// 切换文件 (处理 `include)
    pub fn switch_file(&mut self, file_id: FileId) {
        self.current_file = file_id;
        self.pos = 0;
        self.line = 0;
        self.col = 0;
    }

    /// 检查是否到达文件末尾
    pub fn is_eof(&self) -> bool {
        self.pos
            >= self
                .file_mgr
                .get_content(self.current_file)
                .map_or(0, |c| c.len())
    }

    /// 获取当前位置 (字节偏移)
    pub fn pos(&self) -> usize {
        self.pos
    }

    #[allow(dead_code)]
    /// 设置当前位置（仅 Preprocessor 内部使用）
    pub(crate) fn set_pos(&mut self, pos: usize) {
        self.pos = pos;
    }

    /// 获取当前行号
    pub fn line(&self) -> usize {
        self.line
    }

    /// 获取当前列号
    pub fn col(&self) -> usize {
        self.col
    }

    /// 获取当前文件 ID
    pub fn file_id(&self) -> FileId {
        self.current_file
    }

    /// 跳过空格
    pub fn skip_whitespace(&mut self) {
        while let Some(ch) = self.peek_char() {
            if ch.is_whitespace() && ch != '\n' {
                self.next_char();
            } else {
                break;
            }
        }
    }

    /// 获取当前文件内容
    pub fn get_content(&self) -> Option<&str> {
        self.file_mgr.get_content(self.current_file)
    }
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::FileMgr;
    use std::path::PathBuf;

    #[test]
    fn test_char_stream_basic() {
        let mut file_mgr = FileMgr::new();
        let id = file_mgr.add_memory_file(
            PathBuf::from("test.sv"),
            "module test;\n    logic x;\nendmodule".to_string(),
        );
        let stream = CharStream::new(&file_mgr, id);

        assert_eq!(stream.file_id(), id);
        assert!(!stream.is_eof());
        assert_eq!(stream.pos(), 0);
        assert_eq!(stream.line(), 0);
        assert_eq!(stream.col(), 0);
    }
}
