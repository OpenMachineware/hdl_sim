// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu & HDLSim Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later
//
// This file is part of hdl_sim.
//
// hdl_sim is free software: you can redistribute it and/or modify
// it under the terms of the GNU Affero General Public License as
// published by the Free Software Foundation, either version 3 of
// the License, or (at your option) any later version.
//
// hdl_sim is also available under a commercial license.
// See COMMERCIAL-LICENSE.md for details.
// For commercial licensing inquiries, please contact the author.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
// GNU Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! SystemVerilog lexer
//!
//! Responsibility: pure lexical analysis; takes &str as input and produces
//! a Token stream. Does not depend on the Preprocessor.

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
    // Span computation helper: eliminates duplicate byte-offset calculation
    // patterns
    // ========================================================================
    fn span_of(
        &self,
        chars: &[char],
        start: usize,
        len: usize,
        byte_offset: usize,
        file_id: FileId,
    ) -> Span {
        let token_start = byte_offset
            + chars[..start].iter().map(|c| c.len_utf8()).sum::<usize>();
        let end = token_start
            + chars[start..start + len]
                .iter()
                .map(|c| c.len_utf8())
                .sum::<usize>();
        Span::new(file_id, token_start, end)
    }

    // ========================================================================
    // Keyword mapping (complete set of SV keywords)
    // ========================================================================

    fn build_keyword_map() -> FxHashMap<String, TokenKind> {
        use TokenKind::*;
        let mut map = FxHashMap::default();

        // ----- modules / design -----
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
        map.insert("bind".to_string(), KwBind);

        // ----- data types -----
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

        // ----- structured -----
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

        // ----- procedural blocks -----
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
        map.insert("or".to_string(), KwOr);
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

        // ----- modules / ports -----
        map.insert("input".to_string(), KwInput);
        map.insert("output".to_string(), KwOutput);
        map.insert("inout".to_string(), KwInout);
        map.insert("ref".to_string(), KwRef);
        map.insert("port".to_string(), KwPort);
        map.insert("modport".to_string(), KwModport);
        map.insert("import".to_string(), KwImport);
        map.insert("export".to_string(), KwExport);

        // ----- functions / tasks -----
        map.insert("function".to_string(), KwFunction);
        map.insert("endfunction".to_string(), KwEndfunction);
        map.insert("task".to_string(), KwTask);
        map.insert("endtask".to_string(), KwEndtask);
        map.insert("automatic".to_string(), KwAutomatic);
        map.insert("pure".to_string(), KwPure);
        map.insert("extern".to_string(), KwExtern);

        // ----- assertions -----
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

        // ----- coverage -----
        map.insert("covergroup".to_string(), KwCovergroup);
        map.insert("endgroup".to_string(), KwEndgroup);
        map.insert("coverpoint".to_string(), KwCoverpoint);
        map.insert("bins".to_string(), KwBins);
        map.insert("illegal_bins".to_string(), KwIllegalBins);
        map.insert("ignore_bins".to_string(), KwIgnoreBins);
        map.insert("cross".to_string(), KwCross);
        map.insert("with".to_string(), KwWith);
        map.insert("sample".to_string(), KwSample);

        // ----- misc -----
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
        map.insert("deassign".to_string(), KwDeassign);
        map.insert("edge".to_string(), KwEdge);
        map.insert("let".to_string(), KwLet);
        // These three keywords are only meaningful in one specific context:
        // inside the bins / illegal_bins / ignore_bins blocks within a
        // covergroup.
        // So they are still keywords themselves, just no longer intercepted
        // as bare keywords for identifiers.
        // They are not global keywords in the SV standard;
        // they only appear as context keywords in the covergroup bin
        // declaration syntax.
        // Left commented out here, simply to indicate the logic is so.
        // Possibly a signal name
        // map.insert("show".to_string(), KwShow);
        // Commonly used as a method name
        // map.insert("set".to_string(), KwSet);
        // Only appears inside coverage blocks
        // map.insert("type_option".to_string(), KwTypeOption);

        // ----- DPI -----
        // NOTE: When DPI parsing is actually written, these DPI-related
        // keywords are handled in the match on string literals, not through
        // the identifier keyword table.
        // Left commented out here, simply to indicate the logic is so.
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
    // Main entry point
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
            // First try to parse a number.
            if let Some((token, len)) =
                self.tokenize_number(chars, start, file_id, byte_offset)
            {
                // Check whether a time unit follows.
                if start + len < chars.len() {
                    let unit_str: String = chars[start + len..]
                        .iter()
                        .take_while(|c| c.is_ascii_alphabetic())
                        .collect();
                    if let Some(unit) = TimeUnit::from_str(&unit_str) {
                        // Get the numeric value.
                        if let TokenKind::IntegerLiteral(int_val) = token.kind {
                            // Parse f64 from digits (a time literal is always
                            // decimal digits and will never contain x/z/?)
                            let value =
                                int_val.digits.parse::<f64>().unwrap_or(0.0);
                            let time_val = TimeValue { value, unit };
                            // The time unit characters are all ASCII, so
                            // unit_str.len() is the character count.
                            let total_len = len + unit_str.len();
                            let span = self.span_of(
                                chars,
                                start,
                                total_len,
                                byte_offset,
                                file_id,
                            );
                            return Some((
                                Token::new(
                                    TokenKind::TimeLiteral(time_val),
                                    span,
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
            // First check whether it is a real number.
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
        // Check whether it contains a . or e/E
        let mut has_dot = false;
        let mut has_exp = false;
        let mut i = start;

        // Skip the optional sign.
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
                // The exponent can be followed by a sign.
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

        // Read the complete real number.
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
                // The exponent can be followed by a sign.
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
                let total_len = pos - start;
                let span =
                    self.span_of(chars, start, total_len, byte_offset, file_id);
                Some((Token::new(TokenKind::RealLiteral(v), span), pos - start))
            }
            Err(_) => None,
        }
    }

    // ========================================================================
    // Identifiers
    // ========================================================================

    fn tokenize_identifier(
        &mut self,
        chars: &[char],
        start: usize,
        file_id: FileId,
        byte_offset: usize,
        symbols: &mut SymbolPool,
    ) -> Option<(Token, usize)> {
        // Check whether it is an escaped identifier.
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

        if let Some(keyword) = self.keyword_map.get(&name).cloned() {
            let span = self.span_of(chars, start, len, byte_offset, file_id);
            return Some((Token::new(keyword, span), len));
        }

        let sym = symbols.create_symbol(&name, SymbolKind::Variable);
        let span = self.span_of(chars, start, len, byte_offset, file_id);
        Some((Token::new(TokenKind::Identifier(sym), span), len))
    }

    fn tokenize_escaped_identifier(
        &mut self,
        chars: &[char],
        start: usize,
        file_id: FileId,
        byte_offset: usize,
        symbols: &mut SymbolPool,
    ) -> Option<(Token, usize)> {
        // Escaped identifier: starts with \, ends with whitespace.
        let mut len = 1; // skip the '\'
        while start + len < chars.len() {
            let c = chars[start + len];
            if c.is_whitespace() {
                break;
            }
            len += 1;
        }
        if start + len >= chars.len() {
            // Unterminated escaped identifier; report an error.
            return None;
        }
        len += 1; // include the trailing whitespace

        // Escaped identifier content (without the \ and the trailing
        // whitespace).
        let name: String = chars[start + 1..start + len - 1].iter().collect();
        let sym = symbols.create_symbol(&name, SymbolKind::Variable);
        let span = self.span_of(chars, start, len, byte_offset, file_id);
        Some((Token::new(TokenKind::EscapedIdentifier(sym), span), len))
    }

    // ========================================================================
    // Numbers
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

        // Check for a bit width.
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

        // Check the base.
        if pos < chars.len() && chars[pos] == '\'' {
            pos += 1;
            has_base = true;

            // Check for an s prefix (signed).
            if pos < chars.len() && (chars[pos] == 's' || chars[pos] == 'S') {
                signed = true;
                pos += 1;
            }

            // Base character.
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
                        // Invalid base; report an error.
                        return None;
                    }
                }
            } else {
                return None; // no character after '
            }
        }

        // Read the digit body (underscores allowed).
        let mut num_len = 0;
        while pos + num_len < chars.len() {
            let c = chars[pos + num_len];
            // Without a base, only digits and underscores are allowed.
            // With a base, the characters valid for that base are allowed.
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
                            || c == '?'
                    }
                    IntegerBase::Octal => {
                        ('0'..='7').contains(&c)
                            || c == '_'
                            || c == 'x'
                            || c == 'X'
                            || c == 'z'
                            || c == 'Z'
                            || c == '?'
                    }
                    IntegerBase::Decimal => {
                        c.is_ascii_digit()
                            || c == '_'
                            || c == 'x'
                            || c == 'X'
                            || c == 'z'
                            || c == 'Z'
                            || c == '?'
                    }
                    IntegerBase::Hex => {
                        c.is_ascii_hexdigit()
                            || c == '_'
                            || c == 'x'
                            || c == 'X'
                            || c == 'z'
                            || c == 'Z'
                            || c == '?'
                    }
                    IntegerBase::Unbased => c.is_ascii_digit() || c == '_',
                }
            } else {
                // Without a base, only digits and underscores are allowed.
                c.is_ascii_digit() || c == '_'
            };
            if !valid {
                break;
            }
            num_len += 1;
        }

        // Check for an empty number.
        if num_len == 0 {
            return None;
        }

        // Remove underscores and parse.
        let num_str: String =
            chars[pos..pos + num_len].iter().filter(|&&c| c != '_').collect();

        // All numbers are stored uniformly; no arithmetic is performed.
        // num_str has had underscores removed and retains x/z/? characters.
        let total_len = (pos + num_len) - start;
        let span = self.span_of(chars, start, total_len, byte_offset, file_id);

        let token = Token::new(
            TokenKind::IntegerLiteral(IntegerValue {
                width,
                signed,
                base,
                digits: num_str, // store the string directly
            }),
            span,
        );
        return Some((token, total_len));
    }

    // ========================================================================
    // Strings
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
                let span =
                    self.span_of(chars, start, len, byte_offset, file_id);
                return Some((
                    Token::new(TokenKind::StringLiteral(string_id), span),
                    len,
                ));
            }
            if c == '\\' {
                // Escape sequence.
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
                    // Incomplete escape sequence.
                    return None;
                }
            } else {
                content.push(c);
                len += 1;
            }
        }

        // Unterminated string.
        None
    }

    // ========================================================================
    // Single quote
    // ========================================================================

    fn tokenize_quote(
        &mut self,
        chars: &[char],
        start: usize,
        file_id: FileId,
        byte_offset: usize,
    ) -> Option<(Token, usize)> {
        // ' in SV has two main uses:
        // 1. Type conversion / fill constants: '0, '1, 'z, 'x
        // 2. Number base indicators: 'b, 'o, 'd, 'h (inside a number, handled
        //    by tokenize_number)
        //    Or appearing alone as a base indicator (e.g. `'b1010`)

        // Check the next character.
        let next =
            if start + 1 < chars.len() { Some(chars[start + 1]) } else { None };

        match next {
            // Base indicator: 'b, 'B, 'o, 'O, 'd, 'D, 'h, 'H
            Some('b') | Some('B') | Some('o') | Some('O') | Some('d')
            | Some('D') | Some('h') | Some('H') => {
                let base_char = chars[start + 1];
                let mut len = 2;
                while start + len < chars.len() {
                    let c = chars[start + len];
                    if c.is_ascii_alphanumeric() || c == '_' {
                        len += 1;
                    } else {
                        break;
                    }
                }
                // Remove underscores; store the digits.
                let digits: String = chars[start + 2..start + len]
                    .iter()
                    .filter(|&&c| c != '_')
                    .collect();

                let span =
                    self.span_of(chars, start, len, byte_offset, file_id);

                let token = Token::new(
                    TokenKind::IntegerLiteral(IntegerValue {
                        width: None,
                        signed: false,
                        base: match base_char {
                            'b' | 'B' => IntegerBase::Binary,
                            'o' | 'O' => IntegerBase::Octal,
                            'd' | 'D' => IntegerBase::Decimal,
                            'h' | 'H' => IntegerBase::Hex,
                            _ => IntegerBase::Unbased,
                        },
                        digits,
                    }),
                    span,
                );
                return Some((token, len));
            }

            // Type conversion / fill constants: '0, '1, 'z, 'x
            Some('0') | Some('1') | Some('z') | Some('Z') | Some('x')
            | Some('X') | Some('?') => {
                let digit = chars[start + 1];
                let span = self.span_of(chars, start, 2, byte_offset, file_id);
                let token = Token::new(
                    TokenKind::IntegerLiteral(IntegerValue {
                        width: None,
                        signed: false,
                        base: IntegerBase::Unbased,
                        digits: digit.to_string(), // store '0', '1', 'x', 'z', '?' as-is
                    }),
                    span,
                );
                return Some((token, 2));
            }
            // Empty base indicator: no character after ' (error, but return
            // Quote).
            _ => {
                let span = self.span_of(chars, start, 1, byte_offset, file_id);
                Some((Token::new(TokenKind::Quote, span), 1))
            }
        }
    }

    // ========================================================================
    // Line comment
    // ========================================================================
    fn tokenize_line_comment(
        &mut self,
        chars: &[char],
        start: usize,
        file_id: FileId,
        byte_offset: usize,
        symbols: &mut SymbolPool,
    ) -> Option<(Token, usize)> {
        let mut len = 2;
        while start + len < chars.len() && chars[start + len] != '\n' {
            len += 1;
        }
        if start + len < chars.len() {
            len += 1;
        }
        let comment = String::new();
        let span = self.span_of(chars, start, len, byte_offset, file_id);
        Some((
            Token::new(
                TokenKind::Comment(symbols.strings().intern(&comment)),
                span,
            ),
            len,
        ))
    }

    // ========================================================================
    // Block comment
    // ========================================================================
    fn tokenize_block_comment(
        &mut self,
        chars: &[char],
        start: usize,
        file_id: FileId,
        byte_offset: usize,
        symbols: &mut SymbolPool,
    ) -> Option<(Token, usize)> {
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
        let span = self.span_of(chars, start, len, byte_offset, file_id);
        Some((
            Token::new(
                TokenKind::Comment(symbols.strings().intern(&comment)),
                span,
            ),
            len,
        ))
    }

    // ========================================================================
    // System names
    // ========================================================================
    fn tokenize_system_name(
        &mut self,
        chars: &[char],
        start: usize,
        file_id: FileId,
        byte_offset: usize,
        symbols: &mut SymbolPool,
    ) -> Option<(Token, usize)> {
        let mut len = 1;
        while start + len < chars.len()
            && (chars[start + len].is_alphanumeric()
                || chars[start + len] == '_'
                || chars[start + len] == '.')
        {
            len += 1;
        }
        let name: String = chars[start..start + len].iter().collect();
        let sym = symbols.create_symbol(&name, SymbolKind::Variable);
        let span = self.span_of(chars, start, len, byte_offset, file_id);
        Some((Token::new(TokenKind::SystemName(sym), span), len))
    }

    // Operators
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

        // Three-character operators (very rare).
        let (kind, len) = match (ch, next, next2) {
            // Must match the exact three-character combination.
            ('=', Some('='), Some('=')) => (TokenKind::OpCaseEq, 3),
            ('!', Some('='), Some('=')) => (TokenKind::OpCaseNeq, 3),
            ('=', Some('='), Some('?')) => (TokenKind::OpWildcardCaseEq, 3),
            ('!', Some('='), Some('?')) => (TokenKind::OpWildcardCaseNeq, 3),
            ('<', Some('<'), Some('<')) => (TokenKind::OpArithLshift, 3),
            ('>', Some('>'), Some('>')) => (TokenKind::OpArithRshift, 3),
            ('<', Some('<'), Some('=')) => (TokenKind::OpArithLshiftAssign, 3),
            ('>', Some('>'), Some('=')) => (TokenKind::OpArithRshiftAssign, 3),
            _ => {
                // Two-character operators.
                match (ch, next) {
                    // Assignment operators.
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

                    // Logical operators.
                    ('&', Some('&')) => (TokenKind::OpLogicalAnd, 2),
                    ('|', Some('|')) => (TokenKind::OpLogicalOr, 2),
                    ('!', Some('=')) => (TokenKind::OpNeq, 2),

                    // Comparison operators.
                    ('<', Some('=')) => (TokenKind::OpLe, 2),
                    ('>', Some('=')) => (TokenKind::OpGe, 2),
                    ('<', Some('>')) => (TokenKind::OpEquiv, 2),

                    // Relational operators (wildcard).
                    // Already handled above; this is just a logical
                    // placeholder.
                    // ('=', Some('?')) => (TokenKind::OpWildcardEq, 2),
                    ('!', Some('?')) => (TokenKind::OpWildcardNeq, 2),
                    // Already handled above; this is just a logical
                    // placeholder.
                    // ('=', Some('=')) => (TokenKind::OpEq, 2),

                    // Delay.
                    ('#', Some('#')) => (TokenKind::OpDelay, 2),

                    // Increment / decrement.
                    ('+', Some('+')) => (TokenKind::OpIncrement, 2),
                    ('-', Some('-')) => (TokenKind::OpDecrement, 2),

                    // Misc.
                    ('-', Some('>')) => (TokenKind::OpArrow, 2),
                    (':', Some(':')) => (TokenKind::DoubleColon, 2),
                    ('.', Some('*')) => (TokenKind::OpStar, 2),
                    ('/', Some('/')) => {
                        return self.tokenize_line_comment(
                            chars,
                            start,
                            file_id,
                            byte_offset,
                            symbols,
                        );
                    }
                    ('/', Some('*')) => {
                        return self.tokenize_block_comment(
                            chars,
                            start,
                            file_id,
                            byte_offset,
                            symbols,
                        );
                    }
                    _ => {
                        // Single-character operators.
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
                                return self.tokenize_system_name(
                                    chars,
                                    start,
                                    file_id,
                                    byte_offset,
                                    symbols,
                                );
                            }
                            _ => return None,
                        }
                    }
                }
            }
        };

        let span = self.span_of(chars, start, len, byte_offset, file_id);
        let token = Token::new(kind, span);
        Some((token, len))
    }

    /// Parse a single token starting at the beginning of a &str.
    /// Semantics are fully equivalent to:
    /// let chars: Vec<char> = text.chars().collect();
    /// self.tokenize_single_token(&chars, 0, symbols)
    /// but without allocating a Vec<char>.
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

        // First find the byte offset of the first non-whitespace character.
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

        // Convert the remaining portion into a Vec<char> (only once).
        let chars: Vec<char> = trimmed.chars().collect();
        self.tokenize_single_token(&chars, 0, file_id, byte_offset, symbols)
            .map(|(mut tok, consumed_chars)| {
                // The byte length of the parsed Token.
                let token_bytes = trimmed
                    .chars()
                    .take(consumed_chars)
                    .map(|c| c.len_utf8())
                    .sum::<usize>();

                // The Token's span start must add the skipped whitespace byte
                // count. Because the byte_offset passed to
                // tokenize_single_token is the original position (including
                // whitespace), while the Token actually starts after the
                // whitespace.
                tok.span.start += byte_pos;
                // Likewise, correct the end too (though tokenize_single_token
                // usually computes it correctly, recomputing is safest).
                tok.span.end = tok.span.start + token_bytes;

                // Total consumed bytes = skipped whitespace + parsed Token.
                let total_consumed = byte_pos + token_bytes;

                // Return the complete byte count.
                (tok, total_consumed)
            })
    }
}
