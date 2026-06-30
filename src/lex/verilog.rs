//! Verilog 词法分析器 (IEEE 1364)

use crate::base::{FileId, Diagnostics, Span};
use crate::lex::token::{Token, TokenKind, NumberKind, Logic};
use crate::lex::preprocessor::Preprocessor;
use std::collections::VecDeque;

const MAX_EXPANSION_DEPTH: usize = 1024;

/// 词法分析器配置
#[derive(Debug, Clone)]
pub struct LexerConfig {
    pub system_verilog: bool,
    pub preprocess: bool,
    pub max_include_depth: usize,
}

impl Default for LexerConfig {
    fn default() -> Self {
        Self {
            system_verilog: false,
            preprocess: true,
            max_include_depth: 64,
        }
    }
}

/// 词法分析器
pub struct VerilogLexer<'a> {
    // ===== 输入流 =====
    chars: Vec<char>,           // 所有输入拼接成的连续字符数组
    pos: usize,                 // 当前读取位置（字符索引）
    file_id: FileId,
    line: usize,
    col: usize,
    // ===== 片段信息（用于位置映射） =====
    fragments: Vec<Fragment>,
    current_fragment_idx: usize,
    // Lexer 管理展开栈
    expansion_stack: Vec<String>,
    // ===== 预处理器 =====
    preprocessor: Option<&'a mut Preprocessor<'a>>,
    // ===== Token 缓冲 =====
    token_buffer: VecDeque<Token>,
    // ===== 诊断 =====
    diagnostics: &'a mut Diagnostics,
    // ===== 配置 =====
    config: LexerConfig,
}

/// 输入片段信息
#[derive(Debug, Clone)]
pub struct Fragment {
    pub file_id: FileId,
    pub start: usize,           // 在 chars 中的起始位置
    pub end: usize,             // 在 chars 中的结束位置
    pub line_offset: usize,     // 片段开始时的行号偏移
}

impl<'a> VerilogLexer<'a> {
    pub fn new(
        file_id: FileId,
        source: String,
        diagnostics: &'a mut Diagnostics,
        config: LexerConfig,
        preprocessor: Option<&'a mut Preprocessor<'a>>,
    ) -> Self {
        let chars: Vec<char> = source.chars().collect();
        let len = chars.len();

        let fragment = Fragment {
            file_id,
            start: 0,
            end: len,
            line_offset: 0,
        };

        Self {
            chars,
            pos: 0,
            file_id,
            line: 1,
            col: 1,
            fragments: vec![fragment],
            current_fragment_idx: 0,
            expansion_stack: Vec::new(),
            preprocessor,
            token_buffer: VecDeque::new(),
            diagnostics,
            config,
        }
    }

    // ==================== 输入流操作 ====================

    /// 查看第 n 个字符（不消耗）
    #[inline]
    pub fn peek_char(&self, offset: usize) -> Option<char> {
        let idx = self.pos + offset;
        if idx < self.chars.len() {
            Some(self.chars[idx])
        } else {
            None
        }
    }

    /// 消耗并返回当前字符
    #[inline]
    pub fn consume_char(&mut self) -> Option<char> {
        if self.pos < self.chars.len() {
            let ch = self.chars[self.pos];
            self.pos += 1;
            if ch == '\n' {
                self.line += 1;
                self.col = 1;
            } else {
                self.col += 1;
            }
            Some(ch)
        } else {
            None
        }
    }

    /// 在当前位置插入内容（宏展开）
    pub fn insert_at_current_pos(&mut self, text: &str) {
        eprintln!("[DEBUG] insert_at_current_pos: pos={}, text='{}'", self.pos, text);
        let insert_chars: Vec<char> = text.chars().collect();
        let insert_len = insert_chars.len();
        if insert_len == 0 {
            return;
        }
        // 在 pos 位置插入
        self.chars.splice(self.pos..self.pos, insert_chars);

        // 更新当前片段
        if let Some(frag) = self.fragments.get_mut(self.current_fragment_idx) {
            frag.end += insert_len;
        }

        // 更新后续所有片段的偏移量
        for frag in self.fragments.iter_mut().skip(self.current_fragment_idx + 1) {
            frag.start += insert_len;
            frag.end += insert_len;
        }

        eprintln!("[DEBUG] after insert: chars[{}..] = '{}'", self.pos,
                  self.chars[self.pos..].iter().collect::<String>());
        // pos 不变（指向插入内容的第一个字符）
    }

    /// 获取当前位置的片段信息
    pub fn current_fragment(&self) -> Option<&Fragment> {
        self.fragments.get(self.current_fragment_idx)
    }

    // ==================== Token 生成 ====================

    pub fn next_token(&mut self) -> Token {
        eprintln!("[DEBUG] next_token called, pos={}", self.pos);
        // 1. 先从 Token 缓冲取
        if let Some(token) = self.token_buffer.pop_front() {
            return token;
        }

        // 2. 跳过空白和注释
        self.skip_whitespace();

        // 3. 检查是否结束
        if self.peek_char(0).is_none() {
            return self.eof_token();
        }

        // 4. 词法分析
        let token = self.lex_token();

        // 5. 检查是否是宏名
        if let TokenKind::Identifier(name) = &token.kind {
            // 先检查是否是宏（不可变借用）
            let is_macro = if let Some(pp) = &self.preprocessor {
                let result = pp.is_macro(name);
                eprintln!("[DEBUG] is_macro('{}') = {}", name, result);
                result
            } else {
                false
            };

            if is_macro {
                eprintln!("[DEBUG] Macro detected: {}", name);
                // 检查是否有参数（不可变借用）
                let has_args = self.peek_char(0) == Some('(');
                let args = if has_args {
                    self.parse_macro_args()
                } else {
                    Vec::new()
                };

                // 可变借用 self
                if let Some(pp) = &mut self.preprocessor {
                    // 检查循环展开
                    if self.expansion_stack.contains(name) {
                        self.diagnostics.error(
                            format!("Macro recursion detected: {}", name),
                            Some(token.span),
                        );
                        self.expansion_stack.clear();
                        return token;
                    }

                    if self.expansion_stack.len() >= MAX_EXPANSION_DEPTH {
                        self.diagnostics.error(
                            format!("Macro expansion depth exceeded: {}", name),
                            Some(token.span),
                        );
                        self.expansion_stack.clear();
                        return token;
                    }

                    self.expansion_stack.push(name.clone());

                    match pp.expand_macro(name, args, token.span, self.diagnostics) {
                        Ok(expanded_text) => {
                            eprintln!("[DEBUG] Expanded '{}' -> '{}', inserting at pos={}", name, expanded_text, self.pos);
                            self.insert_at_current_pos(expanded_text.as_ref());
                            eprintln!("[DEBUG] After insert, pos={}", self.pos);
                            eprintln!("[DEBUG] Next char after insert: '{}'", self.peek_char(0).unwrap_or('\0'));
                            let result = self.next_token();
                            self.expansion_stack.pop();
                            return result;
                        }
                        Err(e) => {
                            self.expansion_stack.pop();
                            self.diagnostics.error(
                                format!("Macro expansion failed: {}", e),
                                Some(token.span),
                            );
                            return token;
                        }
                    }
                }
            }
        }

        token
    }

