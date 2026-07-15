//! SystemVerilog 词法分析器
//!
//! 完整的 SV 词法状态机，支持所有 token 类型

use crate::base::{FileMgr, Span, SymbolKind, SymbolPool};
use crate::base::file_mgr::FileId;
use crate::lex::char_stream::CharStream;
use crate::lex::error::{
    LexError, LexErrorCollector, LexErrorKind, NumberErrorKind,
};
use crate::lex::preprocessor::{Preprocessor, PreprocessToken};
use crate::lex::token::{IntegerBase, IntegerValue, Token, TokenKind, Trivia};
use rustc_hash::FxHashMap;

// ============================================================================
// LexerState
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LexerState {
    Normal,            // 普通模式
    String,            // 字符串内部
    EscapedIdentifier, // 转义标识符内部
    BlockComment,      // 块注释内部
    MacroArg,          // 宏参数展开中
}

// ============================================================================
// Lexer
// ============================================================================

pub struct Lexer<'a> {
    stream: CharStream<'a>,
    symbols: &'a mut SymbolPool<'a>, // 符号池
    #[allow(dead_code)]
    preprocessor: Preprocessor<'a>,
    errors: LexErrorCollector,    // 错误收集器
    state_stack: Vec<LexerState>, // 状态栈
    current_state: LexerState,    // 当前状态
    keyword_map: FxHashMap<String, TokenKind>, // 关键字查找表
    token_buffer: Vec<Token>,        // 宏展开后的 token 缓冲
    pending_text: Vec<char>,         // 预处理文本缓冲
    preprocessor_text_stack: Vec<(Vec<char>, usize)>,
    #[allow(dead_code)]
    macro_expansion_enabled: bool, // 是否启用宏展开
    #[allow(dead_code)]
    file_mgr: &'a FileMgr,
}

impl<'a> Lexer<'a> {
    pub fn new(
        stream: CharStream<'a>,
        symbols: &'a mut SymbolPool<'a>,
        preprocessor: Preprocessor<'a>,
        file_mgr: &'a FileMgr,
    ) -> Self {
        let mut lexer = Lexer {
            stream,
            symbols,
            preprocessor,
            errors: LexErrorCollector::new(),
            state_stack: Vec::with_capacity(8),
            current_state: LexerState::Normal,
            keyword_map: Self::build_keyword_map(),
            token_buffer: Vec::new(),
            pending_text: Vec::new(),
            preprocessor_text_stack: Vec::new(),
            macro_expansion_enabled: true,
            file_mgr,
        };

        lexer.state_stack.push(LexerState::Normal); // 初始状态
        lexer
    }

    // ========================================================================
    // 关键字映射
    // ========================================================================

