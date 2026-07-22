//! SystemVerilog 预处理器
//!
//! 职责：纯文本扫描，识别预处理单元，对应SV-2017 22章预处理规则
//! 所有语义判断（如`timescale`合法性、`default_nettype`取值）交由后续Parser/Checker处理

use crate::base::{Span, SymbolId, SymbolKind, SymbolPool};
use crate::lex::{CharStream, LexError, LexErrorKind};
use rustc_hash::FxHashMap;
use std::marker::PhantomData;
use std::path::PathBuf;

// ============================================================================
// 宏定义
// ============================================================================
#[derive(Debug, Clone)]
pub struct MacroDef {
    pub name: SymbolId,
    pub body: String,
    pub params: Vec<SymbolId>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct MacroCall {
    pub name: SymbolId,
    pub args: Vec<String>,
    pub span: Span,
}

// ============================================================================
// 条件编译
// ============================================================================
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IfdefState {
    Active,
    Inactive,
    BranchTaken,
}

#[derive(Debug, Clone)]
struct IfdefStackEntry {
    state: IfdefState,
    #[allow(dead_code)]
    span: Span,
}

// ============================================================================
// 预处理结果
// ============================================================================
#[derive(Debug, Clone)]
pub enum PreprocessResult {
    /// 普通文本，交由Lexer切分Token
    Text(String, Span),
    /// 宏调用，交由LexToken调度展开
    MacroCall(MacroCall),
    /// include指令，交由LexToken处理文件切换
    Include(PathBuf, Span),
    /// 扫描到文件末尾
    Eof,
    /// 预处理错误，交由LexToken收集
    Error(LexError),
}

// ============================================================================
// 宏展开栈：检测递归宏展开
// ============================================================================
#[derive(Debug, Clone)]
pub struct MacroExpansionState {
    pub stack: Vec<SymbolId>,
}

impl MacroExpansionState {
    pub fn new() -> Self {
        Self { stack: Vec::new() }
    }
    pub fn push(&mut self, id: SymbolId) {
        self.stack.push(id);
    }
    pub fn pop(&mut self) {
        self.stack.pop();
    }
    pub fn is_in_expansion(&self) -> bool {
        !self.stack.is_empty()
    }
}

// ============================================================================
// Preprocessor：纯扫描器，无语义状态
// ============================================================================
pub struct Preprocessor<'a> {
    /// 已定义的宏集合，对应SV-2017 22.5节宏定义规则
    macros: FxHashMap<SymbolId, MacroDef>,
    /// 条件编译栈，对应SV-2017 22.6节条件编译规则
    ifdef_stack: Vec<IfdefStackEntry>,
    /// 当前条件编译分支是否激活
    active: bool,
    /// 宏展开栈：检测直接递归宏（如`define A `A），对应SV-2017 22.5.2节递归限制
    pub(crate) expansion: MacroExpansionState,
    /// 显式关联生命周期，确保Preprocessor生命周期不超过SymbolPool
    _marker: PhantomData<&'a ()>,
}

impl<'a> Preprocessor<'a> {
    pub fn new() -> Self {
        Preprocessor {
            macros: FxHashMap::default(),
            ifdef_stack: Vec::new(),
            active: true,
            expansion: MacroExpansionState::new(),
            _marker: PhantomData,
        }
    }

