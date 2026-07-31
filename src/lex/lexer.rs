//! SystemVerilog 词法分析器
//!
//! 职责：纯词法分析，输入 &str，输出 Token 流
//! 不依赖 Preprocessor

use crate::base::{FileId, Span, SymbolKind, SymbolPool};
use crate::lex::token::{
    IntegerBase, IntegerValue, TimeUnit, TimeValue, Token, TokenKind,
};
use rustc_hash::FxHashMap;

pub struct Lexer {
    keyword_map: FxHashMap<String, TokenKind>,
}

impl Lexer {
    pub fn new() -> Self {
        Lexer { keyword_map: Self::build_keyword_map() }
    }

    // ========================================================================
    // 关键字映射（完整 SV 关键字）
    // ========================================================================

    fn build_keyword_map() -> FxHashMap<String, TokenKind> {
        use TokenKind::*;
        let mut map = FxHashMap::default();

        // ----- 模块/设计 -----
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

        // ----- 数据类型 -----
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

        // ----- 结构化 -----
        map.insert("struct".to_string(), KwStruct);
        map.insert("union".to_string(), KwUnion);
        map.insert("enum".to_string(), KwEnum);
        map.insert("typedef".to_string(), KwTypedef);
        map.insert("packed".to_string(), KwPacked);
        map.insert("unsigned".to_string(), KwUnsigned);
        map.insert("signed".to_string(), KwSigned);
        map.insert("var".to_string(), KwVar);
        map.insert("const".to_string(), KwConst);
        map.insert("genvar".to_string(), TokenKind::KwGenvar);
        map.insert("disable".to_string(), TokenKind::KwDisable);
        map.insert("wait".to_string(), TokenKind::KwWait);
        map.insert("wait_fork".to_string(), TokenKind::KwWaitFork);
        map.insert("wait_order".to_string(), TokenKind::KwWaitOrder);

        // ----- 过程块 -----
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
        map.insert("posedge".to_string(), KwPosedge);
        map.insert("negedge".to_string(), KwNegedge);

        // ----- OOP -----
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
        map.insert("localparam".to_string(), KwLocalparam);
        map.insert("param".to_string(), KwParam);
        map.insert("parameter".to_string(), KwParameter);
        map.insert("assign".to_string(), KwAssign);

        // ----- 模块/端口 -----
        map.insert("input".to_string(), KwInput);
        map.insert("output".to_string(), KwOutput);
        map.insert("inout".to_string(), KwInout);
        map.insert("ref".to_string(), KwRef);
        map.insert("port".to_string(), KwPort);
        map.insert("modport".to_string(), KwModport);
        map.insert("import".to_string(), KwImport);
        map.insert("export".to_string(), KwExport);

        // ----- 函数/任务 -----
        map.insert("function".to_string(), KwFunction);
        map.insert("endfunction".to_string(), KwEndfunction);
        map.insert("task".to_string(), KwTask);
        map.insert("endtask".to_string(), KwEndtask);
        map.insert("automatic".to_string(), KwAutomatic);
        map.insert("pure".to_string(), KwPure);
        map.insert("extern".to_string(), KwExtern);

        // ----- 断言 -----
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

        // ----- 覆盖率 -----
        map.insert("covergroup".to_string(), KwCovergroup);
        map.insert("endgroup".to_string(), KwEndgroup);
        map.insert("coverpoint".to_string(), KwCoverpoint);
        map.insert("bins".to_string(), KwBins);
        map.insert("illegal_bins".to_string(), KwIllegalBins);
        map.insert("ignore_bins".to_string(), KwIgnoreBins);
        map.insert("cross".to_string(), KwCross);
        map.insert("with".to_string(), KwWith);
        map.insert("sample".to_string(), KwSample);

        // ----- 其他 -----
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
        map.insert("clocking".to_string(), KwClocking);
        map.insert("endclocking".to_string(), KwEndclocking);
        map.insert("clock_block".to_string(), KwClocking);
        map.insert("default".to_string(), KwDefault);
        map.insert("endclocktime".to_string(), KwEndclocktime);
        map.insert("timeunit".to_string(), KwTimeUnit);
        map.insert("timeprecision".to_string(), KwTimePrecision);
        map.insert("table".to_string(), KwTable);
        map.insert("udp".to_string(), KwUdp);
        map.insert("distribution".to_string(), KwDistribution);
        map.insert("force".to_string(), KwForce);
        map.insert("release".to_string(), KwRelease);
        map.insert("let".to_string(), KwLet);
        // 这三个关键字只在一个特定上下文里有意义：
        // covergroup 内部的 bins / illegal_bins / ignore_bins 块里。
        // 所以它们本身还是关键字，只是不再作为裸关键字拦截标识
        // 它们在 SV 标准里不是全局关键字，
        // 只在 covergroup 的 bin 声明语法里作为上下文关键字出现。
        // 留在这里注释掉，仅表示逻辑如此。
        // 可能是信号名
        // map.insert("show".to_string(), KwShow);
        // 方法名常用
        // map.insert("set".to_string(), KwSet);
        // 只出现在 coverage 块内部
        // map.insert("type_option".to_string(), KwTypeOption);

        // ----- DPI -----
        // NOTE: 这些DPI相关的关键字，等真正写 DPI 解析时，
        // 在字符串字面量的 match 里处理，不走 identifier 关键字表。
        // 留在这里注释掉，仅表示逻辑如此。
        // map.insert("dpi".to_string(), KwDpi);
        // map.insert("c".to_string(), KwC);
        // map.insert("cpp".to_string(), KwCpp);
        // map.insert("system_c".to_string(), KwSystemC);
        // map.insert("vpi".to_string(), KwVpi);
        // map.insert("tf".to_string(), KwTf);
        // map.insert("context".to_string(), KwContext);

        map
    }

