// tests/lex/include.rs
//! `include 集成测试

use hdlsim::lex::TokenKind;

use std::fs;

#[test]
fn test_include_file() {
    // 创建测试文件
    let include_content = "wire include_wire;";
    fs::write("tests/fixtures/test_include.v", include_content).unwrap();

    let source = r#"
`include "test_include.v"
module top;
endmodule
"#;
    let tokens = super::token_kinds(source);

    assert!(tokens.contains(&TokenKind::Wire));
    assert!(tokens.contains(&TokenKind::Identifier("include_wire".to_string())));

    // 清理
    fs::remove_file("tests/fixtures/test_include.v").unwrap();
}
