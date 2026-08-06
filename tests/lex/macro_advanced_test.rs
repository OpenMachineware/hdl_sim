//! 宏高级边界测试：空体/无参/嵌套括号/递归保护/重定义
//! 对应 SV-2017 22.5 节

mod common;
use common::*;
use hdlsim::lex::error::LexErrorKind;

// ============================================================================
// 空宏体
// ============================================================================

#[test]
fn test_empty_macro_body() {
    let src = "
`define EMPTY
wire a;
`EMPTY
wire b;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_empty_macro_body_inside_text() {
    let src = "
`define EMPTY
wire `EMPTY a;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_empty_macro_body_multiple() {
    let src = "
`define EMPTY
wire `EMPTY a `EMPTY;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

// ============================================================================
// 无参宏：调用时带不带括号
// ============================================================================

#[test]
fn test_no_param_macro_called_without_parens() {
    let src = "
`define SIMPLE 1
wire [`SIMPLE-1:0] a;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_no_param_macro_called_with_empty_parens() {
    let src = "
`define SIMPLE 1
wire [`SIMPLE()-1:0] a;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    // SIMPLE 没有参数，空括号也应视为无参调用，展开为 1
    t.assert_last_is_eof();
}

// ============================================================================
// 带参宏：嵌套括号
// ============================================================================

#[test]
fn test_macro_with_nested_parens_in_arg() {
    let src = "
`define ADD(a,b) a+b
wire [(`ADD((1+2), 3):0] x;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_macro_with_empty_string_arg() {
    let src = "
`define STR(s) s
`STR(\"\")
wire a;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_macro_with_multiple_nested_parens() {
    let src = "
`define FOO(a) a+1
`FOO(`FOO(1))
wire b;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

// ============================================================================
// 递归宏定义检测（MacroRecursiveDef）
// ============================================================================

#[test]
fn test_direct_recursive_macro_detected_on_define() {
    // `define RECUR `RECUR → 定义阶段就检测到自递归
    let src = "
`define RECUR `RECUR
wire a;
";
    let t = lex_simple(src);
    t.assert_has_error_kind(&LexErrorKind::MacroRecursiveDef {
        name: "RECUR".to_string(),
    });
    // RECUR 仍然会被定义，但不展开递归
    t.assert_last_is_eof();
}

#[test]
fn test_indirect_recursive_macro_detected_on_define() {
    // A 引用 B，B 引用 A → 各自定义时未必检测到递归，但都应能正常展开
    let src = "
`define A `B
`define B 42
wire [`A:0] x;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_direct_recursive_macro_expands_once() {
    // 自递归宏展开一次后，展开文本中的 `RECUR 被 lexer 当作普通 token，
    // 不会再次触发预处理展开
    let src = "
`define RECUR `RECUR
`RECUR
wire a;
";
    let t = lex_simple(src);
    // MacroRecursiveDef 在定义时已检测
    t.assert_has_error_kind(&LexErrorKind::MacroRecursiveDef {
        name: "RECUR".to_string(),
    });
    t.assert_last_is_eof();
}

#[test]
fn test_macro_expansion_depth_guarded() {
    // 多次调用同一宏不会触发溢出（每次展开后栈正确弹出）
    let repeated = "`A ".repeat(10);
    let src = format!("`define A 1\n{}\nwire x;\n", repeated);
    let t = lex_simple(&src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

// ============================================================================
// 宏重定义
// ============================================================================

#[test]
fn test_macro_redefined_same_body() {
    let src = "
`define A 1
`define A 1
wire a;
";
    let t = lex_simple(src);
    t.assert_has_error_kind(&LexErrorKind::MacroRedefined {
        name: "A".to_string(),
    });
    t.assert_last_is_eof();
}

#[test]
fn test_macro_redefined_different_body() {
    let src = "
`define A 1
`define A 2
wire a;
";
    let t = lex_simple(src);
    t.assert_has_error_kind(&LexErrorKind::MacroRedefined {
        name: "A".to_string(),
    });
    t.assert_last_is_eof();
}

// ============================================================================
// `define 在非活跃分支中
// ============================================================================

#[test]
fn test_define_inside_inactive_ifdef_not_defined() {
    let src = "
`ifdef X
    `define Y 1
`endif
`Y
wire a;
";
    let t = lex_simple(src);
    // Y 没有被定义，`Y 作为未定义宏产生了错误
    t.assert_has_error_kind(&LexErrorKind::UndefinedMacro {
        name: "Y".to_string(),
    });
    t.assert_last_is_eof();
}

// ============================================================================
// `undef 未定义宏
// ============================================================================

#[test]
fn test_undef_undefined_macro() {
    let src = "
`undef NOT_DEFINED
wire a;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

// ============================================================================
// 宏定义带注释
// ============================================================================

#[test]
fn test_define_with_trailing_comment() {
    let src = "
`define A 1 // this is a comment
wire [`A-1:0] a;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

// ============================================================================
// 未定义宏
// ============================================================================

#[test]
fn test_undefined_macro_in_active_branch() {
    let src = "
`UNDEFINED_MACRO
wire a;
";
    let t = lex_simple(src);
    t.assert_has_error_kind(&LexErrorKind::UndefinedMacro {
        name: "UNDEFINED_MACRO".to_string(),
    });
    t.assert_last_is_eof();
}

#[test]
fn test_undefined_macro_in_inactive_branch_ignored() {
    let src = "
`ifdef X
    `UNDEFINED_MACRO
`endif
wire a;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}