    /// 解析宏调用参数
    fn parse_macro_args(&mut self) -> Vec<String> {
        eprintln!("[DEBUG] parse_macro_args: entering, pos={}", self.pos);
        let mut args = Vec::new();
        let mut current_arg = String::new();
        let mut paren_depth = 0;

        // 消费 '('
        self.consume_char();

        while let Some(ch) = self.peek_char(0) {
            eprintln!("[DEBUG] parse_macro_args: pos={}, char='{}'", self.pos, ch);
            match ch {
                '(' => {
                    paren_depth += 1;
                    current_arg.push(ch);
                    self.consume_char();
                }
                ')' => {
                    if paren_depth == 0 {
                        // 结束
                        self.consume_char();
                        if !current_arg.is_empty() {
                            args.push(current_arg.trim().to_string());
                        }
                        break;
                    } else {
                        paren_depth -= 1;
                        current_arg.push(ch);
                        self.consume_char();
                    }
                }
                ',' => {
                    if paren_depth == 0 {
                        // 参数分隔
                        self.consume_char();
                        if !current_arg.is_empty() {
                            args.push(current_arg.trim().to_string());
                        }
                        current_arg = String::new();
                    } else {
                        current_arg.push(ch);
                        self.consume_char();
                    }
                }
                _ => {
                    current_arg.push(ch);
                    self.consume_char();
                }
            }
        }

        eprintln!("[DEBUG] parse_macro_args: exiting, args={:?}", args);
        args
    }

    // ==================== 空白和注释跳过 ====================

    fn skip_whitespace(&mut self) {
        while let Some(ch) = self.peek_char(0) {
            match ch {
                ' ' | '\t' | '\r' => {
                    self.consume_char();
                }
                '\n' => {
                    self.consume_char();
                    // line/col 已在 consume_char 中更新
                }
                '/' => {
                    if self.peek_char(1) == Some('/') {
                        self.skip_line_comment();
                    } else if self.peek_char(1) == Some('*') {
                        self.skip_block_comment();
                    } else {
                        return;
                    }
                }
                _ => return,
            }
        }
    }

    fn skip_line_comment(&mut self) {
        // 消耗 '//'
        self.consume_char();
        self.consume_char();

        while let Some(ch) = self.peek_char(0) {
            if ch == '\n' {
                break;
            }
            self.consume_char();
        }
    }

    fn skip_block_comment(&mut self) {
        // 消耗 '/*'
        self.consume_char();
        self.consume_char();

        let mut depth = 1;

        while depth > 0 {
            if let Some(ch) = self.peek_char(0) {
                if ch == '*' && self.peek_char(1) == Some('/') {
                    self.consume_char();
                    self.consume_char();
                    depth -= 1;
                } else if ch == '/' && self.peek_char(1) == Some('*') {
                    self.consume_char();
                    self.consume_char();
                    depth += 1;
                } else {
                    self.consume_char();
                }
            } else {
                // 未闭合的块注释
                self.diagnostics.error(
                    "Unclosed block comment",
                    None,
                );
                break;
            }
        }
    }

    // ==================== 具体词法 ====================

    fn lex_token(&mut self) -> Token {
        eprintln!("[DEBUG] lex_token called, pos={}, peek={:?}", self.pos, self.peek_char(0));
        let ch = match self.peek_char(0) {
            Some(c) => c,
            None => return self.eof_token(),
        };

        match ch {
            'a'..='z' | 'A'..='Z' | '_' => self.lex_identifier_or_keyword(),
            '0'..='9' => self.lex_number(),
            '"' => self.lex_string(),
            '\\' => self.lex_escaped_identifier(),
            _ => self.lex_symbol(),
        }
    }

    // ==================== 标识符和关键字 ====================

    fn lex_identifier_or_keyword(&mut self) -> Token {
        let start = self.pos;

        while self.pos < self.chars.len() {
            let ch = self.current_char();
            if ch.is_ascii_alphanumeric() || ch == '_' || ch == '$' {
                self.pos += 1;
                self.col += 1;
            } else {
                break;
            }
        }

        let text: String = self.chars[start..self.pos].iter().collect();
        let span = self.make_span(start, self.pos);
        let kind = self.identify_keyword(&text);
        eprintln!("[DEBUG] lex_identifier: '{}' at pos={}", text, start);
        Token::new(kind, span, text)
    }

