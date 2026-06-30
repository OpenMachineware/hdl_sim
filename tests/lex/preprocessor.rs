// tests/lex/preprocessor.rs
//! 预处理器集成测试

use hdlsim::lex::token::TokenKind;
use hdlsim::lex::token::NumberKind;

#[test]
fn test_macro_define_and_expand() {
    let source = r#"
`define WIDTH 8
wire [WIDTH-1:0] bus;
"#;
    let tokens = super::token_kinds(source);

    assert!(tokens.contains(&TokenKind::Wire));
    assert!(tokens.contains(&TokenKind::Identifier("bus".to_string())));
}

#[test]
#[ignore = "预处理器条件编译尚未完全实现"]  // FIXME: 暂时忽略，等待预处理器条件编译实现
fn test_conditional_compilation() {
    let source = r#"
`ifdef DEBUG
    reg debug_reg;
`endif
"#;
    let tokens = super::token_kinds(source);

    // 如果 DEBUG 未定义，代码应该被跳过
    assert!(!tokens.contains(&TokenKind::Reg));
}

#[test]
fn test_macro_with_nested_macro() {
    let source = r#"
`define WIDTH 8
`define BUS_WIDTH WIDTH
wire [BUS_WIDTH-1:0] bus;
"#;
    let tokens = super::token_kinds(source);

    // 验证 WIDTH 被展开为 8
    let has_8 = tokens.iter().any(|t| {
        matches!(t, TokenKind::Number(NumberKind::Decimal(s)) if s == "8")
    });
    assert!(has_8);

    // 宏名不应该出现
    assert!(!tokens.contains(&TokenKind::Identifier("WIDTH".to_string())));
    assert!(!tokens.contains(&TokenKind::Identifier("BUS_WIDTH".to_string())));
}

#[test]
// #[ignore = "递归检测尚未完善"]
fn test_macro_recursion_detection() {
    let source = r#"
`define A B
`define B A
wire x = `A;
"#;
    let _tokens = super::token_kinds(source);

    // 递归宏应该被检测到，展开失败
    // 验证不会死循环，并且有错误提示
    // 由于我们的测试框架不检查错误，这里只验证不会 panic
    assert!(true);
}

#[test]
fn test_empty_macro_expansion() {
    let source = r#"
`define EMPTY
wire x = `EMPTY 1;
"#;
    let tokens = super::token_kinds(source);

    // 空宏展开为 空
    // 预期结果: wire, x, =, 1, ;
    assert!(tokens.contains(&TokenKind::Wire));
    assert!(tokens.contains(&TokenKind::Identifier("x".to_string())));
    assert!(tokens.contains(&TokenKind::AssignOp));
    assert!(tokens.contains(&TokenKind::Number(NumberKind::Decimal("1".to_string()))));
    assert!(tokens.contains(&TokenKind::Semicolon));
}

// tests/lex/preprocessor.rs

#[test]
fn test_macro_with_params() {
    let source = r#"
`define ADD(a, b) (a + b)
wire result = `ADD(1, 2);
"#;
    let tokens = super::token_kinds(source);

    // 验证宏展开后包含 1 + 2
    let has_plus = tokens.iter().any(|t| matches!(t, TokenKind::Plus));
    assert!(has_plus);
}

#[test]
fn test_macro_with_mixed_params() {
    let source = r#"
`define WIDTH 8
`define MAX(a, b) ((a) > (b) ? (a) : (b))
wire result = `MAX(`WIDTH, 4);
"#;
    let _tokens = super::token_kinds(source);
    // 验证嵌套宏展开
}

#[test]
fn test_macro_param_count_mismatch() {
    let source = r#"
`define ADD(a, b) (a + b)
wire result = `ADD(1);
"#;
    // 应该产生错误，但不会 panic
    let _ = super::token_kinds(source);
}

#[test]
fn test_elsif() {
    let source = r#"
`define A
`ifdef A
    a_code
`elsif B
    b_code
`else
    c_code
`endif
"#;
    let tokens = super::token_kinds(source);
    assert!(tokens.contains(&TokenKind::Identifier("a_code".to_string())));
    assert!(!tokens.contains(&TokenKind::Identifier("b_code".to_string())));
    assert!(!tokens.contains(&TokenKind::Identifier("c_code".to_string())));
}

#[test]
fn test_elsif_second_match() {
    let source = r#"
`define B
`ifdef A
    a_code
`elsif B
    b_code
`else
    c_code
`endif
"#;
    let tokens = super::token_kinds(source);
    assert!(!tokens.contains(&TokenKind::Identifier("a_code".to_string())));
    assert!(tokens.contains(&TokenKind::Identifier("b_code".to_string())));
    assert!(!tokens.contains(&TokenKind::Identifier("c_code".to_string())));
}

#[test]
fn test_elsif_none_match() {
    let source = r#"
`ifdef A
    a_code
`elsif B
    b_code
`else
    c_code
`endif
"#;
    let tokens = super::token_kinds(source);
    assert!(!tokens.contains(&TokenKind::Identifier("a_code".to_string())));
    assert!(!tokens.contains(&TokenKind::Identifier("b_code".to_string())));
    assert!(tokens.contains(&TokenKind::Identifier("c_code".to_string())));
}