    fn build_keyword_map() -> FxHashMap<String, TokenKind> {
        use TokenKind::*;
        let mut map = FxHashMap::default();

        // 模块/设计关键字
        map.insert("module".to_string(), KwModule);
        map.insert("endmodule".to_string(), KwEndmodule);
        map.insert("macromodule".to_string(), KwMacromodule);
        map.insert("program".to_string(), KwProgram);
        map.insert("endprogram".to_string(), KwEndprogram);
        map.insert("interface".to_string(), KwInterface);
        map.insert("endinterface".to_string(), KwEndinterface);
        map.insert("package".to_string(), KwPackage);
        map.insert("endpackage".to_string(), KwEndpackage);
        map.insert("primitive".to_string(), KwPrimitive);
        map.insert("endprimitive".to_string(), KwEndprimitive);
        map.insert("config".to_string(), KwConfig);
        map.insert("endconfig".to_string(), KwEndconfig);
        map.insert("cell".to_string(), KwCell);

        // 数据类型关键字
        map.insert("bit".to_string(), KwBit);
        map.insert("logic".to_string(), KwLogic);
        map.insert("reg".to_string(), KwReg);
        map.insert("wire".to_string(), KwWire);
        map.insert("integer".to_string(), KwInteger);
        map.insert("time".to_string(), KwTime);
        map.insert("real".to_string(), KwReal);
        map.insert("shortreal".to_string(), KwShortreal);
        map.insert("realtime".to_string(), KwRealtime);
        map.insert("byte".to_string(), KwByte);
        map.insert("shortint".to_string(), KwShortint);
        map.insert("int".to_string(), KwInt);
        map.insert("longint".to_string(), KwLongint);
        map.insert("string".to_string(), KwString);
        map.insert("chandle".to_string(), KwChandle);
        map.insert("void".to_string(), KwVoid);
        map.insert("event".to_string(), KwEvent);
        map.insert("mailbox".to_string(), KwMailbox);
        map.insert("semaphore".to_string(), KwSemaphore);

        // 结构化关键字
        map.insert("struct".to_string(), KwStruct);
        map.insert("union".to_string(), KwUnion);
        map.insert("enum".to_string(), KwEnum);
        map.insert("typedef".to_string(), KwTypedef);
        map.insert("packed".to_string(), KwPacked);
        map.insert("unsigned".to_string(), KwUnsigned);
        map.insert("signed".to_string(), KwSigned);
        map.insert("var".to_string(), KwVar);
        map.insert("const".to_string(), KwConst);

        // 过程块关键字
        map.insert("always".to_string(), KwAlways);
        map.insert("always_comb".to_string(), KwAlwaysComb);
        map.insert("always_latch".to_string(), KwAlwaysLatch);
        map.insert("always_ff".to_string(), KwAlwaysFf);
        map.insert("initial".to_string(), KwInitial);
        map.insert("final".to_string(), KwFinal);
        map.insert("generate".to_string(), KwGenerate);
        map.insert("endgenerate".to_string(), KwEndgenerate);
        map.insert("fork".to_string(), KwFork);
        map.insert("join".to_string(), KwJoin);
        map.insert("join_any".to_string(), KwJoinAny);
        map.insert("join_none".to_string(), KwJoinNone);
        map.insert("begin".to_string(), KwBegin);
        map.insert("end".to_string(), KwEnd);
        map.insert("if".to_string(), KwIf);
        map.insert("else".to_string(), KwElse);
        map.insert("case".to_string(), KwCase);
        map.insert("casez".to_string(), KwCasez);
        map.insert("casex".to_string(), KwCasex);
        map.insert("endcase".to_string(), KwEndcase);
        map.insert("for".to_string(), KwFor);
        map.insert("do".to_string(), KwDo);
        map.insert("while".to_string(), KwWhile);
        map.insert("repeat".to_string(), KwRepeat);
        map.insert("forever".to_string(), KwForever);
        map.insert("foreach".to_string(), KwForeach);
        map.insert("break".to_string(), KwBreak);
        map.insert("continue".to_string(), KwContinue);
        map.insert("return".to_string(), KwReturn);

        // OOP 关键字
        map.insert("class".to_string(), KwClass);
        map.insert("endclass".to_string(), KwEndclass);
        map.insert("extends".to_string(), KwExtends);
        map.insert("implements".to_string(), KwImplements);
        map.insert("virtual".to_string(), KwVirtual);
        map.insert("super".to_string(), KwSuper);
        map.insert("new".to_string(), KwNew);
        map.insert("this".to_string(), KwThis);
        map.insert("static".to_string(), KwStatic);
        map.insert("local".to_string(), KwLocal);
        map.insert("protected".to_string(), KwProtected);
        map.insert("rand".to_string(), KwRand);
        map.insert("randc".to_string(), KwRandc);
        map.insert("constraint".to_string(), KwConstraint);
        map.insert("endconstraint".to_string(), KwEndconstraint);
        map.insert("soft".to_string(), KwSoft);
        map.insert("solve".to_string(), KwSolve);
        map.insert("before".to_string(), KwBefore);
        map.insert("inside".to_string(), KwInside);
        map.insert("dist".to_string(), KwDist);
        map.insert("unique".to_string(), KwUnique);
        map.insert("priority".to_string(), KwPriority);
        map.insert("wildcard".to_string(), KwWildcard);
        map.insert("randomize".to_string(), KwRandomize);
        map.insert("post_randomize".to_string(), KwPostRandomize);
        map.insert("pre_randomize".to_string(), KwPreRandomize);
        map.insert("on".to_string(), KwOn);

        // 模块/端口关键字
        map.insert("input".to_string(), KwInput);
        map.insert("output".to_string(), KwOutput);
        map.insert("inout".to_string(), KwInout);
        map.insert("ref".to_string(), KwRef);
        map.insert("port".to_string(), KwPort);
        map.insert("modport".to_string(), KwModport);
        map.insert("import".to_string(), KwImport);
        map.insert("export".to_string(), KwExport);

        // 函数/任务关键字
        map.insert("function".to_string(), KwFunction);
        map.insert("endfunction".to_string(), KwEndfunction);
        map.insert("task".to_string(), KwTask);
        map.insert("endtask".to_string(), KwEndtask);
        map.insert("automatic".to_string(), KwAutomatic);
        map.insert("pure".to_string(), KwPure);
        map.insert("extern".to_string(), KwExtern);

        // 断言关键字
        map.insert("assert".to_string(), KwAssert);
        map.insert("assume".to_string(), KwAssume);
        map.insert("cover".to_string(), KwCover);
        map.insert("restrict".to_string(), KwRestrict);
        map.insert("assert_property".to_string(), KwAssertProperty);
        map.insert("assume_property".to_string(), KwAssumeProperty);
        map.insert("cover_property".to_string(), KwCoverProperty);
        map.insert("expect_property".to_string(), KwExpectProperty);
        map.insert("sequence".to_string(), KwSequence);
        map.insert("endsequence".to_string(), KwEndsequence);
        map.insert("property".to_string(), KwProperty);
        map.insert("endproperty".to_string(), KwEndproperty);

        // 覆盖率关键字
        map.insert("covergroup".to_string(), KwCovergroup);
        map.insert("endgroup".to_string(), KwEndgroup);
        map.insert("coverpoint".to_string(), KwCoverpoint);
        map.insert("bins".to_string(), KwBins);
        map.insert("illegal_bins".to_string(), KwIllegalBins);
        map.insert("ignore_bins".to_string(), KwIgnoreBins);
        map.insert("cross".to_string(), KwCross);
        map.insert("with".to_string(), KwWith);
        map.insert("sample".to_string(), KwSample);

        // 其他关键字
        map.insert("specify".to_string(), KwSpecify);
        map.insert("endspecify".to_string(), KwEndspecify);
        map.insert("pulldown".to_string(), KwPulldown);
        map.insert("pullup".to_string(), KwPullup);
        map.insert("defparam".to_string(), KwDefparam);
        map.insert("alias".to_string(), KwAlias);
        map.insert("lets".to_string(), KwLets);
        map.insert("matches".to_string(), KwMatches);
        map.insert("first_match".to_string(), KwFirstMatch);
        map.insert("nettype".to_string(), KwNettype);
        map.insert("clocktime".to_string(), KwClocktime);
        map.insert("clock_block".to_string(), KwClockBlock);
        map.insert("default".to_string(), KwDefault);
        map.insert("endclocktime".to_string(), KwEndclocktime);

        map
    }

    // ========================================================================
    // 主入口
    // ========================================================================

    pub fn next_token(&mut self) -> Option<Result<Token, LexError>> {
        if !self.preprocessor_text_stack.is_empty() {
            let leading = self.skip_trivia();
            return self.next_token_from_preprocessor_text(leading);
        }

        // 优先消费 pending_text
        if !self.pending_text.is_empty() {
            let ch = self.pending_text.remove(0);
            // 创建一个临时的 CharStream？不，我们直接处理
            // 简化：把字符塞回流里（需要 CharStream 支持）
            // 暂时：返回单个字符 token
            let span = self.current_span(self.stream.pos());
            let kind = match ch {
                '{' => TokenKind::LBrace,
                '}' => TokenKind::RBrace,
                '(' => TokenKind::LParen,
                ')' => TokenKind::RParen,
                ';' => TokenKind::Semicolon,
                ',' => TokenKind::Comma,
                '.' => TokenKind::Dot,
                ':' => TokenKind::Colon,
                '#' => TokenKind::Hash,
                '@' => TokenKind::At,
                '?' => TokenKind::Question,
                _ => {
                    let sym = self.symbols
                        .create_symbol(&ch.to_string(), SymbolKind::Variable);
                    TokenKind::Identifier(sym)
                }
            };

            let leading = self.skip_trivia();
            let tok = Token::new(kind, span).with_leading(leading);
            return Some(Ok(tok));
        }

        let leading = self.skip_trivia();

        if self.stream.is_eof() {
            let tok = Token::eof(self.stream.file_id());
            return Some(Ok(tok.with_leading(leading)));
        }

        let token = match self.current_state {
            LexerState::Normal => self.lex_normal(),
            LexerState::String => self.lex_string(),
            LexerState::EscapedIdentifier => self.lex_escaped_identifier(),
            LexerState::BlockComment => self.lex_block_comment(),
            LexerState::MacroArg => self.lex_macro_arg(),
        };

        let trailing = self.skip_trivia();
        match token {
            Some(Ok(tok)) => {
                Some(Ok(tok.with_leading(leading).with_trailing(trailing)))
            }
            Some(Err(e)) => Some(Err(e)),
            None => None,
        }
    }