    // ========================================================================
    // 主入口
    // ========================================================================

    pub fn tokenize(
        &mut self,
        text: &str,
        file_id: FileId,
        byte_offset: usize,
        symbols: &mut SymbolPool,
    ) -> Vec<Token> {
        let mut tokens = Vec::new();
        let chars: Vec<char> = text.chars().collect();
        let mut pos = 0;

        while pos < chars.len() {
            while pos < chars.len() && chars[pos].is_whitespace() {
                pos += 1;
            }
            if pos >= chars.len() {
                break;
            }

            let token_start = byte_offset
                + chars[..pos].iter().map(|c| c.len_utf8()).sum::<usize>();
            if let Some((token, consumed)) = self.tokenize_single_token(
                &chars,
                pos,
                file_id,
                token_start,
                symbols,
            ) {
                tokens.push(token);
                pos += consumed;
            } else {
                pos += 1;
            }
        }

        tokens
    }

    pub fn tokenize_single_token(
        &mut self,
        chars: &[char],
        start: usize,
        file_id: FileId,
        byte_offset: usize,
        symbols: &mut SymbolPool,
    ) -> Option<(Token, usize)> {
        if start >= chars.len() {
            return None;
        }

        let ch = chars[start];

        if ch.is_alphabetic() || ch == '_' || ch == '\\' {
            return self.tokenize_identifier(
                chars,
                start,
                file_id,
                byte_offset,
                symbols,
            );
        }
        if ch.is_ascii_digit() {
            // 先尝试解析数字
            if let Some((token, len)) =
                self.tokenize_number(chars, start, file_id, byte_offset)
            {
                // 检查后面是否跟随时间单位
                if start + len < chars.len() {
                    let unit_str: String = chars[start + len..]
                        .iter()
                        .take_while(|c| c.is_ascii_alphabetic())
                        .collect();
                    if let Some(unit) = TimeUnit::from_str(&unit_str) {
                        // 获取数字值
                        if let TokenKind::IntegerLiteral(int_val) = token.kind {
                            let time_val =
                                TimeValue { value: int_val.bits as f64, unit };
                            let token_start = byte_offset
                                + chars[..start]
                                    .iter()
                                    .map(|c| c.len_utf8())
                                    .sum::<usize>();
                            let end = token_start
                                + chars[start..start + len]
                                    .iter()
                                    .map(|c| c.len_utf8())
                                    .sum::<usize>()
                                + unit_str.len();
                            return Some((
                                Token::new(
                                    TokenKind::TimeLiteral(time_val),
                                    Span::new(file_id, token_start, end),
                                ),
                                len + unit_str.len(),
                            ));
                        }
                    }
                }
                return Some((token, len));
            }
        }
        if ch.is_ascii_digit()
            || (ch == '.'
                && start + 1 < chars.len()
                && chars[start + 1].is_ascii_digit())
        {
            // 先检查是否为实数
            if self.is_real_number(chars, start) {
                return self.tokenize_real(chars, start, file_id, byte_offset);
            }
            return self.tokenize_number(chars, start, file_id, byte_offset);
        }
        if ch == '"' {
            return self.tokenize_string(
                chars,
                start,
                file_id,
                byte_offset,
                symbols,
            );
        }
        if ch == '\'' {
            return self.tokenize_quote(chars, start, file_id, byte_offset);
        }

        self.tokenize_operator(chars, start, file_id, byte_offset, symbols)
    }