    // ========================================================================
    // 主入口：仅扫描字符流，识别预处理单元
    // ========================================================================
    pub fn next(
        &mut self,
        stream: &mut CharStream<'a>,
        symbols: &mut SymbolPool<'a>,
    ) -> PreprocessResult {
        stream.skip_whitespace();
        if stream.is_eof() {
            eprintln!("[PP_NEXT] EOF reached, returning Eof");
            return PreprocessResult::Eof;
        }

        // ==================== 不活跃分支：单次处理，不循环 ====================
        // 核心规则：不活跃分支只跳过内容，不产出任何有效文本/Token
        // 每次调用只处理一个字符或一个`指令，然后返回空文本，让上层继续驱动
        if !self.active {
            eprintln!(
                "[PP_NEXT] inactive branch: stream_pos={}, next_char={:?}",
                stream.pos(),
                stream.peek_char()
            );
            // 情况1：遇到`开头的指令
            if let Some('`') = stream.peek_char() {
                let backtick_pos = stream.pos();
                stream.next_char(); // 吃掉`
                let directive = self.read_identifier(stream);
                eprintln!(
                    "[PP_NEXT] inactive: read directive='{}', backtick_pos={}",
                    directive, backtick_pos
                );

                match directive.as_str() {
                    // 条件编译指令：回退后交给handle_directive处理
                    "ifdef" | "ifndef" | "elsif" | "else" | "endif" => {
                        eprintln!(
                            "[PP_NEXT] inactive: matched conditional directive, rollback to {}",
                            backtick_pos
                        );
                        // 回退到`的位置，交给handle_directive正常处理
                        stream.set_pos(backtick_pos);
                        let directive = self.read_identifier(stream); // 读指令名
                        let span = Span::new(
                            stream.file_id(),
                            backtick_pos,
                            stream.pos(),
                        );
                        let res = self
                            .handle_directive(stream, symbols, directive, span);
                        eprintln!(
                            "[PP_NEXT] inactive: handled conditional directive, new_stream_pos={}, active={}",
                            stream.pos(),
                            self.active
                        );
                        return res;
                    }
                    // 非条件编译指令（`define/`include等）：跳过整行
                    _ => {
                        eprintln!(
                            "[PP_NEXT] inactive: non-conditional directive '{}', skipping line",
                            directive
                        );
                        self.skip_to_line_end(stream);
                        stream.skip_whitespace();
                        // 返回空文本，让上层继续调用next推进扫描
                        let span = Span::new(
                            stream.file_id(),
                            stream.pos(),
                            stream.pos(),
                        );
                        eprintln!(
                            "[PP_NEXT] inactive: skipped line, new_stream_pos={}",
                            stream.pos()
                        );
                        return PreprocessResult::Text(String::new(), span);
                    }
                }
            } else {
                // 情况2：普通字符，跳过并打印
                let ch = stream.peek_char().unwrap();
                stream.next_char();
                eprintln!(
                    "[PP_NEXT] inactive: skipped normal char '{}', new_stream_pos={}",
                    ch,
                    stream.pos()
                );
                let span =
                    Span::new(stream.file_id(), stream.pos(), stream.pos());
                return PreprocessResult::Text(String::new(), span);
            }
        }

        // ==================== 活跃分支 ====================
        eprintln!(
            "[PP_NEXT] active branch: stream_pos={}, next_char={:?}",
            stream.pos(),
            stream.peek_char()
        );
        // 识别预处理指令起始符`
        if let Some('`') = stream.peek_char() {
            stream.next_char();
            let directive = self.read_identifier(stream);
            eprintln!("[PP_NEXT] active: directive='{}'", directive);

            // 计算正确的 span：从 ` 开始，到指令名结束
            let start = stream.pos() - directive.len() - 1; // -1 是 `
            let span = Span::new(stream.file_id(), start, stream.pos());

            return self.handle_directive(stream, symbols, directive, span);
        }

        // 普通文本：读取到下一个`为止
        let start = stream.pos();
        while let Some(ch) = stream.peek_char() {
            if ch == '`' {
                break;
            }
            stream.next_char();
        }

        let end = stream.pos();
        let span = Span::new(stream.file_id(), start, end);
        let text = stream.get_content_slice(start, end);
        eprintln!(
            "[PP_NEXT] active: Text len={}, span={:?}, new_stream_pos={}",
            text.len(),
            span,
            stream.pos()
        );
        PreprocessResult::Text(text, span)
    }

    // ========================================================================
    // 指令分发：所有SV核心预处理指令全部保留
    // ========================================================================
    fn handle_directive(
        &mut self,
        stream: &mut CharStream<'a>,
        symbols: &mut SymbolPool<'a>,
        name: String,
        span: Span,
    ) -> PreprocessResult {
        println!(
            "========================[handle_directive] name='{}'=================",
            name
        );
        let result = match name.as_str() {
            "define" => {
                println!("======================[DEFINE]=====================");
                self.handle_define(stream, symbols, span)
            }
            "undef" => {
                println!("======================[UNDEF]=====================");
                self.handle_undef(stream, symbols, span)
            }
            "ifdef" => self.handle_ifdef(stream, symbols, span),
            "ifndef" => self.handle_ifndef(stream, symbols, span),
            "elsif" => self.handle_elsif(stream, symbols, span),
            "else" => self.handle_else(stream, span),
            "endif" => self.handle_endif(stream, span),
            "include" => self.handle_include(stream, span),
            "timescale" => self.handle_timescale(stream, span),
            "default_nettype" => self.handle_default_nettype(stream, span),
            "resetall" => self.handle_resetall(stream, span),
            "celldefine" => self.handle_celldefine(stream, span),
            "endcelldefine" => self.handle_endcelldefine(stream, span),
            "unconnected_drive" => self.handle_unconnected_drive(stream, span),
            "nounconnected_drive" => {
                self.handle_nounconnected_drive(stream, span)
            }
            "pragma" => self.handle_pragma(stream, span),
            "line" => self.handle_line(stream, span),
            "begin_keywords" | "end_keywords" => {
                self.handle_keywords(stream, span)
            }
            _ => self.handle_unknown_or_macro(stream, symbols, &name, span),
        };

        // handler已经处理了skip_to_line_end，所以这里不需要再处理
        result
    }