    fn identify_keyword(&self, text: &str) -> TokenKind {
        // Verilog 关键字
        match text {
            "module" => TokenKind::Module,
            "endmodule" => TokenKind::Endmodule,
            "always" => TokenKind::Always,
            "assign" => TokenKind::AssignKeyword,
            "begin" => TokenKind::Begin,
            "end" => TokenKind::End,
            "if" => TokenKind::If,
            "else" => TokenKind::Else,
            "case" => TokenKind::Case,
            "casex" => TokenKind::Casex,
            "casez" => TokenKind::Casez,
            "endcase" => TokenKind::Endcase,
            "default" => TokenKind::Default,
            "for" => TokenKind::For,
            "while" => TokenKind::While,
            "function" => TokenKind::Function,
            "endfunction" => TokenKind::Endfunction,
            "task" => TokenKind::Task,
            "endtask" => TokenKind::Endtask,
            "input" => TokenKind::Input,
            "output" => TokenKind::Output,
            "inout" => TokenKind::Inout,
            "wire" => TokenKind::Wire,
            "reg" => TokenKind::Reg,
            "integer" => TokenKind::Integer,
            "real" => TokenKind::Real,
            "time" => TokenKind::Time,
            "parameter" => TokenKind::Parameter,
            "localparam" => TokenKind::Localparam,
            "specparam" => TokenKind::Specparam,
            "generate" => TokenKind::Generate,
            "endgenerate" => TokenKind::Endgenerate,
            "specify" => TokenKind::Specify,
            "endspecific" => TokenKind::Endspecific,
            "primitive" => TokenKind::Primitive,
            "endprimitive" => TokenKind::Endprimitive,
            "initial" => TokenKind::Initial,
            "final" => TokenKind::Final,
            "fork" => TokenKind::Fork,
            "join" => TokenKind::Join,
            "forever" => TokenKind::Forever,
            "repeat" => TokenKind::Repeat,
            "wait" => TokenKind::Wait,
            "return" => TokenKind::Return,
            "break" => TokenKind::Break,
            "continue" => TokenKind::Continue,
            "disable" => TokenKind::Disable,
            "deassign" => TokenKind::Deassign,
            "force" => TokenKind::Force,
            "release" => TokenKind::Release,
            "tri" => TokenKind::Tri,
            "tri0" => TokenKind::Tri0,
            "tri1" => TokenKind::Tri1,
            "triand" => TokenKind::Triand,
            "trior" => TokenKind::Trior,
            "trireg" => TokenKind::Trireg,
            "realtime" => TokenKind::Realtime,
            "event" => TokenKind::Event,
            "supply0" => TokenKind::Supply0,
            "supply1" => TokenKind::Supply1,
            "defparam" => TokenKind::Defparam,
            "signed" => TokenKind::Signed,
            "unsigned" => TokenKind::Unsigned,
            "scalar" => TokenKind::Scalar,
            "vectored" => TokenKind::Vectored,
            "weak0" => TokenKind::Weak0,
            "weak1" => TokenKind::Weak1,
            "highz0" => TokenKind::Highz0,
            "highz1" => TokenKind::Highz1,
            "large" => TokenKind::Large,
            "medium" => TokenKind::Medium,
            "small" => TokenKind::Small,
            "pull0" => TokenKind::Pull0,
            "pull1" => TokenKind::Pull1,
            "and" => TokenKind::PrimitiveAnd,
            "nand" => TokenKind::Nand,
            "or" => TokenKind::PrimitiveOr,
            "nor" => TokenKind::Nor,
            "xor" => TokenKind::PrimitiveXor,
            "xnor" => TokenKind::PrimitiveXnor,
            "not" => TokenKind::PrimitiveNot,
            "buf" => TokenKind::Buf,
            "bufif0" => TokenKind::Bufif0,
            "bufif1" => TokenKind::Bufif1,
            "notif0" => TokenKind::Notif0,
            "notif1" => TokenKind::Notif1,
            "pullup" => TokenKind::Pullup,
            "pulldown" => TokenKind::Pulldown,

            // SystemVerilog 关键字
            _ if self.config.system_verilog => match text {
                // 类/包/接口
                "class" => TokenKind::Class,
                "endclass" => TokenKind::Endclass,
                "interface" => TokenKind::Interface,
                "endinterface" => TokenKind::Endinterface,
                "package" => TokenKind::Package,
                "endpackage" => TokenKind::Endpackage,
                "import" => TokenKind::Import,
                "export" => TokenKind::Export,
                // 数据类型
                "logic" => TokenKind::Logic,
                "bit" => TokenKind::Bit,
                "byte" => TokenKind::Byte,
                "int" => TokenKind::Int,
                "longint" => TokenKind::LongInt,
                "shortint" => TokenKind::ShortInt,
                "struct" => TokenKind::Struct,
                "union" => TokenKind::Union,
                "enum" => TokenKind::Enum,
                "typedef" => TokenKind::Typedef,
                "const" => TokenKind::Const,
                "let" => TokenKind::Let,
                // 过程块
                "always_comb" => TokenKind::AlwaysComb,
                "always_latch" => TokenKind::AlwaysLatch,
                "always_ff" => TokenKind::AlwaysFf,
                // 循环/控制
                "do" => TokenKind::Do,
                "foreach" => TokenKind::Foreach,
                "inside" => TokenKind::Inside,
                "matches" => TokenKind::Matches,
                "unique" => TokenKind::Unique,
                "unique0" => TokenKind::Unique0,
                "priority" => TokenKind::Priority,
                // 随机化
                "rand" => TokenKind::Rand,
                "randc" => TokenKind::Randc,
                "constraint" => TokenKind::Constraint,
                "randomize" => TokenKind::Randomize,
                "prerandomize" => TokenKind::PreRandomize,
                "postrandomize" => TokenKind::PostRandomize,
                // 面向对象
                "super" => TokenKind::Super,
                "this" => TokenKind::This,
                "void" => TokenKind::Void,
                "null" => TokenKind::Null,
                "new" => TokenKind::New,
                "ref" => TokenKind::Ref,
                "static" => TokenKind::Static,
                "automatic" => TokenKind::Automatic,
                "local" => TokenKind::Local,
                "protected" => TokenKind::Protected,
                "virtual" => TokenKind::Virtual,
                "abstract" => TokenKind::Abstract,
                "extends" => TokenKind::Extends,
                "implements" => TokenKind::Implements,
                "interface_class" => TokenKind::InterfaceClass,
                "type" => TokenKind::Type,
                "is" => TokenKind::Is,
                // 覆盖率
                "cover" => TokenKind::Cover,
                "covergroup" => TokenKind::Covergroup,
                "endgroup" => TokenKind::Endgroup,
                "coverpoint" => TokenKind::Coverpoint,
                "cross" => TokenKind::Cross,
                "bins" => TokenKind::Bins,
                "illegals" => TokenKind::Illegals,
                "iff" => TokenKind::Iff,
                "with" => TokenKind::With,
                "sample" => TokenKind::Sample,
                // 断言
                "sequence" => TokenKind::Sequence,
                "property" => TokenKind::Property,
                "assert" => TokenKind::Assert,
                "assume" => TokenKind::Assume,
                "expect" => TokenKind::Expect,
                "eventually" => TokenKind::Eventually,
                "until" => TokenKind::Until,
                "s_until" => TokenKind::SUntil,
                "s_eventually" => TokenKind::SEventually,
                "throughout" => TokenKind::Throughout,
                "within" => TokenKind::Within,
                "accept_on" => TokenKind::AcceptOn,
                "reject_on" => TokenKind::RejectOn,
                "sync_accept_on" => TokenKind::SyncAcceptOn,
                "sync_reject_on" => TokenKind::SyncRejectOn,
                // Checker
                "checker" => TokenKind::Checker,
                "endchecker" => TokenKind::EndChecker,
                // Clocking
                "global_clocking" => TokenKind::GlobalClocking,
                "clocking" => TokenKind::Clocking,
                "endclocking" => TokenKind::EndClocking,
                "default_clocking" => TokenKind::DefaultClocking,
                "input_skew" => TokenKind::InputSkew,
                "output_skew" => TokenKind::OutputSkew,
                // 配置
                "cell" => TokenKind::Cell,
                "config" => TokenKind::Config,
                "design" => TokenKind::Design,
                "instance" => TokenKind::Instance,
                "liblist" => TokenKind::Liblist,
                "incdir" => TokenKind::Incdir,
                "library" => TokenKind::Library,
                "use" => TokenKind::Use,
                "endconfig" => TokenKind::Endconfig,

                _ => TokenKind::Identifier(text.to_string()),
            },
            _ => TokenKind::Identifier(text.to_string()),
        }
    }