    fn is_real_number(&self, chars: &[char], start: usize) -> bool {
        // 检查是否包含 . 或 e/E
        let mut has_dot = false;
        let mut has_exp = false;
        let mut i = start;

        // 跳过可选的符号
        if i < chars.len() && (chars[i] == '+' || chars[i] == '-') {
            i += 1;
        }

        while i < chars.len() {
            let c = chars[i];
            if c == '.' {
                if has_dot {
                    return false;
                }
                has_dot = true;
            } else if c == 'e' || c == 'E' {
                if has_exp {
                    return false;
                }
                has_exp = true;
                // 指数后面可以有符号
                if i + 1 < chars.len()
                    && (chars[i + 1] == '+' || chars[i + 1] == '-')
                {
                    i += 1;
                }
            } else if !c.is_ascii_digit() && c != '_' {
                break;
            }
            i += 1;
        }

        has_dot || has_exp
    }

    fn tokenize_real(
        &mut self,
        chars: &[char],
        start: usize,
        file_id: FileId,
        byte_offset: usize,
    ) -> Option<(Token, usize)> {
        let mut pos = start;

        // 读取完整的实数
        let mut has_dot = false;
        let mut has_exp = false;

        while pos < chars.len() {
            let c = chars[pos];
            if c == '.' {
                if has_dot {
                    break;
                }
                has_dot = true;
            } else if c == 'e' || c == 'E' {
                if has_exp {
                    break;
                }
                has_exp = true;
                // 指数后面可以跟符号
                if pos + 1 < chars.len()
                    && (chars[pos + 1] == '+' || chars[pos + 1] == '-')
                {
                    pos += 1;
                }
            } else if !c.is_ascii_digit() && c != '_' {
                break;
            }
            pos += 1;
        }

        let num_str: String =
            chars[start..pos].iter().filter(|&&c| c != '_').collect();

        match num_str.parse::<f64>() {
            Ok(v) => {
                let token_start = byte_offset
                    + chars[..start]
                        .iter()
                        .map(|c| c.len_utf8())
                        .sum::<usize>();
                let end = token_start
                    + chars[start..pos]
                        .iter()
                        .map(|c| c.len_utf8())
                        .sum::<usize>();
                Some((
                    Token::new(
                        TokenKind::RealLiteral(v),
                        Span::new(file_id, token_start, end),
                    ),
                    pos - start,
                ))
            }
            Err(_) => None,
        }
    }

    // ========================================================================
    // 标识符
    // ========================================================================

    fn tokenize_identifier(
        &mut self,
        chars: &[char],
        start: usize,
        file_id: FileId,
        byte_offset: usize,
        symbols: &mut SymbolPool,
    ) -> Option<(Token, usize)> {
        // 检查是否为转义标识符
        if chars[start] == '\\' {
            return self.tokenize_escaped_identifier(
                chars,
                start,
                file_id,
                byte_offset,
                symbols,
            );
        }

        let mut len = 1;
        while start + len < chars.len() {
            let c = chars[start + len];
            if !c.is_alphanumeric() && c != '_' && c != '$' {
                break;
            }
            len += 1;
        }

        let name: String = chars[start..start + len].iter().collect();

        if let Some(&keyword) = self.keyword_map.get(&name) {
            let token_start = byte_offset
                + chars[..start].iter().map(|c| c.len_utf8()).sum::<usize>();
            let end = byte_offset
                + chars[start..start + len]
                    .iter()
                    .map(|c| c.len_utf8())
                    .sum::<usize>();
            return Some((
                Token::new(keyword, Span::new(file_id, token_start, end)),
                len,
            ));
        }

        let sym = symbols.create_symbol(&name, SymbolKind::Variable);
        let token_start = byte_offset
            + chars[..start].iter().map(|c| c.len_utf8()).sum::<usize>();
        let end = byte_offset
            + chars[start..start + len]
                .iter()
                .map(|c| c.len_utf8())
                .sum::<usize>();
        Some((
            Token::new(
                TokenKind::Identifier(sym),
                Span::new(file_id, token_start, end),
            ),
            len,
        ))
    }