    // ========================================================================
    // 核心词法函数
    // ========================================================================

    fn lex_normal(&mut self) -> Option<Result<Token, LexError>> {
        let ch = self.stream.peek_char()?;

        match ch {
            // 标识符
            c if self.is_identifier_start(c) => Some(self.lex_identifier()),
            // 数字
            c if self.is_digit(c) => Some(self.lex_number()),
            // 字符串
            '"' => Some(self.lex_string_literal()),
            // 转义标识符
            '\\' => Some(self.lex_escaped_identifier_start()),
            // 系统名称
            '$' => Some(self.lex_system_name()),
            // 预处理调用（宏）
            '`' => Some(self.lex_preprocessor_call()),
            // 分隔符和运算符
            '{' => {
                let start = self.stream.pos();
                self.stream.next_char();
                Some(Ok(self.token_without_trivia(TokenKind::LBrace, self.current_span(start))))
            }
            '}' => {
                let start = self.stream.pos();
                self.stream.next_char();
                Some(Ok(self.token_without_trivia(TokenKind::RBrace, self.current_span(start))))
            }
            '[' => Some(self.lex_lbracket()),
            ']' => {
                let start = self.stream.pos();
                self.stream.next_char();
                Some(Ok(self.token_without_trivia(TokenKind::RBrack, self.current_span(start))))
            }
            '(' => Some(self.lex_lparen()),
            ')' => {
                let start = self.stream.pos();
                self.stream.next_char();
                Some(Ok(self.token_without_trivia(TokenKind::RParen, self.current_span(start))))
            }
            ';' => {
                let start = self.stream.pos();
                self.stream.next_char();
                Some(Ok(self.token_without_trivia(TokenKind::Semicolon, self.current_span(start))))
            }
            ',' => {
                let start = self.stream.pos();
                self.stream.next_char();
                Some(Ok(self.token_without_trivia(TokenKind::Comma, self.current_span(start))))
            }
            '.' => Some(self.lex_dot()),
            ':' => Some(self.lex_colon()),
            '#' => Some(self.lex_hash()),
            '@' => {
                let start = self.stream.pos();
                self.stream.next_char();
                Some(Ok(self.token_without_trivia(TokenKind::At, self.current_span(start))))
            }
            '?' => {
                let start = self.stream.pos();
                self.stream.next_char();
                Some(Ok(self.token_without_trivia(TokenKind::Question, self.current_span(start))))
            }
            // 运算符
            '&' => Some(self.lex_ampersand()),
            '|' => Some(self.lex_pipe()),
            '^' => Some(self.lex_caret()),
            '~' => Some(self.lex_tilde()),
            '!' => Some(self.lex_bang()),
            '=' => Some(self.lex_equal()),
            '<' => Some(self.lex_lt()),
            '>' => Some(self.lex_gt()),
            '+' => Some(self.lex_plus()),
            '-' => Some(self.lex_minus()),
            '*' => Some(self.lex_star()),
            '%' => Some(self.lex_percent()),
            '/' => Some(self.lex_slash()),
            // 单引号（用于类型转换）
            '\'' => Some(self.lex_quote()),
            // 未知字符
            _ => Some(self.lex_invalid_char()),
        }
    }

    // ========================================================================
    // 标识符
    // ========================================================================

    fn lex_identifier(&mut self) -> Result<Token, LexError> {
        let start = self.stream.pos();
        let name = self.read_identifier_string();
        let span = self.current_span(start);

        // 检查是否为关键字
        if let Some(&keyword) = self.keyword_map.get(&name) {
            return Ok(Token::new(keyword, span));
        }

        // 检查是否为预处理宏调用
        // if self.stream.peek_char() == Some('`') {
        //     // 宏调用
        // }

        let sym = self.symbols.create_symbol(&name, SymbolKind::Variable);
        Ok(Token::new(TokenKind::Identifier(sym), span))
    }

    // ========================================================================
    // 数字字面量
    // ========================================================================

    fn lex_number(&mut self) -> Result<Token, LexError> {
        let start = self.stream.pos();
        let mut width = None;
        let mut base = IntegerBase::Decimal;
        let mut sign = false;

        // 检查是否有位宽
        if let Some(ch) = self.stream.peek_char() {
            if ch.is_ascii_digit() {
                let width_str = self.read_number_string();
                if let Ok(w) = width_str.parse::<u64>() {
                    width = Some(w);
                }
            }
        }

        // 检查是否有基
        if self.stream.peek_char() == Some('\'') {
            self.stream.next_char();
            let base_char = self.stream.peek_char().unwrap_or(' ');
            base = match base_char {
                'b' | 'B' => {
                    self.stream.next_char();
                    IntegerBase::Binary
                }
                'o' | 'O' => {
                    self.stream.next_char();
                    IntegerBase::Octal
                }
                'd' | 'D' => {
                    self.stream.next_char();
                    IntegerBase::Decimal
                }
                'h' | 'H' => {
                    self.stream.next_char();
                    IntegerBase::Hex
                }
                's' | 'S' => {
                    self.stream.next_char();
                    sign = true;
                    let base_char = self.stream.peek_char().unwrap_or(' ');
                    match base_char {
                        'b' | 'B' => {
                            self.stream.next_char();
                            IntegerBase::Binary
                        }
                        'o' | 'O' => {
                            self.stream.next_char();
                            IntegerBase::Octal
                        }
                        'd' | 'D' => {
                            self.stream.next_char();
                            IntegerBase::Decimal
                        }
                        'h' | 'H' => {
                            self.stream.next_char();
                            IntegerBase::Hex
                        }
                        _ => {
                            return Err(LexError::new(
                                LexErrorKind::NumberParseError(
                                    NumberErrorKind::UnknownBase,
                                ),
                                self.current_span(start),
                            ));
                        }
                    }
                }
                _ => {
                    return Err(LexError::new(
                        LexErrorKind::NumberParseError(
                            NumberErrorKind::UnknownBase,
                        ),
                        self.current_span(start),
                    ));
                }
            };
        }

        let number_str = self.read_number_string(); // 读取数字body
        // 解析数字
        let value = match self.parse_number_value(&number_str, base) {
            Ok(v) => v,
            Err(kind) => {
                return Err(LexError::new(
                    LexErrorKind::NumberParseError(kind),
                    self.current_span(start),
                ));
            }
        };

        let span = self.current_span(start);
        Ok(Token::new(
            TokenKind::IntegerLiteral(IntegerValue {
                bits: value,
                width,
                signed: sign,
                base,
            }),
            span,
        ))
    }

