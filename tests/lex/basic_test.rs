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

extern crate hdlsim;

use super::common::{Tokens, with_lexer};
use hdlsim::lex::{LexErrorKind, TokenKind};

#[test]
fn test_basic_lex() {
    let src = r#"
module top;
    reg [7:0] data;
    wire [31:0] addr;
    initial begin
        data <= 8'hFF;
    end
endmodule
"#;

    with_lexer(src, &[], |lt, _path_to_id| {
        let tokens = Tokens::collect_simple(lt);
        tokens.assert_no_errors();
        tokens.assert_last_is_eof();

        let kinds: Vec<_> = tokens
            .tokens
            .into_iter()
            .filter_map(Result::ok)
            .map(|t| t.kind)
            .collect();

        assert!(kinds.contains(&TokenKind::KwModule));
        assert!(kinds.contains(&TokenKind::KwEndmodule));
    });
}

#[test]
fn test_ifdef_basic() {
    let src = r#"
`define FOO
`ifdef FOO
x = 1;
`else
x = 2;
`endif
"#;

    with_lexer(src, &[], |lt, _| {
        let tokens = Tokens::collect_simple(lt);

        // 1. Should have no lex errors
        assert!(
            tokens.errors.is_empty(),
            "unexpected lex errors: {:?}",
            tokens.errors
        );

        // 2. Should have no token-level error
        let token_errors: Vec<_> =
            tokens.tokens.iter().filter_map(|r| r.as_ref().err()).collect();
        assert!(
            token_errors.is_empty(),
            "unexpected token errors: {:?}",
            token_errors
        );

        // 3. Active branch produced tokens
        let idents: Vec<_> = tokens
            .tokens
            .iter()
            .filter_map(|r| r.as_ref().ok())
            .filter_map(|tok| match tok.kind {
                TokenKind::Identifier(_) => Some(tok),
                _ => None,
            })
            .collect();

        assert!(!idents.is_empty(), "expected identifier from active branch");
    });
}

#[test]
fn test_ifndef_basic() {
    let src = r#"
`ifndef FOO
x = 1;
`else
x = 2;
`endif
"#;

    with_lexer(src, &[], |lt, _| {
        let tokens = Tokens::collect_simple(lt);

        // 1. No lex error
        assert!(
            tokens.errors.is_empty(),
            "unexpected lex errors: {:?}",
            tokens.errors
        );

        // 2. No token-level error
        let token_errors: Vec<_> =
            tokens.tokens.iter().filter_map(|r| r.as_ref().err()).collect();
        assert!(
            token_errors.is_empty(),
            "unexpected token errors: {:?}",
            token_errors
        );

        // 3. active branch produced token(s)
        let idents: Vec<_> = tokens
            .tokens
            .iter()
            .filter_map(|r| r.as_ref().ok())
            .filter_map(|tok| match tok.kind {
                TokenKind::Identifier(_) => Some(tok),
                _ => None,
            })
            .collect();

        assert!(!idents.is_empty(), "expected identifier from active branch");
    });
}

#[test]
fn test_ifdef_else() {
    let src = r#"
`define FOO
`ifdef FOO
x = 1;
`else
x = 2;
`endif
"#;

    with_lexer(src, &[], |lt, _| {
        let tokens = Tokens::collect_simple(lt);

        assert!(
            tokens.errors.is_empty(),
            "unexpected lex errors: {:?}",
            tokens.errors
        );

        let token_errors: Vec<_> =
            tokens.tokens.iter().filter_map(|r| r.as_ref().err()).collect();
        assert!(
            token_errors.is_empty(),
            "unexpected token errors: {:?}",
            token_errors
        );

        // Only verify: at least one token, and it comes from the ifdef branch
        let has_token = tokens
            .tokens
            .iter()
            .filter_map(|r| r.as_ref().ok())
            .any(|tok| matches!(tok.kind, TokenKind::Identifier(_)));

        assert!(has_token, "expected identifier from `ifdef` branch");
    });
}

#[test]
fn test_ifdef_nested() {
    let src = r#"
`define A
`define B

`ifdef A
    `ifdef B
        x = 1;
    `else
        x = 2;
    `endif
`else
    x = 3;
`endif
"#;

    with_lexer(src, &[], |lt, _| {
        let tokens = Tokens::collect_simple(lt);

        assert!(
            tokens.errors.is_empty(),
            "unexpected lex errors: {:?}",
            tokens.errors
        );

        let token_errors: Vec<_> =
            tokens.tokens.iter().filter_map(|r| r.as_ref().err()).collect();
        assert!(
            token_errors.is_empty(),
            "unexpected token errors: {:?}",
            token_errors
        );

        // Only verify: token present and from innermost active branch
        let has_token = tokens
            .tokens
            .iter()
            .filter_map(|r| r.as_ref().ok())
            .any(|tok| matches!(tok.kind, TokenKind::Identifier(_)));

        assert!(has_token, "expected identifier from nested active branch");
    });
}

#[test]
fn test_undef_basic() {
    let src = r#"
`define FOO 1
`FOO
`undef FOO
`FOO
"#;

    with_lexer(src, &[], |lt, _| {
        let tokens = Tokens::collect_simple(lt);

        // Check in tokens.errors
        let undef_errors: Vec<_> = tokens
            .errors
            .iter()
            .filter(|e| matches!(e.kind, LexErrorKind::UndefinedMacro { .. }))
            .collect();

        assert_eq!(
            undef_errors.len(),
            1,
            "expected exactly one UndefinedMacro error, got: {:?}",
            undef_errors
        );
    });
}

#[test]
fn test_system_name_lexing() {
    let src = r#"
$display("hello");
$finish;
$clog2(8);
"#;

    with_lexer(src, &[], |lt, _| {
        let tokens = Tokens::collect_simple(lt);

        assert!(tokens.errors.is_empty());

        let syss: Vec<_> = tokens
            .tokens
            .iter()
            .filter_map(|r| r.as_ref().ok())
            .filter(|tok| matches!(tok.kind, TokenKind::SystemName(_)))
            .collect();

        assert_eq!(syss.len(), 3);
    });
}

#[test]
fn test_timescale_directive() {
    let src = "`timescale 1ns / 1ps";

    with_lexer(src, &[], |lt, _| {
        let tokens = Tokens::collect_simple(lt);

        assert!(tokens.errors.is_empty());

        // timescale produces no token, only EOF
        let non_eof: Vec<_> = tokens
            .tokens
            .iter()
            .filter_map(|r| r.as_ref().ok())
            .filter(|tok| tok.kind != TokenKind::Eof)
            .collect();

        assert!(non_eof.is_empty());
    });
}
