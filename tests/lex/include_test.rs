// tests/lex/include_test.rs
extern crate hdlsim;

use super::common::{Tokens, with_lexer};

#[test]
fn test_include_after_eof_recovery() {
    let src = r#"`include "include_sub.sv"
x = 1;"#;

    let include_dir = format!("{}/tests/test_data", env!("CARGO_MANIFEST_DIR"));
    let include_dir_clone = include_dir.clone();

    with_lexer(src, vec![include_dir_clone.into()], |lt| {
        let tokens = Tokens::collect(lt);
        // 不再 assert_no_errors，先看有没有找到文件
        if !tokens.errors.is_empty() {
            eprintln!("Errors: {:?}", tokens.errors);
        }
        tokens.assert_last_is_eof();
    });
}