    fn parse_number_value(
        &self,
        s: &str,
        base: IntegerBase,
    ) -> Result<u64, NumberErrorKind> {
        let radix = match base {
            IntegerBase::Binary => 2,
            IntegerBase::Octal => 8,
            IntegerBase::Decimal => 10,
            IntegerBase::Hex => 16,
            IntegerBase::Unbased => 10,
        };

        u64::from_str_radix(s, radix)
            .map_err(|_| NumberErrorKind::InvalidBaseCharacter)
    }

    // ========================================================================
    // 字符串字面量
    // ========================================================================

    fn lex_string_literal(&mut self) -> Result<Token, LexError> {
        let start = self.stream.pos();
        self.stream.next_char(); // 跳过开始的 "

        let mut content = String::new();

        while let Some(ch) = self.stream.peek_char() {
            match ch {
                '"' => {
                    self.stream.next_char();
                    let span = self.current_span(start);
                    let string_id = self.symbols.strings().intern(&content);
                    return Ok(Token::new(
                        TokenKind::StringLiteral(string_id),
                        span,
                    ));
                }
                '\\' => {
                    self.stream.next_char();
                    if let Some(esc) = self.stream.peek_char() {
                        let escape = self.parse_escape_sequence(esc);
                        content.push(escape);
                        self.stream.next_char();
                    } else {
                        return Err(LexError::new(
                            LexErrorKind::InvalidEscapeSequence {
                                sequence: "\\".to_string(),
                            },
                            self.current_span(start),
                        ));
                    }
                }
                '\n' => {
                    // 未闭合的字符串
                    return Err(LexError::new(
                        LexErrorKind::UnclosedString,
                        self.current_span(start),
                    ));
                }
                _ => {
                    content.push(ch);
                    self.stream.next_char();
                }
            }
        }

        Err(LexError::new(
            LexErrorKind::UnclosedString,
            self.current_span(start),
        ))
    }

    fn parse_escape_sequence(&self, ch: char) -> char {
        match ch {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            '\\' => '\\',
            '"' => '"',
            '\'' => '\'',
            _ => ch,
        }
    }

    // ========================================================================
    // 注释
    // ========================================================================

    fn lex_block_comment(&mut self) -> Option<Result<Token, LexError>> {
        let start = self.stream.pos();
        let mut depth = 1;

        while depth > 0 {
            if let Some(ch) = self.stream.peek_char() {
                if ch == '/' && self.peek_char_at(1) == Some('*') {
                    depth += 1;
                    self.stream.next_char();
                    self.stream.next_char();
                } else if ch == '*' && self.peek_char_at(1) == Some('/') {
                    depth -= 1;
                    self.stream.next_char();
                    self.stream.next_char();
                } else {
                    self.stream.next_char();
                }
            } else {
                return Some(Err(LexError::new(
                    LexErrorKind::UnclosedBlockComment,
                    self.current_span(start),
                )));
            }
        }

        let span = self.current_span(start);
        let string_id = self.symbols.strings().intern("");
        Some(Ok(Token::new(TokenKind::Comment(string_id), span)))
    }

    // ========================================================================
    // 跳过空白和注释，返回收集到的 Trivia (用于 Lexer)
    // ========================================================================

    pub fn skip_trivia(&mut self) -> Vec<Trivia> {
        let mut trivia = Vec::new();
        while let Some(ch) = self.stream.peek_char() {
            if ch.is_whitespace() {
                self.stream.next_char();
                continue;
            }
            // 行注释
            if ch == '/' && self.peek_char_at(1) == Some('/') {
                let start = self.stream.pos();
                while let Some(c) = self.stream.peek_char() {
                    if c == '\n' {
                        break;
                    }
                    self.stream.next_char();
                }
                let _span = self.current_span(start);
                let string_id = self.symbols.strings().intern("");
                trivia.push(Trivia::LineComment(string_id));
                continue;
            }
            // 块注释
            if ch == '/' && self.peek_char_at(1) == Some('*') {
                self.stream.next_char(); // 跳过 '/'
                self.stream.next_char(); // 跳过 '*'
                let start = self.stream.pos();
                let mut depth = 1;
                while depth > 0 {
                    if let Some(c) = self.stream.peek_char() {
                        if c == '/' && self.peek_char_at(1) == Some('*') {
                            depth += 1;
                            self.stream.next_char();
                            self.stream.next_char();
                        } else if c == '*' && self.peek_char_at(1) == Some('/')
                        {
                            depth -= 1;
                            self.stream.next_char();
                            self.stream.next_char();
                        } else {
                            self.stream.next_char();
                        }
                    } else {
                        break;
                    }
                }
                let _span = self.current_span(start);
                let string_id = self.symbols.strings().intern("");
                trivia.push(Trivia::BlockComment(string_id));
                continue;
            }
            break;
        }
        trivia
    }

    // ========================================================================
    // 运算符处理
    // ========================================================================

    fn lex_ampersand(&mut self) -> Result<Token, LexError> {
        let start = self.stream.pos();
        self.stream.next_char();

        match self.stream.peek_char() {
            Some('&') => {
                self.stream.next_char();
                Ok(self.token_without_trivia(
                    TokenKind::OpLogicalAnd,
                    self.current_span(start),
                ))
            }
            Some('=') => {
                self.stream.next_char();
                Ok(self.token_without_trivia(
                    TokenKind::OpAndAssign,
                    self.current_span(start),
                ))
            }
            _ => Ok(self.token_without_trivia(
                TokenKind::OpBitAnd,
                self.current_span(start),
            )),
        }
    }

