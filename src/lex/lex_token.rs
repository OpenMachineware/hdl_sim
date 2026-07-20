//! LexToken - 词法分析主控制器
use crate::base::{FileId, FileRepo, Span, SymbolPool};
use crate::lex::char_stream::CharStream;
use crate::lex::error::{LexError, LexErrorKind};
use crate::lex::lexer::Lexer;
use crate::lex::preprocessor::{MacroCall, PreprocessResult, Preprocessor};
use crate::lex::token::{Token, TokenKind};
use std::collections::VecDeque;
use std::path::PathBuf;

// ========================================================================
// LexToken
// ========================================================================
pub struct LexToken<'a> {
    stream: CharStream<'a>,
    preprocessor: Preprocessor<'a>,
    lexer: Lexer,
    symbols: &'a mut SymbolPool<'a>,
    #[allow(dead_code)]
    repo: &'a FileRepo, // 只读仓库
    pending_include: Option<(PathBuf, Span)>, // 替代 handle_include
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
        repo: &'a FileRepo, // 给 CharStream 用
        file_id: FileId,
        symbols: &'a mut SymbolPool<'a>,
        include_paths: Vec<PathBuf>,
    ) -> Self {
        let stream = CharStream::new(repo, file_id);
        let preprocessor = Preprocessor::new(repo, file_id, include_paths);
        let lexer = Lexer::new();
        LexToken {
            stream,
            preprocessor,
            lexer,
            symbols,
            repo,
            pending_include: None,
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
    pub(crate) fn next_token(&mut self) -> Option<Result<Token, LexError>> {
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
                let consumed_bytes = remaining
                    .chars()
                    .take(consumed)
                    .map(|c| c.len_utf8())
                    .sum::<usize>();
                self.current_pos += consumed_bytes;
                return Some(Ok(token));
            } else {
                let c = remaining.chars().next().unwrap();
                self.current_pos += c.len_utf8();
            }
        }
        self.load_next_text()
    }

    fn load_next_text(&mut self) -> Option<Result<Token, LexError>> {
        if self.stream.is_eof() {
            if self.check_include_eof() {
                return self.load_next_text();
            }
        }
        if let Some(text) = self.text_queue.pop_front() {
            self.current_text = text;
            self.current_pos = 0;
            return self.next_token();
        }
        loop {
            match self.preprocessor.next(&mut self.stream, self.symbols) {
                #[allow(unused_variables)]
                PreprocessResult::Text(text, span) => {
                    self.current_text = text;
                    self.current_pos = 0;
                    return self.next_token();
                }
                PreprocessResult::MacroCall(call) => {
                    let macro_name_id = call.name;
                    self.preprocessor.push_macro_expansion(macro_name_id);
                    let result = self.handle_macro_call(call);
                    self.preprocessor.pop_macro_expansion();

                    if let Err(err) = result {
                        // 如果是 MacroExpandsToInclude，把宏名填成“人话”
                        let err = match err.kind {
                            LexErrorKind::MacroExpandsToInclude { .. } => {
                                let macro_name = self
                                    .symbols
                                    .get_name(macro_name_id)
                                    .to_string();
                                LexError::new(
                                    LexErrorKind::MacroExpandsToInclude {
                                        macro_name,
                                    },
                                    err.span,
                                )
                            }
                            _ => err,
                        };

                        // 把错误存起来，让上层能拿到
                        self.errors.push(err);
                        // 立刻停止产生 token
                        return None;
                    }
                    continue;
                }
                PreprocessResult::Include(path, span) => {
                    self.pending_include = Some((path, span));
                    return None;
                }
                PreprocessResult::MacroDef
                | PreprocessResult::IfdefStart
                | PreprocessResult::IfdefEnd => continue,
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

    // if expanded.contains("`include") {
    //     let name = self.symbols.get_name(call.name).to_string();
    //     let err = LexError::new(
    //         LexErrorKind::MacroExpandsToInclude { macro_name: name },
    //         call.span,
    //     );
    //     self.errors.push(err);
    //
    //     // 从展开结果中剥掉 `include "..." 或 `include <...> 部分
    //     // 简单做法：按行找 `include，删掉从 `include 到行尾的内容
    //     let mut cleaned = String::new();
    //     for line in expanded.lines() {
    //         if let Some(pos) = line.find("`include") {
    //             // 保留 `include 之前的部分（如果有），丢弃 include 指令本身
    //             cleaned.push_str(&line[..pos]);
    //         } else {
    //             cleaned.push_str(line);
    //         }
    //         cleaned.push('\n');
    //     }
    //     expanded = cleaned.trim_end().to_string();
    // }
    fn handle_macro_call(&mut self, call: MacroCall) -> Result<(), LexError> {
        let expanded = self.preprocessor.expand_macro(&call, self.symbols)?;

        // if expanded.contains("`include") {
        //     let name = self.symbols.get_name(call.name).to_string();
        //     return Err(LexError::new(
        //         LexErrorKind::MacroExpandsToInclude { macro_name: name },
        //         call.span,
        //     ));
        // }

        if self.current_pos < self.current_text.len() {
            let remaining =
                self.current_text[self.current_pos..].trim().to_string();
            if !remaining.is_empty() {
                self.text_queue.push_back(remaining);
            }
        }
        self.text_queue.push_back(expanded);
        self.current_text.clear();
        self.current_pos = 0;

        Ok(())
    }

    // ========================================================================
    // 公开方法：让外层处理 include
    // ========================================================================
    #[allow(dead_code)]
    pub(crate) fn take_pending_include(&mut self) -> Option<(PathBuf, Span)> {
        self.pending_include.take()
    }

    /// 外层读完文件、注册到 FileMgr 后，调用这个切换 stream
    pub(crate) fn push_include_file(&mut self, new_file_id: FileId) {
        let entry = FileStackEntry {
            file_id: self.stream.current_file(),
            pos: self.stream.pos(),
            line: self.stream.line(),
            col: self.stream.col(),
            text_queue: std::mem::take(&mut self.text_queue),
            current_text: std::mem::take(&mut self.current_text),
            current_pos: self.current_pos,
        };
        self.file_stack.push(entry);
        self.stream.switch_file(new_file_id);
        self.current_pos = 0;
        self.current_text.clear();
        self.token_buffer.clear();
        self.text_queue.clear();
    }

    fn check_include_eof(&mut self) -> bool {
        if !self.stream.is_eof() {
            return false;
        }
        if let Some(entry) = self.file_stack.pop() {
            self.stream.switch_file(entry.file_id);
            self.stream.set_pos(entry.pos);
            self.stream.set_line(entry.line);
            self.stream.set_col(entry.col);
            self.text_queue = entry.text_queue;
            self.current_text = entry.current_text;
            self.current_pos = entry.current_pos;
            return true;
        }
        false
    }

    pub fn current_file_id(&self) -> FileId {
        self.stream.current_file()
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

    pub(crate) fn pending_include(&self) -> Option<&(PathBuf, Span)> {
        self.pending_include.as_ref()
    }

    pub(crate) fn clear_pending_include(&mut self) {
        self.pending_include = None;
    }
}

impl Token {
    pub fn eof(file_id: FileId, pos: usize) -> Self {
        Token::new(TokenKind::Eof, Span::new(file_id, pos, pos))
    }

    pub fn has_valid_span(&self) -> bool {
        match self.kind {
            TokenKind::Eof => true, // EOF 允许零长度
            _ => self.span.start < self.span.end,
        }
    }
}

// ========================================================================
// 对外唯一入口：自动处理 include 暂停/恢复
// ========================================================================
impl<'a> LexToken<'a> {
    /// 驱动循环：内部处理 include 切换，调用者只管拿 token
    ///
    /// `resolve` 闭包负责把 include 路径解析为 `FileId`。
    /// 返回 `None` 表示**真正结束**（所有文件都处理完 + EOF）。
    pub fn next_token_drive<F>(
        &mut self,
        mut resolve: F,
    ) -> Option<Result<Token, LexError>>
    where
        F: FnMut(&PathBuf) -> Option<FileId>,
    {
        loop {
            if let Some(token) = self.next_token() {
                return Some(token);
            }
            // next_token 返回 None，检查是否是 include 暂停
            if let Some((path, _span)) = self.pending_include().cloned() {
                if let Some(id) = resolve(&path) {
                    self.clear_pending_include();
                    self.push_include_file(id);
                    continue;
                }
                // resolve 失败，留着 pending_include 让外层处理（或报错）
                return None;
            }
            // 没有 pending_include，真的结束了
            return None;
        }
    }
}
