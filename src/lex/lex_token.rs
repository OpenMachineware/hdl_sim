//! LexToken - 词法分析唯一调度中心
//! 职责：驱动预处理器扫描、处理预处理结果、驱动Lexer切分Token
//! 对应SV-2017 22章预处理+22.3节词法规则

use crate::base::{FileId, SourceDb, Span, SymbolPool};
use crate::lex::char_stream::CharStream;
use crate::lex::error::{LexError, LexErrorCollector, LexErrorKind};
use crate::lex::lexer::Lexer;
use crate::lex::preprocessor::{MacroCall, PreprocessResult, Preprocessor};
use crate::lex::token::{Token, TokenKind};
use std::collections::VecDeque;
use std::path::PathBuf;

// ========================================================================
// 文件栈条目：保存切换文件前的状态，支持嵌套include
// 对应SV-2017 22.4节`include规则
// ========================================================================
#[derive(Debug)]
struct FileStackEntry {
    file_id: FileId,
    pos: usize,
    line: usize,
    col: usize,
    scan_buffer: VecDeque<String>,
    current_text: String,
    current_pos: usize,
}

// ========================================================================
// LexToken：唯一调度入口
// ========================================================================
//
// 双生命周期：
// - `'a`：db / CharStream / Preprocessor 借用，同时也是 AST arena 的生命周期
//         （Parser 会把 `'a` 传给 AstNode<'a>）。
// - `'s`：对 SymbolPool 的可变借用，独立于 `'a`。
//
// 拆分的目的：解析结束后 `Vec<AstNode<'a>>` 只携带 `'a`（arena），
// 不再锁住 SymbolPool，使 driver 能在 sema 阶段重新 `&mut symbols`。
pub struct LexToken<'a, 's> {
    /// 字符流：统一管理文件内容和位置，对应SV-2017 22.2节源字符处理规则
    stream: CharStream<'a>,
    /// 预处理器：纯扫描预处理单元，无调度逻辑
    preprocessor: Preprocessor<'a>,
    /// 词法分析器：切分Token，对应SV-2017 22.3节词法规则
    lexer: Lexer,
    /// 符号池：统一管理所有标识符/字符串
    symbols: &'s mut SymbolPool<'a>,
    /// 待回流扫描缓冲区：存放宏展开结果/include文件内容，支持嵌套扫描
    /// 对应SV-2017 22.5.1节宏展开回流规则
    scan_buffer: VecDeque<String>,
    /// 当前正在切分的文本
    current_text: String,
    current_text_span: Span, // 当前current_text在源文件中的位置
    current_pos: usize,
    /// 文件栈：支持嵌套include，对应SV-2017 22.4节`include规则
    file_stack: Vec<FileStackEntry>,
    /// 待处理的include请求
    pending_include: Option<(PathBuf, Span)>,
    /// 是否扫描到EOF
    eof: bool,
    eof_returned: bool, // 是否已向调用方返回过Eof
    /// 收集的错误
    errors: LexErrorCollector,
}

impl<'a, 's> LexToken<'a, 's> {
    pub fn new(
        db: &'a SourceDb,
        file_id: FileId,
        symbols: &'s mut SymbolPool<'a>,
    ) -> Self {
        let stream = CharStream::new(db, file_id);
        LexToken {
            stream,
            preprocessor: Preprocessor::new(),
            lexer: Lexer::new(),
            symbols,
            scan_buffer: VecDeque::new(),
            current_text: String::new(),
            current_text_span: Span::new(file_id, 0, 0),
            current_pos: 0,
            file_stack: Vec::new(),
            pending_include: None,
            eof: false,
            eof_returned: false,
            errors: LexErrorCollector::new(),
        }
    }

    // ========================================================================
    // 公开接口：自动处理include暂停/恢复
    // ========================================================================
    pub fn next_token_drive<F>(
        &mut self,
        mut resolve: F,
    ) -> Option<Result<Token, LexError>>
    where
        F: FnMut(&PathBuf) -> Option<FileId>,
    {
        // 已经返回过Eof，直接返回None，终止调用方的循环
        if self.eof_returned {
            return None;
        }

        loop {
            let maybe_token = self.next_token();
            // 每轮循环都将预处理阶段收集的错误合并到 LexToken
            for e in self.preprocessor.take_errors() {
                self.errors.push(e);
            }
            if let Some(token) = maybe_token {
                return Some(token);
            }
            // 处理pending include
            if let Some((path, _span)) = self.pending_include.take() {
                if let Some(id) = resolve(&path) {
                    self.push_include_file(id);
                    continue;
                }
                // 解析失败，保留错误状态
                return None;
            }
            // eof检查已由load_next_text统一处理，这里直接返回None
            return None;
        }
    }