    fn tokenize_escaped_identifier(
        &mut self,
        chars: &[char],
        start: usize,
        file_id: FileId,
        byte_offset: usize,
        symbols: &mut SymbolPool,
    ) -> Option<(Token, usize)> {
        // 转义标识符: \ 开头，空格结尾
        let mut len = 1; // 跳过 '\'
        while start + len < chars.len() {
            let c = chars[start + len];
            if c.is_whitespace() {
                break;
            }
            len += 1;
        }
        if start + len >= chars.len() {
            // 未闭合的转义标识符，报错
            return None;
        }
        len += 1; // 包含结束空格

        // 转义标识符内容（不含 \ 和结尾空格）
        let name: String = chars[start + 1..start + len - 1].iter().collect();
        let sym = symbols.create_symbol(&name, SymbolKind::Variable);
        let token_start = byte_offset
            + chars[..start].iter().map(|c| c.len_utf8()).sum::<usize>();
        let end = token_start
            + chars[start..start + len]
                .iter()
                .map(|c| c.len_utf8())
                .sum::<usize>();
        Some((
            Token::new(
                TokenKind::EscapedIdentifier(sym),
                Span::new(file_id, token_start, end),
            ),
            len,
        ))
    }

    // ========================================================================
    // 数字
    // ========================================================================

    fn tokenize_number(
        &mut self,
        chars: &[char],
        start: usize,
        file_id: FileId,
        byte_offset: usize,
    ) -> Option<(Token, usize)> {
        let mut pos = start;
        let mut width: Option<u64> = None;
        let mut signed = false;
        let mut base = IntegerBase::Decimal;
        let mut has_base = false;

        // 检查是否有位宽
        let mut width_len = 0;
        while pos + width_len < chars.len()
            && chars[pos + width_len].is_ascii_digit()
        {
            width_len += 1;
        }
        if width_len > 0
            && pos + width_len < chars.len()
            && chars[pos + width_len] == '\''
        {
            if let Ok(w) = chars[pos..pos + width_len]
                .iter()
                .collect::<String>()
                .parse::<u64>()
            {
                width = Some(w);
            }
            pos += width_len;
        }

        // 检查基
        if pos < chars.len() && chars[pos] == '\'' {
            pos += 1;
            has_base = true;

            // 检查是否有 s 前缀（有符号）
            if pos < chars.len() && (chars[pos] == 's' || chars[pos] == 'S') {
                signed = true;
                pos += 1;
            }

            // 基字符
            if pos < chars.len() {
                match chars[pos] {
                    'b' | 'B' => {
                        base = IntegerBase::Binary;
                        pos += 1;
                    }
                    'o' | 'O' => {
                        base = IntegerBase::Octal;
                        pos += 1;
                    }
                    'd' | 'D' => {
                        base = IntegerBase::Decimal;
                        pos += 1;
                    }
                    'h' | 'H' => {
                        base = IntegerBase::Hex;
                        pos += 1;
                    }
                    _ => {
                        // 无效基，返回错误
                        return None;
                    }
                }
            } else {
                return None; // ' 后无字符
            }
        }

        // 读取数字体（允许下划线）
        let mut num_len = 0;
        while pos + num_len < chars.len() {
            let c = chars[pos + num_len];
            // 如果没有基，只允许数字和下划线
            // 如果有基，允许该基对应的字符
            let valid = if has_base {
                match base {
                    IntegerBase::Binary => {
                        c == '0'
                            || c == '1'
                            || c == '_'
                            || c == 'x'
                            || c == 'X'
                            || c == 'z'
                            || c == 'Z'
                    }
                    IntegerBase::Octal => {
                        ('0'..='7').contains(&c)
                            || c == '_'
                            || c == 'x'
                            || c == 'X'
                            || c == 'z'
                            || c == 'Z'
                    }
                    IntegerBase::Decimal => {
                        c.is_ascii_digit()
                            || c == '_'
                            || c == 'x'
                            || c == 'X'
                            || c == 'z'
                            || c == 'Z'
                    }
                    IntegerBase::Hex => {
                        c.is_ascii_hexdigit()
                            || c == '_'
                            || c == 'x'
                            || c == 'X'
                            || c == 'z'
                            || c == 'Z'
                    }
                    IntegerBase::Unbased => c.is_ascii_digit() || c == '_',
                }
            } else {
                // 没有基，只允许数字和下划线
                c.is_ascii_digit() || c == '_'
            };
            if !valid {
                break;
            }
            num_len += 1;
        }

        // 检查是否为空数字
        if num_len == 0 {
            return None;
        }

        // 清除下划线并解析
        let num_str: String =
            chars[pos..pos + num_len].iter().filter(|&&c| c != '_').collect();

        // 特殊情况：x/z 填充
        if num_str.chars().all(|c| c == 'x' || c == 'X' || c == 'z' || c == 'Z')
        {
            // 对于 x/z 填充，直接用宽度计算
            let bits = !0u64; // 全 1，表示未知/高阻
            let total_len = (pos + num_len) - start;
            let token_start = byte_offset
                + chars[..start].iter().map(|c| c.len_utf8()).sum::<usize>();
            let end = token_start
                + chars[start..start + total_len]
                    .iter()
                    .map(|c| c.len_utf8())
                    .sum::<usize>();
            let token = Token::new(
                TokenKind::IntegerLiteral(IntegerValue {
                    bits,
                    width,
                    signed,
                    base,
                }),
                Span::new(file_id, token_start, end),
            );
            return Some((token, total_len));
        }

        // 正常解析
        let value = match base {
            IntegerBase::Binary => u64::from_str_radix(&num_str, 2),
            IntegerBase::Octal => u64::from_str_radix(&num_str, 8),
            IntegerBase::Decimal => u64::from_str_radix(&num_str, 10),
            IntegerBase::Hex => u64::from_str_radix(&num_str, 16),
            IntegerBase::Unbased => u64::from_str_radix(&num_str, 10),
        };

        match value {
            Ok(v) => {
                let total_len = (pos + num_len) - start;
                let token_start = byte_offset
                    + chars[..start]
                        .iter()
                        .map(|c| c.len_utf8())
                        .sum::<usize>();
                let end = token_start
                    + chars[start..start + total_len]
                        .iter()
                        .map(|c| c.len_utf8())
                        .sum::<usize>();
                let token = Token::new(
                    TokenKind::IntegerLiteral(IntegerValue {
                        bits: v,
                        width,
                        signed,
                        base,
                    }),
                    Span::new(file_id, token_start, end),
                );
                Some((token, total_len))
            }
            Err(_) => None,
        }
    }

