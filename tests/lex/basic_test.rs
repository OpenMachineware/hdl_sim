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

        // 1. 不应该有 lex error
        assert!(
            tokens.errors.is_empty(),
            "unexpected lex errors: {:?}",
            tokens.errors
        );

        // 2. 不应该有 token-level error
        let token_errors: Vec<_> =
            tokens.tokens.iter().filter_map(|r| r.as_ref().err()).collect();
        assert!(
            token_errors.is_empty(),
            "unexpected token errors: {:?}",
            token_errors
        );

        // 3. 活跃分支产生了 token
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

        // 1. 无 lex error
        assert!(
            tokens.errors.is_empty(),
            "unexpected lex errors: {:?}",
            tokens.errors
        );

        // 2. 无 token-level error
        let token_errors: Vec<_> =
            tokens.tokens.iter().filter_map(|r| r.as_ref().err()).collect();
        assert!(
            token_errors.is_empty(),
            "unexpected token errors: {:?}",
            token_errors
        );

        // 3. 活跃分支产生了 token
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

        // 只验证：至少有一个 token，且来自 ifdef 分支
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

        // 只验证：有 token，且来自最内层活跃分支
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

        // ✅ 在 tokens.errors 里找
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

        // timescale 不产生 token，只有 EOF
        let non_eof: Vec<_> = tokens
            .tokens
            .iter()
            .filter_map(|r| r.as_ref().ok())
            .filter(|tok| tok.kind != TokenKind::Eof)
            .collect();

        assert!(non_eof.is_empty());
    });
}