    fn lex_pipe(&mut self) -> Result<Token, LexError> {
        let start = self.stream.pos();
        self.stream.next_char();

        match self.stream.peek_char() {
            Some('|') => {
                self.stream.next_char();
                Ok(self.token_without_trivia(
                    TokenKind::OpLogicalOr,
                    self.current_span(start),
                ))
            }
            Some('=') => {
                self.stream.next_char();
                Ok(self.token_without_trivia(
                    TokenKind::OpOrAssign,
                    self.current_span(start),
                ))
            }
            _ => Ok(self.token_without_trivia(
                TokenKind::OpBitOr,
                self.current_span(start),
            )),
        }
    }

    fn lex_equal(&mut self) -> Result<Token, LexError> {
        let start = self.stream.pos();
        self.stream.next_char();

        match self.stream.peek_char() {
            Some('=') => {
                self.stream.next_char();
                match self.stream.peek_char() {
                    Some('?') => {
                        self.stream.next_char();
                        Ok(self.token_without_trivia(
                            TokenKind::OpWildcardEq,
                            self.current_span(start),
                        ))
                    }
                    Some('=') => {
                        self.stream.next_char();
                        match self.stream.peek_char() {
                            Some('?') => {
                                self.stream.next_char();
                                Ok(self.token_without_trivia(
                                    TokenKind::OpWildcardCaseEq,
                                    self.current_span(start),
                                ))
                            }
                            _ => Ok(self.token_without_trivia(
                                TokenKind::OpCaseEq,
                                self.current_span(start),
                            )),
                        }
                    }
                    _ => Ok(self.token_without_trivia(
                        TokenKind::OpEq,
                        self.current_span(start),
                    )),
                }
            }
            Some('?') => {
                self.stream.next_char();
                match self.stream.peek_char() {
                    Some('=') => {
                        self.stream.next_char();
                        Ok(self.token_without_trivia(
                            TokenKind::OpWildcardEq,
                            self.current_span(start),
                        ))
                    }
                    _ => Ok(self.token_without_trivia(
                        TokenKind::OpEq,
                        self.current_span(start),
                    )),
                }
            }
            _ => Ok(self.token_without_trivia(
                TokenKind::OpAssign,
                self.current_span(start),
            )),
        }
    }

    fn lex_lt(&mut self) -> Result<Token, LexError> {
        let start = self.stream.pos();
        self.stream.next_char();

        match self.stream.peek_char() {
            Some('<') => {
                self.stream.next_char();
                match self.stream.peek_char() {
                    Some('=') => {
                        self.stream.next_char();
                        Ok(self.token_without_trivia(
                            TokenKind::OpArithLshiftAssign,
                            self.current_span(start),
                        ))
                    }
                    Some('<') => {
                        self.stream.next_char();
                        Ok(self.token_without_trivia(
                            TokenKind::OpArithLshift,
                            self.current_span(start),
                        ))
                    }
                    _ => Ok(self.token_without_trivia(
                        TokenKind::OpLshift,
                        self.current_span(start),
                    )),
                }
            }
            Some('=') => {
                self.stream.next_char();
                Ok(self.token_without_trivia(
                    TokenKind::OpLe,
                    self.current_span(start),
                ))
            }
            _ => Ok(self.token_without_trivia(
                TokenKind::OpLt,
                self.current_span(start),
            )),
        }
    }

    fn lex_gt(&mut self) -> Result<Token, LexError> {
        let start = self.stream.pos();
        self.stream.next_char();

        match self.stream.peek_char() {
            Some('>') => {
                self.stream.next_char();
                match self.stream.peek_char() {
                    Some('=') => {
                        self.stream.next_char();
                        Ok(self.token_without_trivia(
                            TokenKind::OpArithRshiftAssign,
                            self.current_span(start),
                        ))
                    }
                    Some('>') => {
                        self.stream.next_char();
                        Ok(self.token_without_trivia(
                            TokenKind::OpArithRshift,
                            self.current_span(start),
                        ))
                    }
                    _ => Ok(self.token_without_trivia(
                        TokenKind::OpRshift,
                        self.current_span(start),
                    )),
                }
            }
            Some('=') => {
                self.stream.next_char();
                Ok(self.token_without_trivia(
                    TokenKind::OpGe,
                    self.current_span(start),
                ))
            }
            _ => Ok(self.token_without_trivia(
                TokenKind::OpGt,
                self.current_span(start),
            )),
        }
    }

    fn lex_plus(&mut self) -> Result<Token, LexError> {
        let start = self.stream.pos();
        self.stream.next_char();

        match self.stream.peek_char() {
            Some('+') => {
                self.stream.next_char();
                Ok(self.token_without_trivia(
                    TokenKind::OpIncrement,
                    self.current_span(start),
                ))
            }
            Some('=') => {
                self.stream.next_char();
                Ok(self.token_without_trivia(
                    TokenKind::OpPlusAssign,
                    self.current_span(start),
                ))
            }
            _ => Ok(self.token_without_trivia(
                TokenKind::OpPlus,
                self.current_span(start),
            )),
        }
    }

    fn lex_minus(&mut self) -> Result<Token, LexError> {
        let start = self.stream.pos();
        self.stream.next_char();

        match self.stream.peek_char() {
            Some('-') => {
                self.stream.next_char();
                Ok(self.token_without_trivia(
                    TokenKind::OpDecrement,
                    self.current_span(start),
                ))
            }
            Some('=') => {
                self.stream.next_char();
                Ok(self.token_without_trivia(
                    TokenKind::OpMinusAssign,
                    self.current_span(start),
                ))
            }
            Some('>') => {
                self.stream.next_char();
                Ok(self.token_without_trivia(
                    TokenKind::OpArrow,
                    self.current_span(start),
                ))
            }
            _ => Ok(self.token_without_trivia(
                TokenKind::OpMinus,
                self.current_span(start),
            )),
        }
    }

    fn lex_star(&mut self) -> Result<Token, LexError> {
        let start = self.stream.pos();
        self.stream.next_char();

        match self.stream.peek_char() {
            Some('=') => {
                self.stream.next_char();
                Ok(self.token_without_trivia(
                    TokenKind::OpStarAssign,
                    self.current_span(start),
                ))
            }
            Some('*') => {
                self.stream.next_char();
                Ok(self.token_without_trivia(
                    TokenKind::OpPower,
                    self.current_span(start),
                ))
            }
            _ => Ok(self.token_without_trivia(
                TokenKind::OpStar,
                self.current_span(start),
            )),
        }
    }