    // ========================================================================
    // 字符串
    // ========================================================================

    fn tokenize_string(
        &mut self,
        chars: &[char],
        start: usize,
        file_id: FileId,
        byte_offset: usize,
        symbols: &mut SymbolPool,
    ) -> Option<(Token, usize)> {
        let mut len = 1;
        let mut content = String::new();

        while start + len < chars.len() {
            let c = chars[start + len];
            if c == '"' {
                len += 1;
                let string_id = symbols.strings().intern(&content);
                let token_start = byte_offset
                    + chars[..start]
                        .iter()
                        .map(|c| c.len_utf8())
                        .sum::<usize>();
                let end = token_start
                    + chars[start..start + len]
                        .iter()
                        .map(|c| c.len_utf8())
                        .sum::<usize>();
                return Some((
                    Token::new(
                        TokenKind::StringLiteral(string_id),
                        Span::new(file_id, token_start, end),
                    ),
                    len,
                ));
            }
            if c == '\\' {
                // 转义序列
                if start + len + 1 < chars.len() {
                    let next = chars[start + len + 1];
                    let escaped = match next {
                        'n' => '\n',
                        't' => '\t',
                        'r' => '\r',
                        '\\' => '\\',
                        '"' => '"',
                        '\'' => '\'',
                        '0' => '\0',
                        _ => next,
                    };
                    content.push(escaped);
                    len += 2;
                } else {
                    // 未完成的转义序列
                    return None;
                }
            } else {
                content.push(c);
                len += 1;
            }
        }

        // 未闭合的字符串
        None
    }

    // ========================================================================
    // 单引号
    // ========================================================================