    pub fn errors(&self) -> &[LexError] {
        self.errors.as_slice()
    }

    pub fn take_errors(&mut self) -> Vec<LexError> {
        std::mem::take(&mut self.errors).into_errors()
    }

    pub fn is_eof(&self) -> bool {
        self.eof
    }

    pub fn current_file_id(&self) -> FileId {
        self.stream.current_file()
    }

    // ========================================================================
    // 核心逻辑：拆分为职责单一的函数，避免百行长函数
    // ========================================================================
    fn next_token(&mut self) -> Option<Result<Token, LexError>> {
        // 优先处理当前文本中的token
        while self.current_pos < self.current_text.len() {
            let remaining = &self.current_text[self.current_pos..];
            if let Some((token, consumed)) =
                self.lexer.tokenize_single_token_from_str(
                    remaining,
                    self.current_text_span.file,
                    self.current_text_span.start + self.current_pos,
                    self.symbols,
                )
            {
                self.current_pos += consumed;
                return Some(Ok(token));
            } else {
                // 无法识别的字符，跳过（错误已由Lexer收集）
                let c = remaining.chars().next().unwrap();
                self.current_pos += c.len_utf8();
            }
        }

        //【关键】当前文本处理完毕，必须清空！
        // 否则下次进来 self.current_pos < self.current_text.len() (0 < 0 是 false)
        // 但如果有什么地方把 current_text 设成了空字符串，它就会一直循环
        self.current_text.clear();
        self.current_pos = 0;
        // 重置 span 避免悬空引用（好习惯）
        self.current_text_span = Span::new(
            self.stream.file_id(),
            self.stream.pos(),
            self.stream.pos(),
        );

        // 当前文本处理完毕，加载下一段文本
        // self.load_next_text()

        loop {
            // 新增循环：处理load_next_text返回None的情况
            match self.load_next_text() {
                Some(result) => return Some(result), // 得到Token，直接返回
                None => {
                    // load_next_text返回None，检查是否是待处理的include
                    if let Some((path, _span)) = self.pending_include.take() {
                        // 用 SourceDb 的路径索引查 FileId
                        let db = self.stream.db();
                        let new_file_id = db.find_by_path(&path).expect(
                            &format!("include file not found: {:?}", path),
                        );
                        self.push_include_file(new_file_id);
                        // 切换文件后，继续循环加载新文件的内容
                        continue;
                    } else {
                        // 没有待处理的include，确实到Eof了
                        return None;
                    }
                }
            }
        }
    }