    // ==================== 数字 ====================

    fn lex_number(&mut self) -> Token {
        let start = self.pos;

        // 检查是否是带基数的数字: 8'hFF
        if self.peek(1) == Some('\'') {
            return self.lex_based_number();
        }

        // 普通数字或实数
        while self.pos < self.chars.len() {
            let ch = self.current_char();
            if ch.is_ascii_digit() || ch == '.' || ch == 'e' || ch == 'E' {
                self.pos += 1;
                self.col += 1;
            } else {
                break;
            }
        }

        let text: String = self.chars[start..self.pos].iter().collect();
        let span = self.make_span(start, self.pos);

        let kind = if text.contains('.') || text.contains('e') || text.contains('E') {
            NumberKind::Real(text.clone())
        } else {
            NumberKind::Decimal(text.clone())
        };

        Token::new(TokenKind::Number(kind), span, text)
    }

    fn lex_based_number(&mut self) -> Token {
        let start = self.pos;

        // 读取宽度
        let mut width = String::new();
        while self.pos < self.chars.len() {
            let ch = self.current_char();
            if ch.is_ascii_digit() {
                width.push(ch);
                self.pos += 1;
                self.col += 1;
            } else {
                break;
            }
        }

        // 跳过 '
        if self.pos < self.chars.len() && self.current_char() == '\'' {
            self.pos += 1;
            self.col += 1;
        } else {
            return self.error_token("Expected ' in based number");
        }

        // 读取基数
        let base = if self.pos < self.chars.len() {
            let ch = self.current_char();
            self.pos += 1;
            self.col += 1;
            ch
        } else {
            return self.error_token("Expected base in based number");
        };

        // 读取数字
        let digits_start = self.pos;
        let valid_chars = match base {
            'b' | 'B' => "01xXzZ_",
            'o' | 'O' => "01234567xXzZ_",
            'd' | 'D' => "0123456789xXzZ_",
            'h' | 'H' => "0123456789abcdefABCDEFxXzZ_",
            _ => "",
        };

        while self.pos < self.chars.len() {
            let ch = self.current_char();
            if valid_chars.contains(ch) {
                self.pos += 1;
                self.col += 1;
            } else {
                break;
            }
        }

        let digits: String = self.chars[digits_start..self.pos].iter().collect();
        let text: String = self.chars[start..self.pos].iter().collect();
        let span = self.make_span(start, self.pos);

        let kind = match base {
            'b' | 'B' => NumberKind::Binary(digits),
            'o' | 'O' => NumberKind::Octal(digits),
            'd' | 'D' => NumberKind::Decimal(digits),
            'h' | 'H' => NumberKind::Hex(digits),
            _ => NumberKind::Unknown,
        };

        Token::new(TokenKind::Number(kind), span, text)
    }

    // ==================== 字符串 ====================

    fn lex_string(&mut self) -> Token {
        let start = self.pos;
        self.pos += 1; // 跳过 "

        let mut s = String::new();

        while self.pos < self.chars.len() {
            let ch = self.current_char();
            if ch == '"' {
                self.pos += 1;
                self.col += 1;
                let span = self.make_span(start, self.pos);
                let text = s.clone();
                return Token::new(TokenKind::String(s), span, text);
            } else if ch == '\\' {
                self.pos += 1;
                self.col += 1;
                if self.pos < self.chars.len() {
                    let escaped = self.current_char();
                    s.push(match escaped {
                        'n' => '\n',
                        't' => '\t',
                        '\\' => '\\',
                        '"' => '"',
                        _ => escaped,
                    });
                    self.pos += 1;
                    self.col += 1;
                }
            } else {
                s.push(ch);
                self.pos += 1;
                self.col += 1;
            }
        }

        let span = self.make_span(start, self.pos);
        self.diagnostics.error("Unclosed string literal", Some(span));
        Token::error(span, "Unclosed string literal")
    }

    // ==================== 转义标识符 ====================

    fn lex_escaped_identifier(&mut self) -> Token {
        let start = self.pos;
        self.pos += 1; // 跳过 \

        let mut s = String::new();
        while self.pos < self.chars.len() {
            let ch = self.current_char();
            if ch.is_whitespace() {
                break;
            }
            s.push(ch);
            self.pos += 1;
            self.col += 1;
        }

        let span = self.make_span(start, self.pos);
        let text = s.clone();
        Token::new(TokenKind::EscapedIdentifier(s), span, text)
    }

    // ==================== 符号 ====================

