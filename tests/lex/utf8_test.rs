extern crate hdlsim;

use super::common::{Tokens, with_lexer};

#[test]
fn test_utf8_chinese_identifier_and_comment() {
    let src = r#"
module 顶层;
    reg [7:0] 数据;
    initial begin
        数据 <= 8'hFF;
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
fn test_utf8_multibyte_boundary() {
    let src = "reg [7:0] 数据 = \"😄\";";
    with_lexer(src, &[], |lt, _path_to_id| {
        let tokens = Tokens::collect_simple(lt);
        tokens.assert_no_errors();
        tokens.assert_last_is_eof();

        let spans_ok = tokens
            .tokens
            .iter()
            .filter_map(|t| t.as_ref().ok())
            .all(|t| t.has_valid_span());

        assert!(spans_ok, "Span invariant broken with UTF-8");
    });
}
