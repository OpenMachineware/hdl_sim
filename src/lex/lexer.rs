//! SystemVerilog 词法分析器

use crate::base::{Span, StringId, SymbolId, SymbolKind, SymbolPool};
use crate::lex::error::{LexError, LexErrorKind, NumberErrorKind};
use crate::lex::token::{IntegerBase, IntegerValue, Token, TokenKind};
use rustc_hash::FxHashMap;

pub struct Lexer {
    keyword_map: FxHashMap<String, TokenKind>,
}

impl Lexer {
    pub fn new() -> Self {
        Lexer {
            keyword_map: Self::build_keyword_map(),
        }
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
    // 主入口：词法分析
    // ========================================================================

    /// 词法分析：输入文本和 SymbolPool，输出 Token 流
    pub fn tokenize(&mut self, text: &str, symbols: &mut SymbolPool) -> Vec<Token> {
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

            if let Some((token, consumed)) = self.tokenize_single_token(&chars, pos, symbols) {
                tokens.push(token);
                pos += consumed;
            } else {
                pos += 1;
            }
        }

        tokens
    }

    /// 词法分析单个 token（对外公开，供 LexToken 调用）
    pub fn tokenize_single_token(
        &mut self,
        chars: &[char],
        start: usize,
        symbols: &mut SymbolPool,
    ) -> Option<(Token, usize)> {
        if start >= chars.len() {
            return None;
        }

        let ch = chars[start];

        if ch.is_alphabetic() || ch == '_' {
            return self.tokenize_identifier(chars, start, symbols);
        }
        if ch.is_ascii_digit() {
            return self.tokenize_number(chars, start);
        }
        if ch == '"' {
            return self.tokenize_string(chars, start, symbols);
        }

        self.tokenize_operator(chars, start, symbols)
    }

    // ========================================================================
    // 具体 token 类型识别
    // ========================================================================

    fn tokenize_identifier(
        &mut self,
        chars: &[char],
        start: usize,
        symbols: &mut SymbolPool,
    ) -> Option<(Token, usize)> {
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
            return Some((Token::new(keyword, Span::new(crate::base::FileId::INVALID, 0, 0)), len));
        }