    fn lex_symbol(&mut self) -> Token {
        let start = self.pos;
        let ch = self.current_char();

        // 特殊处理单引号填充字面量: '0, '1, 'x, 'z
        if ch == '\'' {
            self.pos += 1;
            self.col += 1;
            if self.pos < self.chars.len() {
                let next = self.current_char();
                if let Some(logic) = Logic::from_char(next) {
                    self.pos += 1;
                    self.col += 1;
                    let span = self.make_span(start, self.pos);
                    let text = format!("'{}", logic.as_char());
                    return Token::new(TokenKind::LogicValue(logic), span, text);
                }
            }
            let span = self.make_span(start, self.pos);
            return Token::error(span, "Invalid fill literal");
        }

        // 多字符符号检查 - 使用 peek(1) 检查下一个字符，不移动 pos
        let kind = match ch {
            '#' => {
                if self.peek(1) == Some('#') {
                    self.pos += 2;
                    self.col += 2;
                    TokenKind::DoubleHash   // ##
                } else {
                    self.pos += 1;
                    self.col += 1;
                    TokenKind::Hash         // #
                }
            }
            '\'' => {
                self.pos += 1;
                self.col += 1;
                if self.pos < self.chars.len() {
                    let next = self.current_char();
                    if let Some(logic) = Logic::from_char(next) {
                        self.pos += 1;
                        self.col += 1;
                        let span = self.make_span(start, self.pos);
                        let text = format!("'{}", logic.as_char());
                        return Token::new(TokenKind::LogicValue(logic), span, text);
                    }
                }
                let span = self.make_span(start, self.pos);
                self.diagnostics.error(
                    "Invalid fill literal".to_string(),
                    Some(span),
                );
                return Token::error(span, "Invalid fill literal");
            }
            '=' => {
                if self.peek(1) == Some('=') {
                    self.pos += 2;          // 现在 pos 指向第二个 '=' 之后
                    self.col += 2;
                    if self.peek(0) == Some('=') {  // 检查当前位置之后的一个字符
                        self.pos += 1;
                        self.col += 1;
                        TokenKind::EqCase  // ===
                    } else if self.peek(0) == Some('?') {  // 检查 ==?
                        self.pos += 1;
                        self.col += 1;
                        TokenKind::EqWild  // ==?
                    } else {
                        TokenKind::Eq      // ==
                    }
                } else {
                    self.pos += 1;
                    self.col += 1;
                    TokenKind::AssignOp   // =
                }
            }
            '!' => {
                if self.peek(1) == Some('=') {
                    self.pos += 2;
                    self.col += 2;
                    if self.peek(0) == Some('=') {
                        self.pos += 1;
                        self.col += 1;
                        TokenKind::NeqCase  // !==
                    } else if self.peek(0) == Some('?') {
                        self.pos += 1;
                        self.col += 1;
                        TokenKind::NeqWild  // !=?
                    } else {
                        TokenKind::Neq      // !=
                    }
                } else {
                    self.pos += 1;
                    self.col += 1;
                    TokenKind::OpNot       // !
                }
            }
            '<' => {
                if self.peek(1) == Some('=') {
                    self.pos += 2;
                    self.col += 2;
                    TokenKind::Le           // <=
                } else if self.peek(1) == Some('<') {
                    self.pos += 2;
                    self.col += 2;
                    if self.peek(0) == Some('=') {
                        self.pos += 1;
                        self.col += 1;
                        TokenKind::LShiftEq  // <<=
                    } else {
                        TokenKind::LShift    // <<
                    }
                } else if self.peek(1) == Some('-') {
                    self.pos += 2;
                    self.col += 2;
                    TokenKind::ArrowEq       // <-
                } else {
                    self.pos += 1;
                    self.col += 1;
                    TokenKind::Lt            // <
                }
            }
            '>' => {
                if self.peek(1) == Some('=') {
                    self.pos += 2;
                    self.col += 2;
                    TokenKind::Ge            // >=
                } else if self.peek(1) == Some('>') {
                    self.pos += 2;
                    self.col += 2;
                    if self.peek(0) == Some('>') {
                        self.pos += 1;
                        self.col += 1;
                        if self.peek(0) == Some('=') {
                            self.pos += 1;
                            self.col += 1;
                            TokenKind::ARShiftEq  // >>>=
                        } else {
                            TokenKind::ARShift    // >>>
                        }
                    } else if self.peek(0) == Some('=') {
                        self.pos += 1;
                        self.col += 1;
                        TokenKind::RShiftEq  // >>=
                    } else {
                        TokenKind::RShift    // >>
                    }
                } else {
                    self.pos += 1;
                    self.col += 1;
                    TokenKind::Gt            // >
                }
            }
            '&' => {
                if self.peek(1) == Some('&') {
                    self.pos += 2;
                    self.col += 2;
                    TokenKind::AndAnd        // &&
                } else if self.peek(1) == Some('=') {
                    self.pos += 2;
                    self.col += 2;
                    TokenKind::AndEq         // &=
                } else {
                    self.pos += 1;
                    self.col += 1;
                    TokenKind::OpAnd         // &
                }
            }
            '|' => {
                if self.peek(1) == Some('|') {
                    self.pos += 2;
                    self.col += 2;
                    TokenKind::OrOr          // ||
                } else if self.peek(1) == Some('=') {
                    self.pos += 2;
                    self.col += 2;
                    TokenKind::OrEq          // |=
                } else {
                    self.pos += 1;
                    self.col += 1;
                    TokenKind::OpOr          // |
                }
            }
            '^' => {
                if self.peek(1) == Some('=') {
                    self.pos += 2;
                    self.col += 2;
                    TokenKind::XorEq         // ^=
                } else if self.peek(1) == Some('~') {
                    self.pos += 2;
                    self.col += 2;
                    TokenKind::OpNotXnor     // ^~
                } else {
                    self.pos += 1;
                    self.col += 1;
                    TokenKind::OpXor         // ^
                }
            }
            '~' => {
                if self.peek(1) == Some('^') {
                    self.pos += 2;
                    self.col += 2;
                    TokenKind::OpXnor        // ~^
                } else {
                    self.pos += 1;
                    self.col += 1;
                    TokenKind::OpNeg         // ~
                }
            }
            '+' => {
                if self.peek(1) == Some('+') {
                    self.pos += 2;
                    self.col += 2;
                    TokenKind::Inc           // ++
                } else if self.peek(1) == Some('=') {
                    self.pos += 2;
                    self.col += 2;
                    TokenKind::PlusEq        // +=
                } else {
                    self.pos += 1;
                    self.col += 1;
                    TokenKind::Plus          // +
                }
            }
            '-' => {
                if self.peek(1) == Some('-') {
                    self.pos += 2;
                    self.col += 2;
                    TokenKind::Dec           // --
                } else if self.peek(1) == Some('=') {
                    self.pos += 2;
                    self.col += 2;
                    TokenKind::MinusEq       // -=
                } else if self.peek(1) == Some('>') {
                    self.pos += 2;
                    self.col += 2;
                    TokenKind::Arrow         // ->
                } else {
                    self.pos += 1;
                    self.col += 1;
                    TokenKind::Minus         // -
                }
            }
            '*' => {
                if self.peek(1) == Some('*') {
                    self.pos += 2;
                    self.col += 2;
                    TokenKind::DoubleStar    // **
                } else if self.peek(1) == Some('=') {
                    self.pos += 2;
                    self.col += 2;
                    TokenKind::StarEq        // *=
                } else {
                    self.pos += 1;
                    self.col += 1;
                    TokenKind::Star          // *
                }
            }
            '/' => {
                if self.peek(1) == Some('=') {
                    self.pos += 2;
                    self.col += 2;
                    TokenKind::SlashEq       // /=
                } else {
                    self.pos += 1;
                    self.col += 1;
                    TokenKind::Slash         // /
                }
            }
            '%' => {
                if self.peek(1) == Some('=') {
                    self.pos += 2;
                    self.col += 2;
                    TokenKind::ModEq         // %=
                } else {
                    self.pos += 1;
                    self.col += 1;
                    TokenKind::Mod           // %
                }
            }
            ':' => {
                if self.peek(1) == Some(':') {  // 用 peek(1) 检查下一个字符
                    self.pos += 2;
                    self.col += 2;
                    TokenKind::DoubleColon   // ::
                } else {
                    self.pos += 1;
                    self.col += 1;
                    TokenKind::Colon         // :
                }
            }
            ';' => { self.pos += 1; self.col += 1; TokenKind::Semicolon }
            ',' => { self.pos += 1; self.col += 1; TokenKind::Comma }
            '.' => { self.pos += 1; self.col += 1; TokenKind::Dot }
            '@' => { self.pos += 1; self.col += 1; TokenKind::At }
            '$' => { self.pos += 1; self.col += 1; TokenKind::Dollar }
            '?' => { self.pos += 1; self.col += 1; TokenKind::Question }
            '(' => { self.pos += 1; self.col += 1; TokenKind::LParen }
            ')' => { self.pos += 1; self.col += 1; TokenKind::RParen }
            '[' => { self.pos += 1; self.col += 1; TokenKind::LBracket }
            ']' => { self.pos += 1; self.col += 1; TokenKind::RBracket }
            '{' => { self.pos += 1; self.col += 1; TokenKind::LBrace }
            '}' => { self.pos += 1; self.col += 1; TokenKind::RBrace }
            _ => {
                self.pos += 1;
                self.col += 1;
                let span = self.make_span(start, self.pos);
                self.diagnostics.error(
                    format!("Unexpected character: '{}'", ch),
                    Some(span),
                );
                return Token::error(span, format!("Unexpected character: {}", ch));
            }
        };

        let span = self.make_span(start, self.pos);
        let text: String = self.chars[start..self.pos].iter().collect();
        Token::new(kind, span, text)
    }

