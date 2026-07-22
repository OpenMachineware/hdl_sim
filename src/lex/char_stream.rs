//! 字符流管理 - 零拷贝源文件访问
use crate::base::{FileId, FileRepo, Span};
use std::ops::Range;

pub struct CharStream<'a> {
    repo: &'a FileRepo,
    current_file: FileId,
    pos: usize,
    line: usize,
    col: usize,
    expansion_map: Vec<ExpansionEntry>,
}

#[derive(Debug, Clone)]
pub struct ExpansionEntry {
    pub expanded_range: Range<usize>,
    pub original_span: Span,
    pub macro_def_span: Span,
}

impl<'a> CharStream<'a> {
    pub fn new(repo: &'a FileRepo, file_id: FileId) -> Self {
        // 用 get_content 拿字符串
        let content = repo.get_content(file_id);
        // 打印核心信息
        eprintln!(
            "[CHAR_STREAM_NEW] file_id={:?}, content_len={}, initial_pos=0",
            file_id,
            content.len()
        );
        // 打印前26字节，正好是你src的长度
        eprintln!(
            "[CHAR_STREAM_NEW] first 26 bytes of content: {:?}",
            &content.as_bytes()[..26.min(content.len())]
        );
        // 打印你src的字节，对比用
        eprintln!(
            "[CHAR_STREAM_NEW] your test src bytes: {:?}",
            "reg [7:0] 数据 = \"😄\";".as_bytes()
        );

        // 原有的初始化逻辑，重点看这里的 pos 初始值！
        let pos = 0; // ⚠️ 看看你代码里这里是不是被写成 26 了？
        eprintln!("[CHAR_STREAM_NEW] actual initial pos: {}", pos);

        let pos = 0; // 或者看看这里是不是被设成了26？
        eprintln!("[CHAR_STREAM_NEW] initial pos={}", pos);

        Self {
            repo,
            current_file: file_id,
            pos: 0,
            line: 0,
            col: 0,
            expansion_map: Vec::new(),
        }
    }

    fn content(&self) -> &'a str {
        self.repo.get_content(self.current_file)
    }

    /// 获取 [start..end) 范围的文本切片
    pub fn get_content_slice(&self, start: usize, end: usize) -> String {
        let content = self.content();
        if start < content.len() && end <= content.len() {
            content[start..end].to_string()
        } else {
            String::new()
        }
    }

    pub fn file_id(&self) -> FileId {
        self.current_file
    }

    pub fn current_file(&self) -> FileId {
        self.current_file
    }

    pub fn pos(&self) -> usize {
        self.pos
    }

    #[cfg(debug_assertions)]
    pub fn set_pos(&mut self, pos: usize) {
        // 不变价1：pos不能超出当前文件的长度
        debug_assert!(
            pos <= self.content().len(),
            "CharStream::set_pos: pos {} exceeds file length {}",
            pos,
            self.content().len()
        );
        // 不变价2：pos不能落在UTF-8多字节字符的连续字节上
        // UTF-8规范：连续字节最高两位为10xxxxxx，即 (b & 0xC0) == 0x80
        if pos > 0 && pos < self.content().len() {
            let b = self.content().as_bytes()[pos];
            debug_assert!(
                (b & 0xC0) != 0x80,
                "CharStream::set_pos: pos {} lands in middle of UTF-8 character (byte: 0x{:02X})",
                pos,
                b
            );
        }
        self.pos = pos;
    }

    pub fn line(&self) -> usize {
        self.line
    }

    pub fn set_line(&mut self, line: usize) {
        self.line = line;
    }

    pub fn col(&self) -> usize {
        self.col
    }

    pub fn set_col(&mut self, col: usize) {
        self.col = col;
    }

    pub fn get_content(&self) -> &'a str {
        self.content()
    }

    pub fn peek_char(&self) -> Option<char> {
        self.content()[self.pos..].chars().next()
    }

    pub fn next_char(&mut self) -> Option<char> {
        let ch = self.content()[self.pos..].chars().next()?;
        if ch == '\n' {
            self.line += 1;
            self.col = 0;
        } else {
            self.col += 1;
        }
        self.pos += ch.len_utf8();
        Some(ch)
    }

    pub fn lookahead(&self, n: usize) -> Option<char> {
        let mut idx = self.pos;
        for _ in 0..n {
            let ch = self.content()[idx..].chars().next()?;
            idx += ch.len_utf8();
        }
        self.content()[idx..].chars().next()
    }

    pub fn peek_char_at(&self, offset: usize) -> Option<char> {
        let mut idx = self.pos;
        for _ in 0..offset {
            let ch = self.content()[idx..].chars().next()?;
            idx += ch.len_utf8();
        }
        self.content()[idx..].chars().next()
    }

    pub fn span_from_current(&self, len: usize) -> Span {
        Span::new(self.current_file, self.pos, self.pos + len)
    }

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

    /// 切换文件 - 所有文件都在同一个 FileRepo 里，只需改 FileId
    pub fn switch_file(&mut self, file_id: FileId) {
        self.current_file = file_id;
        self.pos = 0;
        self.line = 0;
        self.col = 0;
    }

    pub fn is_eof(&self) -> bool {
        self.pos >= self.content().len()
    }

    pub fn skip_whitespace(&mut self) {
        while let Some(ch) = self.peek_char() {
            if ch.is_whitespace() && ch != '\n' {
                self.next_char();
            } else {
                break;
            }
        }
    }

    pub fn starts_with_after_backtick(&self, s: &str) -> bool {
        s.chars().enumerate().all(|(i, c)| self.lookahead(i + 1) == Some(c))
    }
}
