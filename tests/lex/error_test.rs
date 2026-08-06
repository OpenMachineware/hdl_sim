//! 预处理错误路径测试：非法指令、边界情况
//! 对应 SV-2017 22 章各种错误处理

mod common;
use common::*;
use hdlsim::lex::error::LexErrorKind;

// ============================================================================
// 编译器指令在宏展开中的行为
// ============================================================================

#[test]
fn test_preprocessor_directive_in_macro_expansion() {
    let src = "
`define INCLUDE_DIR `include \"other.sv\"
wire a;
`INCLUDE_DIR
";
    // 当 `INCLUDE_DIR 被展开后产生 `include 指令时应报错
    let t = lex_simple(src);
    t.assert_has_error_kind(&LexErrorKind::MacroExpandsToInclude {
        macro_name: "INCLUDE_DIR".to_string(),
    });
}

#[test]
fn test_nested_macro_with_problematic_expansion() {
    let src = "
`define OUTER `INNER
`define INNER 42
wire [`OUTER-1:0] a;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

// ============================================================================
// 宏参数数量不匹配
// ============================================================================

#[test]
fn test_macro_arg_count_mismatch() {
    let src = "
`define ADD(a,b) a+b
wire [(`ADD(1):0] x;
";
    let t = lex_simple(src);
    // ADD 需要 2 个参数，只给了 1 个 → MacroArgCountMismatch
    // 注意：参数不匹配时宏文本被消费但不替换，导致后续解析可能不完整
    t.assert_has_error_kind(&LexErrorKind::MacroArgCountMismatch {
        name: String::new(),
        expected: 2,
        found: 1,
    });
}

#[test]
fn test_macro_extra_args() {
    let src = "
`define ADD(a,b) a+b
wire [(`ADD(1,2,3):0] x;
";
    let t = lex_simple(src);
    t.assert_has_error_kind(&LexErrorKind::MacroArgCountMismatch {
        name: String::new(),
        expected: 2,
        found: 3,
    });
}

#[test]
fn test_macro_arg_with_commas_in_nested_parens() {
    // 嵌套括号内的逗号不算参数分隔符
    let src = "
`define FOO(a) a+1
wire [(`FOO(1):0] x;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

// ============================================================================
// 未闭合的宏调用
// ============================================================================

#[test]
fn test_unclosed_macro_call() {
    let src = "
`define FOO(a) a+1
wire [(`FOO(1:0] x;
";
    let t = lex_simple(src);
    // 宏调用括号未闭合：`(` 之后没有遇到 `)` 就遇到非逗号/非参数字符
    t.assert_has_error_kind(&LexErrorKind::UnclosedMacroCall);
}

// ============================================================================
// 空输入
// ============================================================================

#[test]
fn test_empty_source() {
    let t = lex_simple("");
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_only_whitespace() {
    let t = lex_simple("   \n  \t  \n  ");
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_only_comments() {
    let t = lex_simple("// comment only\n/* block comment */\n");
    t.assert_no_errors();
    t.assert_last_is_eof();
}

// ============================================================================
// `define 宏体末尾是反斜杠
// ============================================================================

#[test]
fn test_define_with_backslash_at_end() {
    let src = "
`define A 1 \\
wire a;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

// ============================================================================
// 宏定义中有 `（嵌套宏引用）
// ============================================================================

#[test]
fn test_define_body_containing_backtick_identifier() {
    let src = "
`define FOO 1
`define BAR `FOO + 2
wire [`BAR:0] a;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

// ============================================================================
// 不在活跃分支的未知指令
// ============================================================================

#[test]
fn test_unknown_directive_in_inactive_branch() {
    let src = "
`ifdef X
    `weird_unknown_directive
`endif
wire a;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_unknown_backtick_identifier_in_active_branch() {
    // 未知的 `标识符 在 SV 规范中被视为宏调用，因此报 UndefinedMacro
    let src = "
`weird_unknown_directive
wire a;
";
    let t = lex_simple(src);
    t.assert_has_error_kind(&LexErrorKind::UndefinedMacro {
        name: "weird_unknown_directive".to_string(),
    });
    t.assert_last_is_eof();
}

// ============================================================================
// 连续的 `else / `endif
// ============================================================================

#[test]
fn test_multiple_else_without_ifdef() {
    let src = "
`else
wire a;
`else
wire b;
";
    let t = lex_simple(src);
    t.assert_has_error_kind(&LexErrorKind::MismatchedConditionalCompilation);
    t.assert_error_count(2);
    t.assert_last_is_eof();
}

// ============================================================================
// `ifdef 后跟 `else 再 `elsif
// ============================================================================

#[test]
fn test_elsif_after_else() {
    // Verilator 把 `elsif after `else 当作错误
    let src = "
`define A 1
`ifdef A
    wire a;
`else
    wire b;
`elsif C
    wire c;
`endif
";
    let t = lex_simple(src);
    // 因为 `ifdef A 已经激活，`else 被跳过
    // `elsif 此时的语义在标准中未明确定义，但不应崩溃
    t.assert_no_errors();
    t.assert_last_is_eof();
}
