//! LexToken - 词法分析主控制器

use crate::base::{FileId, FileMgr, Span, SymbolPool};
use crate::lex::char_stream::CharStream;
use crate::lex::error::LexError;
use crate::lex::lexer::Lexer;
use crate::lex::preprocessor::{MacroCall, PreprocessResult, Preprocessor};
use crate::lex::token::{Token, TokenKind};
use std::collections::VecDeque;
use std::path::PathBuf;

// ========================================================================
// LexToken
// ========================================================================

pub struct LexToken<'a> {
    stream: CharStream,
    preprocessor: Preprocessor,
    lexer: Lexer,
    symbols: &'a mut SymbolPool<'a>, // 唯一持有者
    file_mgr: &'a mut FileMgr,

    file_stack: Vec<FileStackEntry>,
    text_queue: VecDeque<String>,
    current_text: String,
    current_pos: usize,
    token_buffer: Vec<Token>,
    eof: bool,
    errors: Vec<LexError>,
}

struct FileStackEntry {
    file_id: FileId,
    pos: usize,
    line: usize,
    col: usize,
    text_queue: VecDeque<String>,
    current_text: String,
    current_pos: usize,
}

impl<'a> LexToken<'a> {
    pub fn new(
        file_mgr: &'a mut FileMgr,
        file_id: FileId,
        symbols: &'a mut SymbolPool<'a>,
        include_paths: Vec<PathBuf>,
    ) -> Self {
        // CharStream 只借用不可变的 file_mgr
        let stream = CharStream::new(file_mgr, file_id);
        let preprocessor = Preprocessor::new(file_id, include_paths);
        let lexer = Lexer::new();

        LexToken {
            stream,
            preprocessor,
            lexer,
            symbols,
            file_mgr,
            file_stack: Vec::new(),
            text_queue: VecDeque::new(),
            current_text: String::new(),
            current_pos: 0,
            token_buffer: Vec::new(),
            eof: false,
            errors: Vec::new(),
        }
    }

    // ========================================================================
    // 主逻辑
    // ========================================================================

    pub fn next_token(&mut self) -> Option<Result<Token, LexError>> {
        if self.eof {
            return None;
        }

        if let Some(token) = self.token_buffer.pop() {
            return Some(Ok(token));
        }

        while self.current_pos < self.current_text.len() {
            let remaining = &self.current_text[self.current_pos..];
            if let Some((token, consumed)) =
                self.lexer.tokenize_single_token_from_str(
                    remaining,
                    self.stream.file_id(),
                    self.stream.pos(),
                    self.symbols,
                )
            {
                // consumed 是 char 数，必须转成 UTF-8 字节数
                let consumed_bytes = remaining
                    .chars()
                    .take(consumed)
                    .map(|c| c.len_utf8())
                    .sum::<usize>();
                self.current_pos += consumed_bytes;
                return Some(Ok(token));
            } else {
                // 非法字符：吞掉一个 UTF‑8 字符
                let c = remaining.chars().next().unwrap();
                self.current_pos += c.len_utf8();
            }
        }

        self.load_next_text()
    }

    fn load_next_text(&mut self) -> Option<Result<Token, LexError>> {
        // 检查是否文件结束且需要恢复 include
        if self.stream.is_eof() {
            if self.check_include_eof() {
                // 恢复了 include 文件，继续处理
                return self.load_next_text();
            }
        }

        // 先消费队列中的展开文本（FIFO）
        if let Some(text) = self.text_queue.pop_front() {
            self.current_text = text;
            self.current_pos = 0;
            return self.next_token();
        }

        // 队列空了，从 Preprocessor 拉下一段
        loop {
            match self.preprocessor.next(
                &self.file_mgr,
                &mut self.stream,
                self.symbols,
            ) {
                PreprocessResult::Text(text, _span) => {
                    self.current_text = text;
                    self.current_pos = 0;
                    return self.next_token();
                }
                PreprocessResult::MacroCall(call) => {
                    self.handle_macro_call(call);
                    continue;
                }
                PreprocessResult::Include(path, span) => {
                    self.handle_include(path, span);
                    continue;
                }
                PreprocessResult::MacroDef
                | PreprocessResult::IfdefStart
                | PreprocessResult::IfdefEnd => {
                    continue;
                }
                PreprocessResult::Eof => {
                    if self.check_include_eof() {
                        continue;
                    }
                    self.eof = true;
                    return Some(Ok(Token::eof(
                        self.stream.file_id(),
                        self.stream.pos(),
                    )));
                }
                PreprocessResult::Error(err) => {
                    self.errors.push(err.clone());
                    continue;
                }
            }
        }
    }