    fn tokenize_quote(
        &mut self,
        chars: &[char],
        start: usize,
        file_id: FileId,
        byte_offset: usize,
    ) -> Option<(Token, usize)> {
        // ' 在 SV 中主要有两种用途：
        // 1. 类型转换 / 填充常量: '0, '1, 'z, 'x
        // 2. 数字基指示符: 'b, 'o, 'd, 'h (在数字内部，由 tokenize_number 处理)
        //    或者单独出现时当作基指示符 (如 `'b1010`)

        // 检查下一个字符
        let next =
            if start + 1 < chars.len() { Some(chars[start + 1]) } else { None };

        match next {
            // 基指示符: 'b, 'B, 'o, 'O, 'd, 'D, 'h, 'H
            Some('b') | Some('B') | Some('o') | Some('O') | Some('d')
            | Some('D') | Some('h') | Some('H') => {
                // 读取基指示符
                let base_char = chars[start + 1];
                // 读后续数字
                let mut len = 2;
                while start + len < chars.len() {
                    let c = chars[start + len];
                    // 允许数字、下划线、部分字母
                    if c.is_ascii_digit() || c == '_' {
                        len += 1;
                    } else if c.is_ascii_alphabetic() {
                        // 字母可能表示无效的基字符，但有些工具允许
                        // 暂不处理，交给调用方
                        break;
                    } else {
                        break;
                    }
                }

                // 如果数字还没结束，继续读取
                let num_str: String =
                    chars[start + 2..start + len].iter().collect();

                // 解析数字
                let value = match base_char {
                    'b' | 'B' => u64::from_str_radix(&num_str, 2),
                    'o' | 'O' => u64::from_str_radix(&num_str, 8),
                    'd' | 'D' => u64::from_str_radix(&num_str, 10),
                    'h' | 'H' => u64::from_str_radix(&num_str, 16),
                    _ => unreachable!(),
                };

                match value {
                    Ok(val) => {
                        let token_start = byte_offset
                            + chars[..start]
                                .iter()
                                .map(|c| c.len_utf8())
                                .sum::<usize>();
                        let end = token_start
                            + chars[start..start + len]
                                .iter()
                                .map(|c| c.len_utf8())
                                .sum::<usize>();
                        let token = Token::new(
                            TokenKind::IntegerLiteral(IntegerValue {
                                bits: val,
                                width: None,
                                signed: false,
                                base: match base_char {
                                    'b' | 'B' => IntegerBase::Binary,
                                    'o' | 'O' => IntegerBase::Octal,
                                    'd' | 'D' => IntegerBase::Decimal,
                                    'h' | 'H' => IntegerBase::Hex,
                                    _ => IntegerBase::Unbased,
                                },
                            }),
                            Span::new(file_id, token_start, end),
                        );
                        Some((token, len))
                    }
                    Err(_) => {
                        let token_start = byte_offset
                            + chars[..start]
                                .iter()
                                .map(|c| c.len_utf8())
                                .sum::<usize>();
                        let end = token_start
                            + chars[start..start + len]
                                .iter()
                                .map(|c| c.len_utf8())
                                .sum::<usize>();
                        // 解析失败，返回 Quote token
                        Some((
                            Token::new(
                                TokenKind::Quote,
                                Span::new(file_id, token_start, end),
                            ),
                            1,
                        ))
                    }
                }
            }

            // 类型转换/填充常量: '0, '1, 'z, 'x
            Some('0') | Some('1') | Some('z') | Some('Z') | Some('x')
            | Some('X') => {
                let val = chars[start + 1];
                let token_start = byte_offset
                    + chars[..start]
                        .iter()
                        .map(|c| c.len_utf8())
                        .sum::<usize>();
                let end = token_start
                    + chars[start..start + 2]
                        .iter()
                        .map(|c| c.len_utf8())
                        .sum::<usize>();
                let token = Token::new(
                    TokenKind::IntegerLiteral(IntegerValue {
                        bits: match val {
                            '0' => 0,
                            '1' => 1,
                            'z' | 'Z' => 0, // 实际需要四值逻辑
                            'x' | 'X' => 0, // 实际需要四值逻辑
                            _ => 0,
                        },
                        width: None,
                        signed: false,
                        base: IntegerBase::Unbased,
                    }),
                    Span::new(file_id, token_start, end),
                );
                Some((token, 2))
            }

            // 空基指示符: ' 后无字符 (错误，但返回 Quote)
            _ => {
                let token_start = byte_offset
                    + chars[..start]
                        .iter()
                        .map(|c| c.len_utf8())
                        .sum::<usize>();
                let end = token_start
                    + chars[start..start + 1]
                        .iter()
                        .map(|c| c.len_utf8())
                        .sum::<usize>();
                Some((
                    Token::new(
                        TokenKind::Quote,
                        Span::new(file_id, token_start, end),
                    ),
                    1,
                ))
            }
        }
    }

    // ========================================================================
    // 运算符（完整）
    // ========================================================================

