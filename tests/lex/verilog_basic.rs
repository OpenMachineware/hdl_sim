// tests/lex/verilog_basic.rs
//! Verilog 基础语法词法测试

use hdlsim::lex::TokenKind;
use hdlsim::lex::NumberKind;

#[test]
fn test_module_declaration() {
    let source = "module test; endmodule";
    let tokens = super::token_kinds(source);

    assert_eq!(tokens, vec![
        TokenKind::Module,
        TokenKind::Identifier("test".to_string()),
        TokenKind::Semicolon,
        TokenKind::Endmodule,
    ]);
}

#[test]
fn test_wire_and_reg() {
    let source = "wire a; reg b;";
    let tokens = super::token_kinds(source);

    assert_eq!(tokens, vec![
        TokenKind::Wire,
        TokenKind::Identifier("a".to_string()),
        TokenKind::Semicolon,
        TokenKind::Reg,
        TokenKind::Identifier("b".to_string()),
        TokenKind::Semicolon,
    ]);
}

#[test]
fn test_always_block() {
    let source = "always @(posedge clk) begin a <= b; end";
    let tokens = super::token_kinds(source);

    assert!(tokens.contains(&TokenKind::Always));
    assert!(tokens.contains(&TokenKind::At));
    assert!(tokens.contains(&TokenKind::LParen));
    assert!(tokens.contains(&TokenKind::Begin));
    assert!(tokens.contains(&TokenKind::End));
}

#[test]
fn test_numbers() {
    let source = "123 8'hFF 2'b10 16'habcd 3.14";
    let tokens = super::token_kinds(source);

    if let TokenKind::Number(num) = &tokens[0] {
        assert!(matches!(num, NumberKind::Decimal(_)));
    }

    if let TokenKind::Number(num) = &tokens[1] {
        assert!(matches!(num, NumberKind::Hex(_)));
    }

    if let TokenKind::Number(num) = &tokens[2] {
        assert!(matches!(num, NumberKind::Binary(_)));
    }
}

#[test]
fn test_comments() {
    let source = "module test; // this is a comment\nendmodule";
    let tokens = super::token_kinds(source);

    assert_eq!(tokens, vec![
        TokenKind::Module,
        TokenKind::Identifier("test".to_string()),
        TokenKind::Semicolon,
        TokenKind::Endmodule,
    ]);
}