    // ==================== 辅助方法 ====================

    fn current_char(&self) -> char {
        if self.pos < self.chars.len() {
            self.chars[self.pos]
        } else {
            '\0'
        }
    }

    fn peek(&self, offset: usize) -> Option<char> {
        let idx = self.pos + offset;
        if idx < self.chars.len() {
            Some(self.chars[idx])
        } else {
            None
        }
    }

    fn make_span(&self, start: usize, end: usize) -> Span {
        Span::new(self.file_id, start, end)
    }

    fn eof_token(&self) -> Token {
        let span = self.make_span(self.chars.len(), self.chars.len());
        Token::eof(span)
    }

    fn error_token(&self, msg: impl Into<String>) -> Token {
        let span = self.make_span(self.pos, self.pos + 1);
        Token::error(span, msg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::{SourceMap, Diagnostics};


    #[test]
    fn test_lexer_new() {
        let mut diagnostics = Diagnostics::new();
        let mut source_map = SourceMap::new();
        let file_id = source_map.add_file("test.v".to_string(), "module test; endmodule".to_string());

        let lexer = VerilogLexer::new(
            file_id,
            "module test; endmodule".to_string(),
            &mut diagnostics,
            LexerConfig::default(),
            None,
        );

        assert_eq!(lexer.pos, 0);
        assert_eq!(lexer.line, 1);
        assert_eq!(lexer.col, 1);
    }

    #[test]
    fn test_lex_identifier() {
        let mut diagnostics = Diagnostics::new();
        let mut source_map = SourceMap::new();
        let file_id = source_map.add_file("test.v".to_string(), "module".to_string());

        let mut lexer = VerilogLexer::new(
            file_id,
            "module".to_string(),
            &mut diagnostics,
            LexerConfig::default(),
            None,
        );

        let token = lexer.next_token();
        assert!(matches!(token.kind, TokenKind::Module));
    }

    #[test]
    fn test_lex_number() {
        let mut diagnostics = Diagnostics::new();
        let mut source_map = SourceMap::new();
        let file_id = source_map.add_file("test.v".to_string(), "123".to_string());

        let mut lexer = VerilogLexer::new(
            file_id,
            "123".to_string(),
            &mut diagnostics,
            LexerConfig::default(),
            None,
        );

        let token = lexer.next_token();
        assert!(matches!(token.kind, TokenKind::Number(_)));
        if let TokenKind::Number(num) = token.kind {
            assert!(matches!(num, NumberKind::Decimal(_)));
        }
    }

    #[test]
    fn test_lex_based_number() {
        let mut diagnostics = Diagnostics::new();
        let mut source_map = SourceMap::new();
        let file_id = source_map.add_file("test.v".to_string(), "8'hFF".to_string());

        let mut lexer = VerilogLexer::new(
            file_id,
            "8'hFF".to_string(),
            &mut diagnostics,
            LexerConfig::default(),
            None,
        );

        let token = lexer.next_token();
        assert!(matches!(token.kind, TokenKind::Number(_)));
        if let TokenKind::Number(num) = token.kind {
            assert!(matches!(num, NumberKind::Hex(_)));
        }
    }

    #[test]
    fn test_lex_string() {
        let mut diagnostics = Diagnostics::new();
        let mut source_map = SourceMap::new();
        let file_id = source_map.add_file("test.v".to_string(), "\"hello\"".to_string());

        let mut lexer = VerilogLexer::new(
            file_id,
            "\"hello\"".to_string(),
            &mut diagnostics,
            LexerConfig::default(),
            None,
        );

        let token = lexer.next_token();
        assert!(matches!(token.kind, TokenKind::String(_)));
    }

    #[test]
    fn test_lex_symbols() {
        let mut diagnostics = Diagnostics::new();
        let mut source_map = SourceMap::new();
        let file_id = source_map.add_file("test.v".to_string(), "= == === != !== !=?".to_string());

        let mut lexer = VerilogLexer::new(
            file_id,
            "= == === != !== !=?".to_string(),
            &mut diagnostics,
            LexerConfig::default(),
            None,
        );

        let token1 = lexer.next_token();
        let token2 = lexer.next_token();
        let token3 = lexer.next_token();
        let token4 = lexer.next_token();
        let token5 = lexer.next_token();
        let token6 = lexer.next_token();

        assert!(matches!(token1.kind, TokenKind::AssignOp));  // =
        assert!(matches!(token2.kind, TokenKind::Eq));        // ==
        assert!(matches!(token3.kind, TokenKind::EqCase));    // ===
        assert!(matches!(token4.kind, TokenKind::Neq));       // !=
        assert!(matches!(token5.kind, TokenKind::NeqCase));   // !==
        assert!(matches!(token6.kind, TokenKind::NeqWild));   // !=?
    }

    // ==================== SystemVerilog 测试 ====================

    #[test]
    fn test_sv_keywords() {
        let mut diagnostics = Diagnostics::new();
        let mut source_map = SourceMap::new();
        let file_id = source_map.add_file("test.sv".to_string(), "".to_string());

        // SV 关键字列表
        let sv_keywords = vec![
            "class", "endclass", "interface", "endinterface",
            "package", "endpackage", "import", "export",
            "logic", "bit", "byte", "int", "longint", "shortint",
            "struct", "union", "enum", "typedef", "const", "let",
            "always_comb", "always_latch", "always_ff",
            "do", "foreach", "inside", "matches",
            "unique", "unique0", "priority",
            "rand", "randc", "constraint", "randomize",
            "super", "this", "void", "null", "new", "ref",
            "static", "automatic", "local", "protected",
            "virtual", "abstract", "extends", "implements",
            "cover", "covergroup", "coverpoint", "cross",
            "bins", "illegals", "iff", "with", "sample",
            "sequence", "property", "assert", "assume", "expect",
            "eventually", "until", "throughout", "within",
            "checker", "endchecker",
            "clocking", "endclocking", "default_clocking",
            "cell", "config", "design", "instance",
            "library", "use", "endconfig",
        ];

        let mut config = LexerConfig::default();
        config.system_verilog = true;

        for keyword in sv_keywords {
            let mut lexer = VerilogLexer::new(
                file_id,
                keyword.to_string(),
                &mut diagnostics,
                config.clone(),
                None,
            );

            let token = lexer.next_token();
            // 验证 token 是关键字而不是标识符
            assert!(
                token.is_keyword(),
                "Keyword '{}' was not recognized as a keyword",
                keyword
            );
        }
    }

    #[test]
    fn test_sv_keywords_in_verilog_mode() {
        let mut diagnostics = Diagnostics::new();
        let mut source_map = SourceMap::new();
        let file_id = source_map.add_file("test.v".to_string(), "".to_string());

        // 在 Verilog 模式下，SV 关键字应该被识别为普通标识符
        let sv_keywords = vec![
            "class", "logic", "int", "struct", "typedef",
            "always_comb", "cover", "assert", "interface",
        ];

        let config = LexerConfig::default(); // system_verilog = false

        for keyword in sv_keywords {
            let mut lexer = VerilogLexer::new(
                file_id,
                keyword.to_string(),
                &mut diagnostics,
                config.clone(),
                None,
            );

            let token = lexer.next_token();
            assert!(
                matches!(token.kind, TokenKind::Identifier(_)),
                "In Verilog mode, '{}' should be an identifier",
                keyword
            );
        }
    }

    #[test]
    fn test_sv_operators() {
        let mut diagnostics = Diagnostics::new();
        let mut source_map = SourceMap::new();
        let file_id = source_map.add_file("test.sv".to_string(), "".to_string());

        let mut lexer = VerilogLexer::new(
            file_id,
            "++ -- += -= *= /= %= &= |= ^= <<= >>= >>>= :: ** -> <- ==? !=?".to_string(),
            &mut diagnostics,
            LexerConfig::default(),
            None,
        );

        let tokens: Vec<_> = (0..20).map(|_| lexer.next_token()).collect();

        let expected = vec![
            TokenKind::Inc,        // ++
            TokenKind::Dec,        // --
            TokenKind::PlusEq,     // +=
            TokenKind::MinusEq,    // -=
            TokenKind::StarEq,     // *=
            TokenKind::SlashEq,    // /=
            TokenKind::ModEq,      // %=
            TokenKind::AndEq,      // &=
            TokenKind::OrEq,       // |=
            TokenKind::XorEq,      // ^=
            TokenKind::LShiftEq,   // <<=
            TokenKind::RShiftEq,   // >>=
            TokenKind::ARShiftEq,  // >>>=
            TokenKind::DoubleColon,// ::
            TokenKind::DoubleStar, // **
            TokenKind::Arrow,      // ->
            TokenKind::ArrowEq,    // <-
            TokenKind::EqWild,     // ==?
            TokenKind::NeqWild,    // !=?
        ];

        for (i, (token, expected_kind)) in tokens.iter().zip(expected.iter()).enumerate() {
            assert_eq!(
                &token.kind, expected_kind,
                "Token {}: expected {:?}, got {:?}",
                i, expected_kind, token.kind
            );
        }
    }

    #[test]
    fn test_sv_fill_literals() {
        let mut diagnostics = Diagnostics::new();
        let mut source_map = SourceMap::new();
        let file_id = source_map.add_file("test.sv".to_string(), "".to_string());

        // 填充字面量：'0, '1, 'x, 'z
        // 注意：这些在 SV 中表示填充位
        let test_cases = vec![
            ("'0", "0"),
            ("'1", "1"),
            ("'x", "x"),
            ("'z", "z"),
        ];

        for (input, _expected) in test_cases {
            let mut lexer = VerilogLexer::new(
                file_id,
                input.to_string(),
                &mut diagnostics,
                LexerConfig::default(),
                None,
            );

            let token = lexer.next_token();
            // 应该被识别为逻辑值或数字
            // 目前我们的词法分析器会将 '0 识别为数字还是逻辑值取决于实现
            // 这里先简单验证不是错误 token
            assert!(
                !token.is_error(),
                "Fill literal '{}' produced an error",
                input
            );
        }
    }

    #[test]
    fn test_sv_escaped_identifiers() {
        let mut diagnostics = Diagnostics::new();
        let mut source_map = SourceMap::new();
        let file_id = source_map.add_file("test.sv".to_string(), "".to_string());

        let mut lexer = VerilogLexer::new(
            file_id,
            "\\bus[3:0] \\$test \\@signal".to_string(),
            &mut diagnostics,
            LexerConfig::default(),
            None,
        );

        let tokens: Vec<_> = (0..3).map(|_| lexer.next_token()).collect();

        assert!(matches!(&tokens[0].kind, TokenKind::EscapedIdentifier(s) if s == "bus[3:0]"));
        assert!(matches!(&tokens[1].kind, TokenKind::EscapedIdentifier(s) if s == "$test"));
        assert!(matches!(&tokens[2].kind, TokenKind::EscapedIdentifier(s) if s == "@signal"));
    }

    #[test]
    fn test_sv_string_escapes() {
        let mut diagnostics = Diagnostics::new();
        let mut source_map = SourceMap::new();
        let file_id = source_map.add_file("test.sv".to_string(), "".to_string());

        let mut lexer = VerilogLexer::new(
            file_id,
            "\"hello\\nworld\"".to_string(),
            &mut diagnostics,
            LexerConfig::default(),
            None,
        );

        let token = lexer.next_token();
        if let TokenKind::String(s) = &token.kind {
            assert_eq!(s, "hello\nworld");
        } else {
            panic!("Expected string token, got {:?}", token.kind);
        }
    }

    #[test]
    fn test_sv_covergroup_syntax() {
        let mut diagnostics = Diagnostics::new();
        let mut source_map = SourceMap::new();
        let file_id = source_map.add_file("test.sv".to_string(), "".to_string());

        let source = "covergroup cg @(posedge clk); coverpoint a; endgroup";
        let mut lexer = VerilogLexer::new(
            file_id,
            source.to_string(),
            &mut diagnostics,
            LexerConfig { system_verilog: true, ..LexerConfig::default() },
            None,
        );

        let tokens: Vec<_> = (0..8).map(|_| lexer.next_token()).collect();

        assert!(matches!(tokens[0].kind, TokenKind::Covergroup));
        assert!(matches!(tokens[1].kind, TokenKind::Identifier(_))); // cg
        assert!(matches!(tokens[2].kind, TokenKind::At));
        assert!(matches!(tokens[3].kind, TokenKind::LParen));
        assert!(matches!(tokens[4].kind, TokenKind::Identifier(_))); // posedge
        assert!(matches!(tokens[5].kind, TokenKind::Identifier(_))); // clk
        assert!(matches!(tokens[6].kind, TokenKind::RParen));
        assert!(matches!(tokens[7].kind, TokenKind::Semicolon));
        // 继续取更多 token...
    }

    #[test]
    fn test_sv_assertion_syntax() {
        let mut diagnostics = Diagnostics::new();
        let mut source_map = SourceMap::new();
        let file_id = source_map.add_file("test.sv".to_string(), "".to_string());

        let source = "assert property (@(posedge clk) a ##1 b);";
        let mut lexer = VerilogLexer::new(
            file_id,
            source.to_string(),
            &mut diagnostics,
            LexerConfig { system_verilog: true, ..LexerConfig::default() },
            None,
        );

        let tokens: Vec<_> = (0..12).map(|_| lexer.next_token()).collect();

        assert!(matches!(tokens[0].kind, TokenKind::Assert));
        assert!(matches!(tokens[1].kind, TokenKind::Property));
        assert!(matches!(tokens[2].kind, TokenKind::LParen));
        assert!(matches!(tokens[3].kind, TokenKind::At));
        assert!(matches!(tokens[4].kind, TokenKind::LParen));
        assert!(matches!(tokens[5].kind, TokenKind::Identifier(_))); // posedge
        assert!(matches!(tokens[6].kind, TokenKind::Identifier(_))); // clk
        assert!(matches!(tokens[7].kind, TokenKind::RParen));
        assert!(matches!(tokens[8].kind, TokenKind::Identifier(_))); // a
        assert!(matches!(tokens[9].kind, TokenKind::DoubleHash));   // ##
        assert!(matches!(tokens[10].kind, TokenKind::Number(_)));   // 1
        // 后面的 token 还需要继续取...
    }

    #[test]
    fn test_sv_interface_syntax() {
        let mut diagnostics = Diagnostics::new();
        let mut source_map = SourceMap::new();
        let file_id = source_map.add_file("test.sv".to_string(), "".to_string());

        let source = "interface bus_if; logic clk; endinterface";
        let mut lexer = VerilogLexer::new(
            file_id,
            source.to_string(),
            &mut diagnostics,
            LexerConfig { system_verilog: true, ..LexerConfig::default() },
            None,
        );

        let tokens: Vec<_> = (0..6).map(|_| lexer.next_token()).collect();

        assert!(matches!(tokens[0].kind, TokenKind::Interface));
        assert!(matches!(tokens[1].kind, TokenKind::Identifier(_))); // bus_if
        assert!(matches!(tokens[2].kind, TokenKind::Semicolon));
        assert!(matches!(tokens[3].kind, TokenKind::Logic));
        assert!(matches!(tokens[4].kind, TokenKind::Identifier(_))); // clk
        assert!(matches!(tokens[5].kind, TokenKind::Semicolon));
        // 需要更多 token 来匹配 endinterface
    }

    #[test]
    fn test_sv_class_syntax() {
        let mut diagnostics = Diagnostics::new();
        let mut source_map = SourceMap::new();
        let file_id = source_map.add_file("test.sv".to_string(), "".to_string());

        let source = "class my_class; int data; function new(); endfunction endclass";
        let mut lexer = VerilogLexer::new(
            file_id,
            source.to_string(),
            &mut diagnostics,
            LexerConfig { system_verilog: true, ..LexerConfig::default() },
            None,
        );

        let tokens: Vec<_> = (0..11).map(|_| lexer.next_token()).collect();

        assert!(matches!(tokens[0].kind, TokenKind::Class));
        assert!(matches!(tokens[1].kind, TokenKind::Identifier(_))); // my_class
        assert!(matches!(tokens[2].kind, TokenKind::Semicolon));
        assert!(matches!(tokens[3].kind, TokenKind::Int));
        assert!(matches!(tokens[4].kind, TokenKind::Identifier(_))); // data
        assert!(matches!(tokens[5].kind, TokenKind::Semicolon));
        assert!(matches!(tokens[6].kind, TokenKind::Function));
        assert!(matches!(tokens[7].kind, TokenKind::New));
        assert!(matches!(tokens[8].kind, TokenKind::LParen));
        assert!(matches!(tokens[9].kind, TokenKind::RParen));
        // 后面还有 endfunction 和 endclass
    }

    // src/lex/verilog.rs - 在 tests 模块中添加

    #[test]
    fn test_sv_double_hash() {
        let mut diagnostics = Diagnostics::new();
        let mut source_map = SourceMap::new();
        let file_id = source_map.add_file("test.sv".to_string(), "".to_string());

        let mut lexer = VerilogLexer::new(
            file_id,
            "##1 ##2 ##3".to_string(),
            &mut diagnostics,
            LexerConfig::default(),
            None,
        );

        let token1 = lexer.next_token();
        let token2 = lexer.next_token();
        let token3 = lexer.next_token();
        let token4 = lexer.next_token();
        let token5 = lexer.next_token();
        let token6 = lexer.next_token();

        assert!(matches!(token1.kind, TokenKind::DoubleHash));
        assert!(matches!(token2.kind, TokenKind::Number(_)));
        assert!(matches!(token3.kind, TokenKind::DoubleHash));
        assert!(matches!(token4.kind, TokenKind::Number(_)));
        assert!(matches!(token5.kind, TokenKind::DoubleHash));
        assert!(matches!(token6.kind, TokenKind::Number(_)));
    }

    #[test]
    fn test_sv_fill_literals_fixed() {
        let mut diagnostics = Diagnostics::new();
        let mut source_map = SourceMap::new();
        let file_id = source_map.add_file("test.sv".to_string(), "".to_string());

        let test_cases = vec![
            ("'0", Logic::Zero),
            ("'1", Logic::One),
            ("'x", Logic::X),
            ("'z", Logic::Z),
        ];

        for (input, expected_logic) in test_cases {
            let mut lexer = VerilogLexer::new(
                file_id,
                input.to_string(),
                &mut diagnostics,
                LexerConfig::default(),
                None,
            );

            let token = lexer.next_token();
            assert!(!token.is_error(), "Fill literal '{}' should not produce an error", input);
            if let TokenKind::LogicValue(logic) = token.kind {
                assert_eq!(logic, expected_logic, "Expected {:?}, got {:?}", expected_logic, logic);
            } else {
                panic!("Expected LogicValue for '{}', got {:?}", input, token.kind);
            }
        }
    }
}
