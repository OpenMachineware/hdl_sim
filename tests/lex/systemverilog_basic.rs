// tests/lex/systemverilog_basic.rs
//! SystemVerilog 基础语法词法测试

use hdlsim::lex::TokenKind;

#[test]
fn test_sv_keywords() {
    let source = "class my_class; int data; endclass";
    let tokens = super::token_kinds(source);

    assert_eq!(tokens, vec![
        TokenKind::Class,
        TokenKind::Identifier("my_class".to_string()),
        TokenKind::Semicolon,
        TokenKind::Int,
        TokenKind::Identifier("data".to_string()),
        TokenKind::Semicolon,
        TokenKind::Endclass,
    ]);
}

#[test]
fn test_sv_interface() {
    let source = "interface bus_if; logic clk; endinterface";
    let tokens = super::token_kinds(source);

    assert_eq!(tokens, vec![
        TokenKind::Interface,
        TokenKind::Identifier("bus_if".to_string()),
        TokenKind::Semicolon,
        TokenKind::Logic,
        TokenKind::Identifier("clk".to_string()),
        TokenKind::Semicolon,
        TokenKind::Endinterface,
    ]);
}

#[test]
fn test_sv_always_blocks() {
    let source = "always_comb begin a = b; end";
    let tokens = super::token_kinds(source);

    assert!(tokens.contains(&TokenKind::AlwaysComb));
    assert!(tokens.contains(&TokenKind::Begin));
    assert!(tokens.contains(&TokenKind::End));
}

#[test]
fn test_sv_operators() {
    let source = "++ -- += -= *= /= %= &= |= ^= <<= >>= >>>= :: ** -> <- ==? !=? ##";
    let tokens = super::token_kinds(source);

    assert!(tokens.contains(&TokenKind::Inc));
    assert!(tokens.contains(&TokenKind::Dec));
    assert!(tokens.contains(&TokenKind::PlusEq));
    assert!(tokens.contains(&TokenKind::MinusEq));
    assert!(tokens.contains(&TokenKind::DoubleColon));
    assert!(tokens.contains(&TokenKind::DoubleStar));
    assert!(tokens.contains(&TokenKind::Arrow));
    assert!(tokens.contains(&TokenKind::ArrowEq));
    assert!(tokens.contains(&TokenKind::EqWild));
    assert!(tokens.contains(&TokenKind::NeqWild));
    assert!(tokens.contains(&TokenKind::DoubleHash));
}

#[test]
fn test_sv_covergroup() {
    let source = "covergroup cg @(posedge clk); coverpoint a; endgroup";
    let tokens = super::token_kinds(source);

    assert!(tokens.contains(&TokenKind::Covergroup));
    assert!(tokens.contains(&TokenKind::At));
    assert!(tokens.contains(&TokenKind::Coverpoint));
    assert!(tokens.contains(&TokenKind::Endgroup));
}

#[test]
fn test_sv_fill_literals() {
    let source = "'0 '1 'x 'z";
    let tokens = super::token_kinds(source);

    for token in tokens {
        assert!(matches!(token, TokenKind::LogicValue(_)));
    }
}
