extern crate hdlsim;

use super::common::{Tokens, with_lexer};
use hdlsim::{DroplessArena, FileRepo, LexToken, StringPool, SymbolPool};
use std::path::PathBuf;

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

    // 1. 创建 arena（关键！）
    let arena = DroplessArena::new();

    // 2. FileRepo
    let mut repo = FileRepo::new();
    let file_id = repo.add_file(PathBuf::from("test.sv"), src.into());

    // 3. StringPool + SymbolPool
    let mut string_pool = StringPool::new(&arena);
    let mut symbols = SymbolPool::new(&mut string_pool);

    // 4. LexToken
    let mut lt = LexToken::new(&repo, file_id, &mut symbols);

    // 5. 收集tokens
    let tokens = Tokens::collect_simple(&mut lt);
    tokens.assert_no_errors();
    tokens.assert_last_is_eof();

    // 6. 验证spans（用repo的真实内容，不是src）
    let file_content = repo.get_content(file_id);
    let file_bytes = file_content.as_bytes();

    let spans_ok =
        tokens.tokens.iter().filter_map(|t| t.as_ref().ok()).all(|t| {
            if t.span.start > t.span.end || t.span.end > file_bytes.len() {
                eprintln!(
                    "Span out of range: {:?}, file_len={}",
                    t.span,
                    file_bytes.len()
                );
                return false;
            }
            let span_bytes = &file_bytes[t.span.start..t.span.end];
            if std::str::from_utf8(span_bytes).is_err() {
                eprintln!(
                    "Invalid UTF-8 in span {:?}: {:?}",
                    t.span, span_bytes
                );
                return false;
            }
            true
        });

    assert!(spans_ok, "Span invariant broken with UTF-8");
}