    // ========================================================================
    // 宏定义：对应SV-2017 22.5节宏定义规则
    // ========================================================================
    fn handle_define(
        &mut self,
        stream: &mut CharStream<'a>,
        symbols: &mut SymbolPool<'a>,
        span: Span,
    ) -> PreprocessResult {
        stream.skip_whitespace();
        if !self.active {
            self.skip_to_line_end(stream);
            return PreprocessResult::Text(String::new(), span);
        }

        let name = self.read_identifier(stream);
        // 先查已有符号，存在则重用（报重定义），不存在再创建
        let sym = match symbols.lookup_no_intern(&name) {
            Some(existing) => {
                eprintln!(
                    "[DEFINE] name={}, reuse existing sym={:?}",
                    name, existing
                );
                existing
            }
            None => {
                let new_sym = symbols.create_symbol(&name, SymbolKind::Macro);
                eprintln!(
                    "[DEFINE] name={}, create new sym={:?}",
                    name, new_sym
                );
                new_sym
            }
        };
        eprintln!("[DEFINE] name={}, sym={:?}", name, sym);

        // 检查重定义
        if self.macros.contains_key(&sym) {
            eprintln!("[DEFINE] macro {} already defined, error", name);
            return PreprocessResult::Error(LexError::new(
                LexErrorKind::MacroRedefined { name: name.to_string() },
                span,
            ));
        }

        // 解析参数列表
        let mut params = Vec::new();
        if stream.peek_char() == Some('(') {
            stream.next_char();
            while let Some(ch) = stream.peek_char() {
                if ch == ')' {
                    stream.next_char();
                    break;
                }
                stream.skip_whitespace();
                let param = self.read_identifier(stream);
                params
                    .push(symbols.create_symbol(&param, SymbolKind::Variable));
                if stream.peek_char() == Some(',') {
                    stream.next_char();
                }
            }
        }

        let body = self.read_to_line_end(stream);
        self.macros.insert(sym, MacroDef { name: sym, body, params, span });
        eprintln!(
            "[DEFINE] inserted macro sym={:?}, macros now has {} entries",
            sym,
            self.macros.len()
        );
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_undef(
        &mut self,
        stream: &mut CharStream<'a>,
        symbols: &mut SymbolPool<'a>,
        span: Span,
    ) -> PreprocessResult {
        // 不活跃分支：直接吞掉整行
        if !self.active {
            self.skip_to_line_end(stream);
            return PreprocessResult::Text(String::new(), span);
        }

        // 读宏名
        stream.skip_whitespace();
        let name = self.read_identifier(stream);
        eprintln!("[UNDEF] name={}", name);
        // 查找已有符号（不创建）
        if let Some(sym) = symbols.lookup_no_intern(&name) {
            eprintln!(
                "[UNDEF] name={}, found sym={:?}, removing...",
                name, sym
            );
            let existed = self.macros.remove(&sym);
            eprintln!(
                "[UNDEF] after remove, existed={:?}, macros now has {} entries",
                existed,
                self.macros.len()
            );
        } else {
            eprintln!("[UNDEF] name={} not found in symbol pool", name);
        }
        // 即使没找到，SV 也允许静默忽略
        // 推进流到行尾（关键！否则 `FOO` 会被当成普通 token）
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    // ========================================================================
    // 条件编译：对应SV-2017 22.6节条件编译规则
    // ========================================================================
    fn handle_ifdef(
        &mut self,
        stream: &mut CharStream<'a>,
        symbols: &mut SymbolPool<'a>,
        span: Span,
    ) -> PreprocessResult {
        stream.skip_whitespace();
        let name = self.read_identifier(stream);
        let sym = symbols.create_symbol(&name, SymbolKind::Macro);
        let exists = self.macros.contains_key(&sym);
        let new_state =
            if exists { IfdefState::Active } else { IfdefState::Inactive };
        self.ifdef_stack.push(IfdefStackEntry { state: new_state, span });
        self.active = new_state == IfdefState::Active;
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_ifndef(
        &mut self,
        stream: &mut CharStream<'a>,
        symbols: &mut SymbolPool<'a>,
        span: Span,
    ) -> PreprocessResult {
        stream.skip_whitespace();
        let name = self.read_identifier(stream);
        let sym = symbols.create_symbol(&name, SymbolKind::Macro);
        let exists = self.macros.contains_key(&sym);
        let new_state =
            if !exists { IfdefState::Active } else { IfdefState::Inactive };
        self.ifdef_stack.push(IfdefStackEntry { state: new_state, span });
        self.active = new_state == IfdefState::Active;
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_elsif(
        &mut self,
        stream: &mut CharStream<'a>,
        symbols: &mut SymbolPool<'a>,
        span: Span,
    ) -> PreprocessResult {
        stream.skip_whitespace();
        let name = self.read_identifier(stream);
        let sym = symbols.create_symbol(&name, SymbolKind::Macro);
        let exists = self.macros.contains_key(&sym);
        if let Some(last) = self.ifdef_stack.last_mut() {
            if last.state == IfdefState::BranchTaken {
                self.active = false;
            } else if exists {
                last.state = IfdefState::BranchTaken;
                self.active = true;
            } else {
                self.active = false;
            }
        }
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_else(
        &mut self,
        stream: &mut CharStream<'a>,
        span: Span,
    ) -> PreprocessResult {
        if let Some(last) = self.ifdef_stack.last_mut() {
            if last.state == IfdefState::BranchTaken {
                self.active = false;
            } else {
                last.state = IfdefState::BranchTaken;
                self.active = true;
            }
        }
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_endif(
        &mut self,
        stream: &mut CharStream<'a>,
        span: Span,
    ) -> PreprocessResult {
        self.ifdef_stack.pop();
        self.active = self
            .ifdef_stack
            .last()
            .map_or(true, |e| e.state == IfdefState::Active);
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    // ========================================================================
    // Include：对应SV-2017 22.4节`include规则
    // ========================================================================
    fn handle_include(
        &mut self,
        stream: &mut CharStream<'a>,
        span: Span,
    ) -> PreprocessResult {
        if !self.active {
            self.skip_to_line_end(stream);
            return PreprocessResult::Text(String::new(), span);
        }

        // 跳过`include关键字和空白
        self.read_identifier(stream);
        stream.skip_whitespace();
        // 解析文件名
        let filename = if stream.peek_char() == Some('"') {
            stream.next_char();
            let fname_start = stream.pos();
            while let Some(ch) = stream.peek_char() {
                if ch == '"' {
                    break;
                }
                stream.next_char();
            }
            let fname_end = stream.pos();
            stream.next_char();
            stream.get_content_slice(fname_start, fname_end).trim().to_string()
        } else {
            self.read_identifier(stream).trim().to_string()
        };

        self.skip_to_line_end(stream);
        PreprocessResult::Include(PathBuf::from(filename), span)
    }

    // ========================================================================
    // 编译器指令：全部保留，对应SV-2017 22.8~22.16节规则
    // ========================================================================
    fn handle_timescale(
        &mut self,
        stream: &mut CharStream<'a>,
        span: Span,
    ) -> PreprocessResult {
        stream.skip_whitespace();
        // 对应SV-2017 22.7节`timescale指令规则
        if !self.active {
            // 不活跃分支：直接吞掉整行
            self.skip_to_line_end(stream);
            return PreprocessResult::Text(String::new(), span);
        }

        // 一次性读取整行内容（不包含换行符）
        // 这样 Lexer 就永远看不到 `1ps/1ps`
        let content = self.read_to_line_end(stream);

        // 词法检查：必须包含 '/'
        // 这是预处理器的最低限度责任：检查指令格式骨架
        if !content.contains('/') {
            return PreprocessResult::Error(LexError::new(
                LexErrorKind::InvalidTimescale,
                span,
            ));
        }

        // 吞掉换行符
        if stream.peek_char() == Some('\n') {
            stream.next_char();
        }

        // 内容合法性（1ps/1ps是否有效）交给Parser
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_default_nettype(
        &mut self,
        stream: &mut CharStream<'a>,
        span: Span,
    ) -> PreprocessResult {
        // 对应SV-2017 22.8节`default_nettype指令规则
        if !self.active {
            self.skip_to_line_end(stream);
            return PreprocessResult::Text(String::new(), span);
        }

        #[allow(unused_variables)]
        let nettype = self.read_identifier(stream);
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_resetall(
        &mut self,
        stream: &mut CharStream<'a>,
        span: Span,
    ) -> PreprocessResult {
        // 对应SV-2017 22.9节`resetall指令规则
        if !self.active {
            self.skip_to_line_end(stream);
            return PreprocessResult::Text(String::new(), span);
        }

        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_celldefine(
        &mut self,
        stream: &mut CharStream<'a>,
        span: Span,
    ) -> PreprocessResult {
        // 对应SV-2017 22.10节`celldefine指令规则
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_endcelldefine(
        &mut self,
        stream: &mut CharStream<'a>,
        span: Span,
    ) -> PreprocessResult {
        // 对应SV-2017 22.10节`endcelldefine指令规则
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_unconnected_drive(
        &mut self,
        stream: &mut CharStream<'a>,
        span: Span,
    ) -> PreprocessResult {
        // 对应SV-2017 22.11节`unconnected_drive指令规则
        if !self.active {
            self.skip_to_line_end(stream);
            return PreprocessResult::Text(String::new(), span);
        }

        #[allow(unused_variables)]
        let drive = self.read_identifier(stream);
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_nounconnected_drive(
        &mut self,
        stream: &mut CharStream<'a>,
        span: Span,
    ) -> PreprocessResult {
        // 对应SV-2017 22.11节`nounconnected_drive指令规则
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_pragma(
        &mut self,
        stream: &mut CharStream<'a>,
        span: Span,
    ) -> PreprocessResult {
        // 对应SV-2017 22.12节`pragma指令规则
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_line(
        &mut self,
        stream: &mut CharStream<'a>,
        span: Span,
    ) -> PreprocessResult {
        // 对应SV-2017 22.13节`line指令规则
        let _line_num = self.read_identifier(stream);
        if let Some(_filename) = self.read_string(stream) {}
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    fn handle_keywords(
        &mut self,
        stream: &mut CharStream<'a>,
        span: Span,
    ) -> PreprocessResult {
        // 对应SV-2017 22.14节`begin_keywords/`end_keywords指令规则
        self.skip_to_line_end(stream);
        PreprocessResult::Text(String::new(), span)
    }

    // ========================================================================
    // 宏调用/未知指令处理
    // ========================================================================
    fn handle_unknown_or_macro(
        &mut self,
        stream: &mut CharStream<'a>,
        symbols: &mut SymbolPool<'a>,
        name: &str,
        span: Span,
    ) -> PreprocessResult {
        // 先查已有符号，不创建新的
        let sym = match symbols.lookup_no_intern(name) {
            Some(id) => {
                eprintln!("[HANDLE_UNKNOWN] name={}, found sym={:?}", name, id);
                id
            }
            None => {
                eprintln!(
                    "[HANDLE_UNKNOWN] name={} not found, return Error",
                    name
                );
                // 未定义符号，也要跳过行尾，避免影响后续解析
                self.skip_to_line_end(stream);
                // 连符号都不存在，肯定是未定义宏
                return PreprocessResult::Error(LexError::new(
                    LexErrorKind::UndefinedMacro { name: name.to_string() },
                    span,
                ));
            }
        };

        // 解析宏参数
        let mut args = Vec::new();
        if stream.peek_char() == Some('(') {
            stream.next_char();
            while let Some(ch) = stream.peek_char() {
                if ch == ')' {
                    break;
                }
                let arg = self.read_macro_arg(stream);
                args.push(arg);
                if stream.peek_char() == Some(',') {
                    stream.next_char();
                }
            }
            // 防御性，确保没问题才能删
            if stream.peek_char() == Some(')') {
                stream.next_char();
            }
        }

        // 检查是否为已定义宏
        // 检查是否为已定义宏
        let exists = self.macros.contains_key(&sym);
        eprintln!(
            "[HANDLE_UNKNOWN] name={}, sym={:?}, macros contains={}, returning {}",
            name,
            sym,
            exists,
            if exists { "MacroCall" } else { "Error" }
        );

        if exists {
            self.expansion.push(sym);
            PreprocessResult::MacroCall(MacroCall { name: sym, args, span })
        } else {
            eprintln!(
                "[HANDLE_UNKNOWN] Macros contains key: {}, returning ERROR for '{}' at span {:?}",
                self.macros.contains_key(&sym),
                name,
                span
            );
            // 宏不存在，但我们已经解析完参数了
            self.skip_to_line_end(stream);
            PreprocessResult::Error(LexError::new(
                LexErrorKind::UndefinedMacro { name: name.to_string() },
                span,
            ))
        }
    }

    // ========================================================================
    // 宏展开：对应SV-2017 22.5.1节宏展开规则
    // 仅做单次展开，递归展开由LexToken的回流机制处理
    // ========================================================================
    pub fn expand_macro(
        &mut self,
        call: &MacroCall,
        symbols: &mut SymbolPool<'a>,
    ) -> Result<String, LexError> {
        let def = match self.macros.get(&call.name) {
            Some(d) => d,
            None => {
                return Err(LexError::new(
                    LexErrorKind::UndefinedMacro {
                        name: symbols.get_name(call.name).to_string(),
                    },
                    call.span,
                ));
            }
        };

        // 参数数量校验
        if def.params.len() != call.args.len() {
            return Err(LexError::new(
                LexErrorKind::MacroArgCountMismatch {
                    name: symbols.get_name(call.name).to_string(),
                    expected: def.params.len(),
                    found: call.args.len(),
                },
                call.span,
            ));
        }

        // 参数替换
        let mut replacements = FxHashMap::default();
        for (i, param) in def.params.iter().enumerate() {
            if i < call.args.len() {
                let param_name = symbols.get_name(*param);
                replacements
                    .insert(param_name.to_string(), call.args[i].clone());
            }
        }

        let mut result = def.body.clone();
        for (param, value) in &replacements {
            result = result.replace(&format!("`{}", param), value);
        }

        // 处理字符串化参数（`"PARAM"）
        for (param, value) in &replacements {
            let pattern = format!("`\"{}", param);
            if result.contains(&pattern) {
                result = result.replace(&pattern, &format!("\"{}\"", value));
            }
        }

        Ok(result)
    }

    // ========================================================================
    // 辅助方法（全部保留，无修改）
    // ========================================================================
    fn read_identifier(&self, stream: &mut CharStream<'a>) -> String {
        let start = stream.pos();
        while let Some(ch) = stream.peek_char() {
            if !ch.is_alphanumeric() && ch != '_' && ch != '$' {
                break;
            }
            stream.next_char();
        }
        let end = stream.pos();
        stream.get_content_slice(start, end)
    }

    fn read_string(&self, stream: &mut CharStream<'a>) -> Option<String> {
        if stream.peek_char() == Some('"') {
            stream.next_char();
            let start = stream.pos();
            while let Some(ch) = stream.peek_char() {
                if ch == '"' {
                    break;
                }
                stream.next_char();
            }
            let end = stream.pos();
            stream.next_char();
            Some(stream.get_content_slice(start, end))
        } else {
            None
        }
    }

    fn read_macro_arg(&self, stream: &mut CharStream<'a>) -> String {
        // 宏参数解析支持嵌套括号，对应SV-2017 22.5.1节宏参数规则
        if stream.peek_char() == Some('`') {
            stream.next_char();
        }

        let start = stream.pos();
        let mut depth = 0;
        while let Some(ch) = stream.peek_char() {
            match ch {
                '(' => depth += 1,
                ')' if depth == 0 => break,
                ')' => depth -= 1,
                ',' if depth == 0 => break,
                _ => {}
            }
            stream.next_char();
        }
        let end = stream.pos();
        stream.get_content_slice(start, end)
    }

    fn read_to_line_end(&self, stream: &mut CharStream<'a>) -> String {
        let start = stream.pos();
        while let Some(ch) = stream.peek_char() {
            if ch == '\n' {
                break;
            }
            stream.next_char();
        }
        let end = stream.pos();
        stream.get_content_slice(start, end)
    }

    fn skip_to_line_end(&self, stream: &mut CharStream<'a>) {
        while let Some(ch) = stream.peek_char() {
            if ch == '\n' {
                stream.next_char();
                break;
            }
            stream.next_char();
        }
    }

    pub fn in_macro_expansion(&self) -> bool {
        self.expansion.is_in_expansion()
    }
}
