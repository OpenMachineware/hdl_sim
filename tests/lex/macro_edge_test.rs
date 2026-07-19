extern crate hdlsim;

use super::common::{Tokens, with_lexer};

#[test]
fn test_undefined_macro_in_arg() {
    let src = r#"
`define ADD(a, b) (a + b)
x = `ADD(`UNDEF, 1);
"#;

    with_lexer(src, &[], |lt, _path_to_id| {
        let tokens = Tokens::collect_simple(lt);
        // 不崩、正常结束
        tokens.assert_last_is_eof();
        // 允许有 warning/error，但不能 panic
    });
}

#[test]
fn test_deep_nesting_exceeds_max_depth() {
    // 生成 200 层嵌套宏定义，远超默认的 max_expand_depth（通常是 100 或 200）
    let mut defs = String::new();
    for i in 0..200 {
        defs.push_str(&format!("`define M{} `M{}\n", i, i + 1));
    }
    defs.push_str("`define M200 42\n");

    let src = format!("{}\nx = `M0;", defs);

    with_lexer(&src, &[], |lt, _path_to_id| {
        let tokens = Tokens::collect_simple(lt);
        // 不崩、正常结束（要么截断报错，要么成功展开）
        tokens.assert_last_is_eof();
    });
}