    fn tokenize_operator(
        &mut self,
        chars: &[char],
        start: usize,
        file_id: FileId,
        byte_offset: usize,
        symbols: &mut SymbolPool,
    ) -> Option<(Token, usize)> {
        let ch = chars[start];
        let next =
            if start + 1 < chars.len() { Some(chars[start + 1]) } else { None };
        let next2 =
            if start + 2 < chars.len() { Some(chars[start + 2]) } else { None };

        // 三字符运算符（极少）
        let (kind, len) = match (ch, next, next2) {
            // 必须匹配三字符的精确组合
            ('=', Some('='), Some('=')) => (TokenKind::OpCaseEq, 3),
            ('!', Some('='), Some('=')) => (TokenKind::OpCaseNeq, 3),
            ('=', Some('='), Some('?')) => (TokenKind::OpWildcardCaseEq, 3),
            ('!', Some('='), Some('?')) => (TokenKind::OpWildcardCaseNeq, 3),
            ('<', Some('<'), Some('<')) => (TokenKind::OpArithLshift, 3),
            ('>', Some('>'), Some('>')) => (TokenKind::OpArithRshift, 3),
            ('<', Some('<'), Some('=')) => (TokenKind::OpArithLshiftAssign, 3),
            ('>', Some('>'), Some('=')) => (TokenKind::OpArithRshiftAssign, 3),
            _ => {
                // 双字符运算符
                match (ch, next) {
                    // 赋值运算符
                    ('=', Some('=')) => (TokenKind::OpEq, 2),
                    ('=', Some('>')) => (TokenKind::OpImpl, 2),
                    ('=', Some('?')) => (TokenKind::OpWildcardEq, 2),
                    ('+', Some('=')) => (TokenKind::OpPlusAssign, 2),
                    ('-', Some('=')) => (TokenKind::OpMinusAssign, 2),
                    ('*', Some('=')) => (TokenKind::OpStarAssign, 2),
                    ('/', Some('=')) => (TokenKind::OpSlashAssign, 2),
                    ('%', Some('=')) => (TokenKind::OpPercentAssign, 2),
                    ('&', Some('=')) => (TokenKind::OpAndAssign, 2),
                    ('|', Some('=')) => (TokenKind::OpOrAssign, 2),
                    ('^', Some('=')) => (TokenKind::OpXorAssign, 2),
                    ('<', Some('<')) => (TokenKind::OpLshift, 2),
                    ('>', Some('>')) => (TokenKind::OpRshift, 2),

                    // 逻辑运算符
                    ('&', Some('&')) => (TokenKind::OpLogicalAnd, 2),
                    ('|', Some('|')) => (TokenKind::OpLogicalOr, 2),
                    ('!', Some('=')) => (TokenKind::OpNeq, 2),

                    // 比较运算符
                    ('<', Some('=')) => (TokenKind::OpLe, 2),
                    ('>', Some('=')) => (TokenKind::OpGe, 2),
                    ('<', Some('>')) => (TokenKind::OpEquiv, 2),

                    // 关系运算符（通配符）
                    // 前面已经有了，这里只是逻辑占位
                    // ('=', Some('?')) => (TokenKind::OpWildcardEq, 2),
                    ('!', Some('?')) => (TokenKind::OpWildcardNeq, 2),
                    // 前面已经有了，这里只是逻辑占位
                    // ('=', Some('=')) => (TokenKind::OpEq, 2),

                    // 递增/递减
                    ('+', Some('+')) => (TokenKind::OpIncrement, 2),
                    ('-', Some('-')) => (TokenKind::OpDecrement, 2),

                    // 其他
                    ('-', Some('>')) => (TokenKind::OpArrow, 2),
                    (':', Some(':')) => (TokenKind::DoubleColon, 2),
                    ('.', Some('*')) => (TokenKind::OpStar, 2),
                    ('/', Some('/')) => {
                        // 行注释
                        let mut len = 2;
                        while start + len < chars.len()
                            && chars[start + len] != '\n'
                        {
                            len += 1;
                        }
                        if start + len < chars.len() {
                            len += 1;
                        }
                        let comment = String::new();
                        let token_start = byte_offset
                            + chars[..start]
                                .iter()
                                .map(|c| c.len_utf8())
                                .sum::<usize>();
                        let end = token_start
                            + chars[start..start + len]
                                .iter()
                                .map(|c| c.len_utf8())
                                .sum::<usize>();
                        return Some((
                            Token::new(
                                TokenKind::Comment(
                                    symbols.strings().intern(&comment),
                                ),
                                Span::new(file_id, token_start, end),
                            ),
                            len,
                        ));
                    }
                    ('/', Some('*')) => {
                        // 块注释
                        let mut len = 2;
                        let mut depth = 1;
                        while start + len < chars.len() && depth > 0 {
                            if start + len + 1 < chars.len()
                                && chars[start + len] == '*'
                                && chars[start + len + 1] == '/'
                            {
                                depth -= 1;
                                len += 2;
                            } else if start + len + 1 < chars.len()
                                && chars[start + len] == '/'
                                && chars[start + len + 1] == '*'
                            {
                                depth += 1;
                                len += 2;
                            } else {
                                len += 1;
                            }
                        }
                        let comment = String::new();
                        let token_start = byte_offset
                            + chars[..start]
                                .iter()
                                .map(|c| c.len_utf8())
                                .sum::<usize>();
                        let end = token_start
                            + chars[start..start + len]
                                .iter()
                                .map(|c| c.len_utf8())
                                .sum::<usize>();
                        return Some((
                            Token::new(
                                TokenKind::Comment(
                                    symbols.strings().intern(&comment),
                                ),
                                Span::new(file_id, token_start, end),
                            ),
                            len,
                        ));
                    }
                    _ => {
                        // 单字符运算符
                        match ch {
                            '=' => (TokenKind::OpAssign, 1),
                            '!' => (TokenKind::OpLogicalNot, 1),
                            '<' => (TokenKind::OpLt, 1),
                            '>' => (TokenKind::OpGt, 1),
                            '+' => (TokenKind::OpPlus, 1),
                            '-' => (TokenKind::OpMinus, 1),
                            '*' => (TokenKind::OpStar, 1),
                            '/' => (TokenKind::OpSlash, 1),
                            '%' => (TokenKind::OpPercent, 1),
                            '&' => (TokenKind::OpBitAnd, 1),
                            '|' => (TokenKind::OpBitOr, 1),
                            '^' => (TokenKind::OpBitXor, 1),
                            '~' => (TokenKind::OpBitNot, 1),
                            '{' => (TokenKind::LBrace, 1),
                            '}' => (TokenKind::RBrace, 1),
                            '[' => (TokenKind::LBrack, 1),
                            ']' => (TokenKind::RBrack, 1),
                            '(' => (TokenKind::LParen, 1),
                            ')' => (TokenKind::RParen, 1),
                            ';' => (TokenKind::Semicolon, 1),
                            ',' => (TokenKind::Comma, 1),
                            '.' => (TokenKind::Dot, 1),
                            ':' => (TokenKind::Colon, 1),
                            '#' => (TokenKind::Hash, 1),
                            '@' => (TokenKind::At, 1),
                            '?' => (TokenKind::Question, 1),
                            '$' => {
                                // 系统名称
                                let mut len = 1;
                                while start + len < chars.len()
                                    && (chars[start + len].is_alphanumeric()
                                        || chars[start + len] == '_'
                                        || chars[start + len] == '.')
                                {
                                    len += 1;
                                }
                                let name: String =
                                    chars[start..start + len].iter().collect();
                                let sym = symbols
                                    .create_symbol(&name, SymbolKind::Variable);
                                let token_start = byte_offset
                                    + chars[..start]
                                        .iter()
                                        .map(|c| c.len_utf8())
                                        .sum::<usize>();
                                let end = token_start
                                    + chars[start..start + len]
                                        .iter()
                                        .map(|c| c.len_utf8())
                                        .sum::<usize>();
                                return Some((
                                    Token::new(
                                        TokenKind::SystemName(sym),
                                        Span::new(file_id, token_start, end),
                                    ),
                                    len,
                                ));
                            }
                            _ => return None,
                        }
                    }
                }
            }
        };

        let token_start = byte_offset
            + chars[..start].iter().map(|c| c.len_utf8()).sum::<usize>();
        let end = token_start
            + chars[start..start + len]
                .iter()
                .map(|c| c.len_utf8())
                .sum::<usize>();
        let token = Token::new(kind, Span::new(file_id, token_start, end));
        Some((token, len))
    }

