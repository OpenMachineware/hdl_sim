extern crate hdlsim;

use super::common::{Tokens, with_lexer};

#[test]
fn test_macro_simple() {
    let src = r#"
`define FOO 1 + 1
module top;
    reg x;
    initial begin
        x = `FOO;
    end
endmodule
"#;
    with_lexer(src, &[], |lt, _path_to_id| {
        let tokens = Tokens::collect_simple(lt);
        tokens.assert_no_errors();
        tokens.assert_last_is_eof();
    });
}

#[test]
fn test_macro_nested() {
    let src = r#"
`define A 1
`define B `A
module top;
    reg y;
    initial begin
        y = `B;
    end
endmodule
"#;
    with_lexer(src, &[], |lt, _path_to_id| {
        let tokens = Tokens::collect_simple(lt);
        tokens.assert_no_errors();
        tokens.assert_last_is_eof();
    });
}

#[test]
fn test_macro_recursion_guard() {
    let src = "`define A `A\nx = `A;";
    with_lexer(src, &[], |lt, _path_to_id| {
        let tokens = Tokens::collect_simple(lt);
        tokens.assert_last_is_eof();
        // 允许有错误，但不能死循环
    });
}