    fn handle_macro_call(&mut self, call: MacroCall) {
        let expanded = self.preprocessor.expand_macro(&call, self.symbols);

        // 先把“当前文本剩余部分”入队
        if self.current_pos < self.current_text.len() {
            let remaining =
                self.current_text[self.current_pos..].trim().to_string();
            if !remaining.is_empty() {
                self.text_queue.push_back(remaining);
            }
        }

        // 再把宏展开结果入队
        self.text_queue.push_back(expanded);

        // 清空当前文本，强制下一次从队列取
        self.current_text.clear();
        self.current_pos = 0;
    }

    // ========================================================================
    // Include 处理
    // ========================================================================

    fn handle_include(&mut self, path: PathBuf, span: Span) {
        // 获取当前文件路径
        let current_file = self.stream.current_file();
        let current_path = self.file_mgr.get_path(current_file);

        // 解析路径
        let resolved_path = if path.is_absolute() {
            path
        } else if let Some(current_dir) = current_path.and_then(|p| p.parent())
        {
            current_dir.join(&path)
        } else {
            path
        };

        // 检查文件是否存在
        if !resolved_path.exists() {
            self.errors.push(LexError::new(
                crate::lex::error::LexErrorKind::IncludeFileNotFound {
                    path: resolved_path.to_string_lossy().to_string(),
                },
                span,
            ));
            return;
        }

        // 读取文件内容
        let content = match std::fs::read_to_string(&resolved_path) {
            Ok(c) => c,
            Err(e) => {
                self.errors.push(LexError::new(
                    crate::lex::error::LexErrorKind::IncludeFileNotFound {
                        path: format!("{}: {}", resolved_path.display(), e),
                    },
                    span,
                ));
                return;
            }
        };

        // 添加到 FileMgr
        let new_file_id = self.file_mgr.add_memory_file(resolved_path, content);

        // 保存当前状态到栈
        let stack_entry = FileStackEntry {
            file_id: self.stream.current_file(),
            pos: self.stream.pos(),
            line: self.stream.line(),
            col: self.stream.col(),
            text_queue: std::mem::take(&mut self.text_queue),
            current_text: std::mem::take(&mut self.current_text),
            current_pos: self.current_pos,
        };
        self.file_stack.push(stack_entry);

        // 切换到新文件
        self.stream.switch_file(self.file_mgr, new_file_id);
        self.current_pos = 0;
        self.current_text.clear();
        self.token_buffer.clear();
        self.text_queue.clear();
    }

    /// 检查并恢复 include 文件
    fn check_include_eof(&mut self) -> bool {
        if !self.stream.is_eof() {
            return false;
        }
        // 恢复之前的文件
        if let Some(entry) = self.file_stack.pop() {
            self.stream.switch_file(self.file_mgr, entry.file_id);
            self.stream.set_pos(entry.pos);
            self.stream.set_line(entry.line);
            self.stream.set_col(entry.col);
            self.text_queue = entry.text_queue;
            self.current_text = entry.current_text;
            self.current_pos = entry.current_pos;
            return true; // 恢复了文件，继续处理
        }
        false
    }

    pub fn errors(&self) -> &[LexError] {
        &self.errors
    }

    pub fn take_errors(&mut self) -> Vec<LexError> {
        std::mem::take(&mut self.errors)
    }

    pub fn is_eof(&self) -> bool {
        self.eof
    }
}

// ============================================================================
// Token 扩展
// ============================================================================

impl Token {
    pub fn eof(file_id: FileId, pos: usize) -> Self {
        Token::new(TokenKind::Eof, Span::new(file_id, pos, pos))
    }
}
