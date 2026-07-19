// tests/lex/include_test.rs
extern crate hdlsim;

use super::common::{Tokens, with_lexer};

#[test]
fn test_include_after_eof_recovery_disk() {
    let src = r#"`include "include_sub.sv"
x = 1;"#;

    let include_dir = format!("{}/tests/test_data", env!("CARGO_MANIFEST_DIR"));
    let sub_path = format!("{}/include_sub.sv", include_dir);
    let include_sub_content = std::fs::read_to_string(&sub_path).unwrap();

    with_lexer(
        src,
        &[("include_sub.sv", &include_sub_content)],
        |lt, path_to_id| {
            let tokens = Tokens::collect(lt, |p| path_to_id.get(p).copied());
            tokens.assert_no_errors();
            tokens.assert_last_is_eof();
        },
    );
}

#[test]
fn test_include_after_eof_recovery_mem() {
    let src = r#"`include "include_sub.sv"
x = 1;"#;

    let include_sub_content = "y = 2;";

    with_lexer(
        src,
        &[("include_sub.sv", include_sub_content)],
        |lt, path_to_id| {
            let tokens = Tokens::collect(lt, |p| path_to_id.get(p).copied());
            tokens.assert_no_errors();
            tokens.assert_last_is_eof();
        },
    );
}