        let sym = symbols.create_symbol(&name, SymbolKind::Variable);
        Some((Token::new(TokenKind::Identifier(sym), Span::new(crate::base::FileId::INVALID, 0, 0)), len))
    }

    fn tokenize_number(&mut self, chars: &[char], start: usize) -> Option<(Token, usize)> {
        let mut len = 1;
        while start + len < chars.len() && chars[start + len].is_ascii_digit() {
            len += 1;
        }

        // 检查是否有基
        if start + len < chars.len() && chars[start + len] == '\'' {
            let num_str: String = chars[start..start + len].iter().collect();
            if let Ok(val) = num_str.parse::<u64>() {
                let token = Token::new(
                    TokenKind::IntegerLiteral(IntegerValue {
                        bits: val,
                        width: None,
                        signed: false,
                        base: IntegerBase::Decimal,
                    }),
                    Span::new(crate::base::FileId::INVALID, 0, 0),
                );
                return Some((token, len + 1));
            }
            return None;
        }

        let num_str: String = chars[start..start + len].iter().collect();
        if let Ok(val) = num_str.parse::<u64>() {
            let token = Token::new(
                TokenKind::IntegerLiteral(IntegerValue {
                    bits: val,
                    width: None,
                    signed: false,
                    base: IntegerBase::Decimal,
                }),
                Span::new(crate::base::FileId::INVALID, 0, 0),
            );
            return Some((token, len));
        }

        None
    }

    fn tokenize_string(
        &mut self,
        chars: &[char],
        start: usize,
        symbols: &mut SymbolPool,
    ) -> Option<(Token, usize)> {
        let mut len = 1;
        while start + len < chars.len() && chars[start + len] != '"' {
            len += 1;
        }
        if start + len >= chars.len() {
            return None;
        }
        len += 1;

        let content: String = chars[start + 1..start + len - 1].iter().collect();
        let string_id = symbols.strings().intern(&content);
        let token = Token::new(
            TokenKind::StringLiteral(string_id),
            Span::new(crate::base::FileId::INVALID, 0, 0),
        );
        Some((token, len))
    }

    fn tokenize_operator(
        &mut self,
        chars: &[char],
        start: usize,
        symbols: &mut SymbolPool,
    ) -> Option<(Token, usize)> {
        let ch = chars[start];
        let next = if start + 1 < chars.len() { Some(chars[start + 1]) } else { None };

        let (kind, len) = match (ch, next) {
            // 双字符运算符
            ('=', Some('=')) => (TokenKind::OpEq, 2),
            ('!', Some('=')) => (TokenKind::OpNeq, 2),
            ('<', Some('=')) => (TokenKind::OpLe, 2),
            ('>', Some('=')) => (TokenKind::OpGe, 2),
            ('&', Some('&')) => (TokenKind::OpLogicalAnd, 2),
            ('|', Some('|')) => (TokenKind::OpLogicalOr, 2),
            ('+', Some('+')) => (TokenKind::OpIncrement, 2),
            ('-', Some('-')) => (TokenKind::OpDecrement, 2),
            ('*', Some('*')) => (TokenKind::OpPower, 2),
            ('<', Some('<')) => (TokenKind::OpLshift, 2),
            ('>', Some('>')) => (TokenKind::OpRshift, 2),
            (':', Some(':')) => (TokenKind::DoubleColon, 2),
            ('-', Some('>')) => (TokenKind::OpArrow, 2),
            ('=', Some('>')) => (TokenKind::OpLogicalEq, 2),
            ('/', Some('/')) => {
                let mut len = 2;
                while start + len < chars.len() && chars[start + len] != '\n' {
                    len += 1;
                }
                if start + len < chars.len() {
                    len += 1;
                }
                return Some((Token::new(TokenKind::Comment(symbols.strings().intern("")), Span::new(crate::base::FileId::INVALID, 0, 0)), len));
            }
            ('/', Some('*')) => {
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
                return Some((Token::new(TokenKind::Comment(symbols.strings().intern("")), Span::new(crate::base::FileId::INVALID, 0, 0)), len));
            }
            // 单字符运算符
            ('=', _) => (TokenKind::OpAssign, 1),
            ('!', _) => (TokenKind::OpLogicalNot, 1),
            ('<', _) => (TokenKind::OpLt, 1),
            ('>', _) => (TokenKind::OpGt, 1),
            ('+', _) => (TokenKind::OpPlus, 1),
            ('-', _) => (TokenKind::OpMinus, 1),
            ('*', _) => (TokenKind::OpStar, 1),
            ('/', _) => (TokenKind::OpSlash, 1),
            ('%', _) => (TokenKind::OpPercent, 1),
            ('&', _) => (TokenKind::OpBitAnd, 1),
            ('|', _) => (TokenKind::OpBitOr, 1),
            ('^', _) => (TokenKind::OpBitXor, 1),
            ('~', _) => (TokenKind::OpBitNot, 1),
            ('{', _) => (TokenKind::LBrace, 1),
            ('}', _) => (TokenKind::RBrace, 1),
            ('[', _) => (TokenKind::LBrack, 1),
            (']', _) => (TokenKind::RBrack, 1),
            ('(', _) => (TokenKind::LParen, 1),
            (')', _) => (TokenKind::RParen, 1),
            (';', _) => (TokenKind::Semicolon, 1),
            (',', _) => (TokenKind::Comma, 1),
            ('.', _) => (TokenKind::Dot, 1),
            (':', _) => (TokenKind::Colon, 1),
            ('#', _) => (TokenKind::Hash, 1),
            ('@', _) => (TokenKind::At, 1),
            ('?', _) => (TokenKind::Question, 1),
            ('\'', _) => (TokenKind::Quote, 1),
            ('$', _) => {
                let mut len = 1;
                while start + len < chars.len()
                    && (chars[start + len].is_alphanumeric() || chars[start + len] == '_' || chars[start + len] == '.')
                {
                    len += 1;
                }
                let name: String = chars[start..start + len].iter().collect();
                let sym = symbols.create_symbol(&name, SymbolKind::Variable);
                return Some((Token::new(TokenKind::SystemName(sym), Span::new(crate::base::FileId::INVALID, 0, 0)), len));
            }
            _ => return None,
        };

        let token = Token::new(kind, Span::new(crate::base::FileId::INVALID, 0, 0));
        Some((token, len))
    }
}