    /// 加载下一段待扫描文本：优先处理回流缓冲区，再驱动Preprocessor扫描
    fn load_next_text(&mut self) -> Option<Result<Token, LexError>> {
        // 已经eof就直接返回Eof，不再进入任何扫描逻辑
        if self.eof {
            return Some(Ok(Token::eof(
                self.stream.file_id(),
                self.stream.pos(),
            )));
        }

        // 检查include后的EOF，处理文件回退
        if self.stream.is_eof() && self.check_include_eof() {
            return self.load_next_text();
        }
        // 优先处理回流缓冲区中的文本
        if let Some(text) = self.scan_buffer.pop_front() {
            self.current_text = text;
            self.current_pos = 0;
            return self.next_token();
        }

        // 驱动Preprocessor扫描字符流
        loop {
            match self.preprocessor.next(&mut self.stream, self.symbols) {
                PreprocessResult::Text(text, span) => {
                    // 1. 裁剪Text的前导空白（包括换行、空格、tab等）
                    let leading_ws_len = text.len() - text.trim_start().len();
                    let trimmed_text = text.trim_start();

                    // 2. 全是空白的话直接跳过，继续扫描，彻底避免自旋
                    if trimmed_text.is_empty() {
                        continue;
                    }

                    // 3. 修正span：起始位置跳过前导空白的字节长度
                    let adjusted_span = Span::new(
                        span.file,
                        span.start + leading_ws_len,
                        span.end,
                    );

                    // 4. 保存裁剪后的文本和修正后的span
                    self.current_text = trimmed_text.to_string();
                    self.current_text_span = adjusted_span; // 新增字段，存当前文本的源文件位置
                    self.current_pos = 0;

                    return self.next_token();
                }
                PreprocessResult::MacroCall(call) => {
                    return self.handle_macro_call(call);
                }
                PreprocessResult::Include(path, span) => {
                    self.pending_include = Some((path, span));
                    return None;
                }
                PreprocessResult::Eof => {
                    if self.check_include_eof() {
                        continue;
                    }
                    self.eof = true;
                    self.eof_returned = true;

                    // Eof的Span必须衔接上一个Token，而不是stream的旧位置
                    // current_text_span.end 就是当前扫描文本的真实结束位置
                    let eof_pos = self.current_text_span.end;

                    return Some(Ok(Token::eof(
                        self.stream.file_id(),
                        eof_pos,
                    )));
                }
                PreprocessResult::Error(err) => {
                    // 把错误保存起来，在上层解析
                    self.errors.push(err);
                    continue; // 继续扫描，不中断
                }
            }
        }
    }

    /// 处理宏调用：展开后将结果放入回流缓冲区，由Preprocessor重新扫描
    /// 对应SV-2017 22.5.1节宏展开规则，支持嵌套宏/宏内include
    fn handle_macro_call(
        &mut self,
        call: MacroCall,
    ) -> Option<Result<Token, LexError>> {
        let macro_name_id = call.name;
        let result = self.preprocessor.expand_macro(&call, self.symbols);
        match result {
            Ok(expanded) => {
                // SV规定：宏展开结果不能包含`include，提前检查
                if expanded.contains("`include") {
                    let macro_name =
                        self.symbols.get_name(macro_name_id).to_string();
                    let err = LexError::new(
                        LexErrorKind::MacroExpandsToInclude { macro_name },
                        call.span,
                    );
                    self.errors.push(err);
                    self.preprocessor.expansion.pop();
                    return None;
                }
                // 将展开结果放入回流缓冲区，重新进入Preprocessor扫描
                self.scan_buffer.push_back(expanded);
                self.current_text.clear();
                self.current_pos = 0;
                let result = self.load_next_text();
                // 展开完成后从栈中弹出，防止栈泄漏导致深度误判
                self.preprocessor.expansion.pop();
                result
            }
            Err(err) => {
                self.preprocessor.expansion.pop();
                self.errors.push(err);
                None
            }
        }
    }

    /// 切换include文件：保存当前状态，加载新文件，不清空回流缓冲区
    /// 对应SV-2017 22.4节`include规则，支持嵌套include
    fn push_include_file(&mut self, new_file_id: FileId) {
        let entry = FileStackEntry {
            file_id: self.stream.current_file(),
            pos: self.stream.pos(),
            line: self.stream.line(),
            col: self.stream.col(),
            scan_buffer: std::mem::take(&mut self.scan_buffer),
            current_text: std::mem::take(&mut self.current_text),
            current_pos: self.current_pos,
        };
        self.file_stack.push(entry);
        self.stream.switch_file(new_file_id);
        self.current_pos = 0;
        self.current_text.clear();
    }

    /// 检查include后的EOF：如果是include文件的EOF，回退到上一个文件
    fn check_include_eof(&mut self) -> bool {
        if !self.stream.is_eof() {
            return false;
        }
        if let Some(entry) = self.file_stack.pop() {
            self.stream.switch_file(entry.file_id);
            self.stream.set_pos(entry.pos);
            self.stream.set_line(entry.line);
            self.stream.set_col(entry.col);
            self.scan_buffer = entry.scan_buffer;
            self.current_text = entry.current_text;
            self.current_pos = entry.current_pos;
            true
        } else {
            false
        }
    }

    pub fn db(&self) -> &'a SourceDb {
        self.stream.db()
    }
}

impl Token {
    pub fn eof(file_id: FileId, pos: usize) -> Self {
        Token::new(TokenKind::Eof, Span::new(file_id, pos, pos))
    }
}