    fn lex_slash(&mut self) -> Result<Token, LexError> {
        let start = self.stream.pos();
        self.stream.next_char();

        match self.stream.peek_char() {
            Some('/') => {
                // 行注释
                self.stream.next_char();
                while let Some(ch) = self.stream.peek_char() {
                    if ch == '\n' {
                        break;
                    }
                    self.stream.next_char();
                }
                let span = self.current_span(start);
                Ok(Token::new(
                    TokenKind::Comment(self.symbols.strings().intern("")),
                    span,
                ))
            }
            Some('*') => {
                // 块注释
                self.stream.next_char();
                self.current_state = LexerState::BlockComment;
                let span = self.current_span(start);
                Ok(Token::new(
                    TokenKind::Comment(self.symbols.strings().intern("")),
                    span,
                ))
            }
            Some('=') => {
                self.stream.next_char();
                Ok(self.token_without_trivia(
                    TokenKind::OpSlashAssign,
                    self.current_span(start),
                ))
            }
            _ => Ok(self.token_without_trivia(
                TokenKind::OpSlash,
                self.current_span(start),
            )),
        }
    }

    // ========================================================================
    // 分隔符
    // ========================================================================

    fn lex_dot(&mut self) -> Result<Token, LexError> {
        let start = self.stream.pos();
        self.stream.next_char();

        match self.stream.peek_char() {
            Some('*') => {
                self.stream.next_char();
                Ok(self.token_without_trivia(
                    TokenKind::OpStar,
                    self.current_span(start),
                ))
            }
            _ => Ok(self.token_without_trivia(
                TokenKind::Dot,
                self.current_span(start),
            )),
        }
    }

    fn lex_colon(&mut self) -> Result<Token, LexError> {
        let start = self.stream.pos();
        self.stream.next_char();

        match self.stream.peek_char() {
            Some(':') => {
                self.stream.next_char();
                Ok(self.token_without_trivia(
                    TokenKind::DoubleColon,
                    self.current_span(start),
                ))
            }
            _ => Ok(self.token_without_trivia(
                TokenKind::Colon,
                self.current_span(start),
            )),
        }
    }

    fn lex_hash(&mut self) -> Result<Token, LexError> {
        let start = self.stream.pos();
        self.stream.next_char();

        match self.stream.peek_char() {
            Some('#') => {
                self.stream.next_char();
                Ok(self.token_without_trivia(
                    TokenKind::OpStreamLsh,
                    self.current_span(start),
                ))
            }
            _ => Ok(self.token_without_trivia(
                TokenKind::Hash,
                self.current_span(start),
            )),
        }
    }

    fn lex_lbracket(&mut self) -> Result<Token, LexError> {
        let start = self.stream.pos();
        self.stream.next_char();

        match self.stream.peek_char() {
            Some(']') => {
                self.stream.next_char();
                Ok(self.token_without_trivia(
                    TokenKind::OpStreamRsh,
                    self.current_span(start),
                ))
            }
            _ => Ok(self.token_without_trivia(
                TokenKind::LBrack,
                self.current_span(start),
            )),
        }
    }

    fn lex_lparen(&mut self) -> Result<Token, LexError> {
        let start = self.stream.pos();
        self.stream.next_char();

        match self.stream.peek_char() {
            Some('*') => {
                self.stream.next_char();
                // 实际是注释开始，但已经在注释中处理
                Ok(self.token_without_trivia(
                    TokenKind::LParen,
                    self.current_span(start),
                ))
            }
            _ => Ok(self.token_without_trivia(
                TokenKind::LParen,
                self.current_span(start),
            )),
        }
    }

    fn lex_quote(&mut self) -> Result<Token, LexError> {
        let start = self.stream.pos();
        self.stream.next_char();

        // 检查是否为类型转换
        Ok(self
            .token_without_trivia(TokenKind::Quote, self.current_span(start)))
    }

    // ========================================================================
    // 辅助函数
    // ========================================================================

    fn is_identifier_start(&self, ch: char) -> bool {
        ch.is_alphabetic() || ch == '_'
    }

    fn is_identifier_char(&self, ch: char) -> bool {
        ch.is_alphanumeric() || ch == '_' || ch == '$'
    }

    fn is_digit(&self, ch: char) -> bool {
        ch.is_ascii_digit()
    }

    fn read_identifier_string(&mut self) -> String {
        let start = self.stream.pos();
        while let Some(ch) = self.stream.peek_char() {
            if !self.is_identifier_char(ch) {
                break;
            }
            self.stream.next_char();
        }
        let end = self.stream.pos();
        if let Some(content) = self.stream.get_content() {
            content[start..end].to_string()
        } else {
            String::new()
        }
    }

    fn read_identifier(&mut self) -> String {
        self.read_identifier_string()
    }

    fn read_number_string(&mut self) -> String {
        let start = self.stream.pos();
        while let Some(ch) = self.stream.peek_char() {
            if !ch.is_ascii_digit()
                && ch != '_'
                && ch != '.'
                && ch != 'e'
                && ch != 'E'
                && ch != '-'
            {
                break;
            }
            self.stream.next_char();
        }
        let end = self.stream.pos();
        if let Some(content) = self.stream.get_content() {
            content[start..end].to_string()
        } else {
            String::new()
        }
    }

    fn current_span(&self, start: usize) -> Span {
        let end = self.stream.pos();
        Span::new(self.stream.file_id(), start, end)
    }

    fn token_without_trivia(&self, kind: TokenKind, span: Span) -> Token {
        Token::new(kind, span)
    }

    fn peek_char_at(&self, offset: usize) -> Option<char> {
        let content = self.stream.get_content()?;
        let mut idx = self.stream.pos();
        for _ in 0..offset {
            let ch = content[idx..].chars().next()?;
            idx += ch.len_utf8();
        }
        content[idx..].chars().next()
    }

    fn read_hex_escape(&mut self, digits: usize) -> char {
        let mut value = 0u32;
        for _ in 0..digits {
            if let Some(c) = self.stream.peek_char() {
                if let Some(d) = c.to_digit(16) {
                    value = (value << 4) | d;
                    self.stream.next_char();
                    continue;
                }
            }
            break;
        }
        char::from_u32(value).unwrap_or('\u{FFFD}')
    }

