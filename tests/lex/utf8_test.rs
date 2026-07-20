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

        // 纯测试层校验：span的字节范围合法，且覆盖的字节是有效UTF-8
        let spans_ok = tokens
            .tokens
            .iter()
            .filter_map(|t| t.as_ref().ok())
            .all(|t| {
                // 基础合法性：start < end，且不超过源字符串长度
                if t.span.start >= t.span.end || t.span.end > src.len() {
                    return false;
                }
                // 验证span覆盖的字节是合法UTF-8
                let span_bytes = &src.as_bytes()[t.span.start..t.span.end];
                std::str::from_utf8(span_bytes).is_ok()
            });

        assert!(spans_ok, "Span invariant broken with UTF-8");
    });
}