    /// 从 &str 的起始位置解析单个 token
    /// 语义完全等价于：
    /// let chars: Vec<char> = text.chars().collect();
    /// self.tokenize_single_token(&chars, 0, symbols)
    /// 但不分配 Vec<char>
    pub fn tokenize_single_token_from_str(
        &mut self,
        text: &str,
        file_id: FileId,
        byte_offset: usize,
        symbols: &mut SymbolPool,
    ) -> Option<(Token, usize)> {
        if text.is_empty() {
            return None;
        }

        // 先找到第一个非空白字符的字节偏移
        let mut byte_pos = 0;
        for c in text.chars() {
            if !c.is_whitespace() {
                break;
            }
            byte_pos += c.len_utf8();
        }

        let trimmed = &text[byte_pos..];
        if trimmed.is_empty() {
            return None;
        }

        // 把剩余部分再转成 Vec<char>（只转一次）
        let chars: Vec<char> = trimmed.chars().collect();
        self.tokenize_single_token(&chars, 0, file_id, byte_offset, symbols)
            .map(|(mut tok, consumed_chars)| {
                // 解析出的Token的字节数
                let token_bytes = trimmed
                    .chars()
                    .take(consumed_chars)
                    .map(|c| c.len_utf8())
                    .sum::<usize>();

                // Token的Span起点必须加上跳过的空白字节数
                // 因为传给tokenize_single_token的byte_offset是原始位置（包含空白）
                // 而Token实际是从空白之后开始的
                tok.span.start += byte_pos;
                // 同样，终点也要修正（虽然通常tokenize_single_token算的是对的，但为了绝对安全，可以重算）
                tok.span.end = tok.span.start + token_bytes;

                // 总消耗字节数 = 跳过的空白 + 解析的Token
                let total_consumed = byte_pos + token_bytes;

                // 返回完整的字节数
                (tok, total_consumed)
            })
    }
}