    fn read_oct_escape(&mut self) -> char {
        let mut value = 0u32;
        for _ in 0..3 {
            if let Some(c) = self.stream.peek_char() {
                if let Some(d) = c.to_digit(8) {
                    value = (value << 3) | d;
                    self.stream.next_char();
                    continue;
                }
            }
            break;
        }
        char::from_u32(value).unwrap_or('\u{FFFD}')
    }

    // ========================================================================
    // 错误处理
    // ========================================================================

    fn lex_invalid_char(&mut self) -> Result<Token, LexError> {
        let ch = self.stream.peek_char().unwrap_or('\0');
        let span = self.current_span(self.stream.pos());
        self.stream.next_char();
        Err(LexError::new(LexErrorKind::InvalidCharacter { char: ch }, span))
    }

    // ========================================================================
    // 特殊字符
    // ========================================================================

    fn lex_escaped_identifier_start(&mut self) -> Result<Token, LexError> {
        let start = self.stream.pos();
        self.stream.next_char(); // 跳过 '\'

        let ident = self.read_escaped_identifier_body();

        if ident.is_empty() {
            return Err(LexError::new(
                LexErrorKind::InvalidEscapedIdentifier,
                self.current_span(start),
            ));
        }

        let sym = self.symbols.create_symbol(&ident, SymbolKind::Variable);
        Ok(self.token_without_trivia(
            TokenKind::Identifier(sym),
            self.current_span(start),
        ))
    }

    fn read_escaped_identifier_body(&mut self) -> String {
        let start = self.stream.pos();
        while let Some(ch) = self.stream.peek_char() {
            if ch.is_whitespace() {
                // 转义标识符以空白结束，空白不属于标识符
                break;
            }
            self.stream.next_char();
        }
        let end = self.stream.pos();
        if let Some(content) = self.stream.get_content() {
            content[start..end].to_string()
        } else {
            String::new()
        }
    }

    fn lex_escaped_identifier(&mut self) -> Option<Result<Token, LexError>> {
        let start = self.stream.pos();
        self.stream.next_char(); // 跳过 '\'

        let ident = self.read_escaped_identifier_body();

        if ident.is_empty() {
            return Some(Err(LexError::new(
                LexErrorKind::InvalidEscapedIdentifier,
                self.current_span(start),
            )));
        }

        let sym = self.symbols.create_symbol(&ident, SymbolKind::Variable);
        Some(Ok(self.token_without_trivia(
            TokenKind::Identifier(sym),
            self.current_span(start),
        )))
    }

    fn lex_system_name(&mut self) -> Result<Token, LexError> {
        let start = self.stream.pos();

        // 跳过 '$'
        self.stream.next_char();

        // 读取标识符主体
        let name = self.read_identifier_string();

        if name.is_empty() {
            return Err(LexError::new(
                LexErrorKind::InvalidSystemName,
                self.current_span(start),
            ));
        }

        let sym = self.symbols.create_symbol(&name, SymbolKind::Function);
        let span = self.current_span(start);

        Ok(self.token_without_trivia(
            TokenKind::SystemName(sym),
            span,
        ))
    }

    fn lex_preprocessor_call(&mut self) -> Result<Token, LexError> {
        let start = self.stream.pos();
        self.stream.next_char(); // 跳过 '`'

        let tokens = self.preprocessor.handle_preprocessor_directive();

        if let Some(tokens) = tokens {
            for token in tokens {
                if let PreprocessToken::Text(content, _) = token {
                    self.preprocessor_text_stack.push((content.chars().collect(), 0));
                }
            }
        }

        let leading = self.skip_trivia();
        if let Some(tok) = self.next_token_from_preprocessor_text(leading) {
            return tok;
        }

        Ok(self.token_without_trivia(
            TokenKind::Whitespace,
            self.current_span(start),
        ))
    }

    fn next_token_from_preprocessor_text(
        &mut self,
        leading: Vec<Trivia>,
    ) -> Option<Result<Token, LexError>> {
        while let Some((text, pos)) = self.preprocessor_text_stack.last_mut() {
            if *pos >= text.len() {
                self.preprocessor_text_stack.pop();
                continue;
            }
            let ch = text[*pos];
            *pos += 1;

            let span = self.current_span(self.stream.pos());

            let kind = match ch {
                '{' => TokenKind::LBrace,
                '}' => TokenKind::RBrace,
                '(' => TokenKind::LParen,
                ')' => TokenKind::RParen,
                ';' => TokenKind::Semicolon,
                ',' => TokenKind::Comma,
                c if c.is_ascii_digit() => TokenKind::IntegerLiteral(IntegerValue {
                    bits: c.to_digit(10).unwrap() as u64,
                    width: None,
                    signed: false,
                    base: IntegerBase::Decimal,
                }),
                _ => {
                    let sym = self.symbols
                        .create_symbol(&ch.to_string(), SymbolKind::Variable);
                    TokenKind::Identifier(sym)
                }
            };

            return Some(Ok(
                self.token_without_trivia(kind, span)
                    .with_leading(leading)
            ));
        }
        None
    }

