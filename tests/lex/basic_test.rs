extern crate hdlsim;

use super::common::{Tokens, with_lexer};
use hdlsim::lex::token::TokenKind;

#[test]
fn test_basic_lex() {
    let src = r#"
module top;
    reg [7:0] data;
    wire [31:0] addr;
    initial begin
        data <= 8'hFF;
    end
endmodule
"#;

    with_lexer(src, &[], |lt, _path_to_id| {
        let tokens = Tokens::collect_simple(lt);
        tokens.assert_no_errors();
        tokens.assert_last_is_eof();

        let kinds: Vec<_> = tokens
            .tokens
            .into_iter()
            .filter_map(Result::ok)
            .map(|t| t.kind)
            .collect();

        assert!(kinds.contains(&TokenKind::KwModule));
        assert!(kinds.contains(&TokenKind::KwEndmodule));
    });
}