    fn lex_string(&mut self) -> Option<Result<Token, LexError>> {
        let start = self.stream.pos();
        self.stream.next_char(); // 跳过开头的 '"'

        let mut content = String::new();

        loop {
            match self.stream.peek_char() {
                Some('"') => {
                    // 字符串正常结束
                    self.stream.next_char();
                    let span = self.current_span(start);
                    let string_id = self.symbols.strings().intern(&content);
                    return Some(Ok(self.token_without_trivia(
                        TokenKind::StringLiteral(string_id),
                        span,
                    )));
                }

                Some('\\') => {
                    // 转义序列
                    self.stream.next_char();
                    match self.stream.peek_char() {
                        Some('n') => {
                            content.push('\n');
                            self.stream.next_char();
                        }
                        Some('t') => {
                            content.push('\t');
                            self.stream.next_char();
                        }
                        Some('r') => {
                            content.push('\r');
                            self.stream.next_char();
                        }
                        Some('\\') => {
                            content.push('\\');
                            self.stream.next_char();
                        }
                        Some('"') => {
                            content.push('"');
                            self.stream.next_char();
                        }
                        Some('\'') => {
                            content.push('\'');
                            self.stream.next_char();
                        }
                        Some('x') => {
                            // \xAB
                            self.stream.next_char();
                            let esc = self.read_hex_escape(2);
                            content.push(esc);
                        }
                        //
                        Some(c) if (c as char).is_digit(8) => {
                            // \123
                            let esc = self.read_oct_escape();
                            content.push(esc);
                        }
                        Some(c) => {
                            let seq_start = self.stream.pos();
                            self.stream.next_char();
                            return Some(Err(LexError::new(
                                LexErrorKind::InvalidEscapeSequence {
                                    sequence: format!("\\{}", c),
                                },
                                self.current_span(seq_start),
                            )));
                        }
                        None => {
                            return Some(Err(LexError::new(
                                LexErrorKind::UnclosedString,
                                self.current_span(start),
                            )));
                        }
                    }
                }

                Some('\n') => {
                    // 未闭合字符串遇到换行
                    return Some(Err(LexError::new(
                        LexErrorKind::UnclosedString,
                        self.current_span(start),
                    )));
                }

                Some(c) => {
                    content.push(c);
                    self.stream.next_char();
                }

                None => {
                    // EOF
                    return Some(Err(LexError::new(
                        LexErrorKind::UnclosedString,
                        self.current_span(start),
                    )));
                }
            }
        }
    }

    fn lex_macro_arg(&mut self) -> Option<Result<Token, LexError>> {
        let start = self.stream.pos();

        let mut depth = 0; // 括号深度
        let mut content = String::new();

        loop {
            match self.stream.peek_char() {
                Some('(') => {
                    depth += 1;
                    content.push('(');
                    self.stream.next_char();
                }

                Some(')') => {
                    if depth == 0 {
                        // 实参列表结束
                        break;
                    }
                    depth -= 1;
                    content.push(')');
                    self.stream.next_char();
                }

                Some(',') => {
                    if depth == 0 {
                        // 实参分隔符
                        break;
                    }
                    content.push(',');
                    self.stream.next_char();
                }

                Some('"') => {
                    // 字符串内部，不解析 , )
                    content.push('"');
                    self.stream.next_char();

                    while let Some(c) = self.stream.peek_char() {
                        if c == '\\' {
                            content.push('\\');
                            self.stream.next_char();
                            if let Some(esc) = self.stream.peek_char() {
                                content.push(esc);
                                self.stream.next_char();
                            }
                            continue;
                        }
                        if c == '"' {
                            content.push('"');
                            self.stream.next_char();
                            break;
                        }
                        content.push(c);
                        self.stream.next_char();
                    }
                }

                Some(c) => {
                    content.push(c);
                    self.stream.next_char();
                }

                None => {
                    // EOF：宏实参未闭合
                    return Some(Err(LexError::new(
                        LexErrorKind::MacroArgUnclosed,
                        self.current_span(start),
                    )));
                }
            }
        }

        let span = self.current_span(start);
        let string_id = self.symbols.strings().intern(&content);

        Some(Ok(self.token_without_trivia(
            TokenKind::MacroArg(string_id),
            span,
        )))
    }

    fn lex_bang(&mut self) -> Result<Token, LexError> {
        let start = self.stream.pos();
        self.stream.next_char();

        match self.stream.peek_char() {
            Some('=') => {
                self.stream.next_char();
                // !=
                Ok(self.token_without_trivia(
                    TokenKind::OpNeq,
                    self.current_span(start),
                ))
            }
            Some('~') => {
                self.stream.next_char();
                // !~
                Ok(self.token_without_trivia(
                    TokenKind::OpNeq,
                    self.current_span(start),
                ))
            }
            _ => Ok(self.token_without_trivia(
                TokenKind::OpLogicalNot,
                self.current_span(start),
            )),
        }
    }

    fn lex_caret(&mut self) -> Result<Token, LexError> {
        let start = self.stream.pos();
        self.stream.next_char();

        match self.stream.peek_char() {
            Some('^') => {
                self.stream.next_char();
                // ^^
                Err(LexError::new(
                    LexErrorKind::InvalidOperator {
                        operator: "^^".to_string(),
                    },
                    self.current_span(start),
                ))
            }
            Some('=') => {
                self.stream.next_char();
                // ^=
                Ok(self.token_without_trivia(
                    TokenKind::OpXorAssign,
                    self.current_span(start),
                ))
            }
            _ => Ok(self.token_without_trivia(
                TokenKind::OpBitXor,
                self.current_span(start),
            )),
        }
    }

    fn lex_tilde(&mut self) -> Result<Token, LexError> {
        let start = self.stream.pos();
        self.stream.next_char();

        // ~ 只有按位取反，没有组合运算符
        Ok(self.token_without_trivia(
            TokenKind::OpBitNot,
            self.current_span(start),
        ))
    }

    fn lex_percent(&mut self) -> Result<Token, LexError> {
        let start = self.stream.pos();
        self.stream.next_char();

        match self.stream.peek_char() {
            Some('=') => {
                self.stream.next_char();
                // %=
                Ok(self.token_without_trivia(
                    TokenKind::OpPercentAssign,
                    self.current_span(start),
                ))
            }
            _ => Ok(self.token_without_trivia(
                TokenKind::OpPercent,
                self.current_span(start),
            )),
        }
    }

    // ========================================================================
    // Token 缓冲区
    // ========================================================================

    pub fn push_token(&mut self, token: Token) {
        self.token_buffer.push(token);
    }

    pub fn push_tokens(&mut self, tokens: Vec<Token>) {
        self.token_buffer.extend(tokens);
    }

    // ========================================================================
    // 错误访问
    // ========================================================================

    pub fn errors(&self) -> &LexErrorCollector {
        &self.errors
    }

    pub fn into_errors(self) -> LexErrorCollector {
        self.errors
    }

    pub fn take_errors(&mut self) -> LexErrorCollector {
        std::mem::take(&mut self.errors)
    }
}

// ============================================================================
// Token 扩展
// ============================================================================

impl Token {
    pub fn eof(file_id: FileId) -> Self {
        Token::new(
            TokenKind::Eof,
            Span::new(file_id, 0, 0),
        )
    }

    pub fn with_trivia(
        self,
        leading: Vec<Trivia>,
        trailing: Vec<Trivia>,
    ) -> Self {
        Token { leading_trivia: leading, trailing_trivia: trailing, ..self }
    }
}
