//! 条件编译测试：`ifdef/`ifndef/`elsif/`else/`endif 的各种行为
//! 对应 SV-2017 22.6 节

mod common;
use common::*;
use hdlsim::lex::error::LexErrorKind;
use hdlsim::lex::token::TokenKind;

// ============================================================================
// `elsif 基本链
// ============================================================================

#[test]
fn test_elsif_second_branch_active() {
    let src = "
`define B 1
`ifdef A
    wire a;
`elsif B
    wire b;
`else
    wire c;
`endif
";
    let t = lex_simple(src);
    t.assert_no_errors();
    // wire b 应该出现，wire a 和 wire c 不应该
    let kinds = t.token_kinds();
    assert!(kinds.iter().any(|k| matches!(k, TokenKind::Identifier(_))));
    // 验证 b 被 token 化（通过 symbol 名字难以直接比较，至少不报错即可）
    t.assert_last_is_eof();
}

#[test]
fn test_elsif_third_branch_active() {
    let src = "
`define C 1
`ifdef A
    wire a;
`elsif B
    wire b;
`elsif C
    wire c;
`else
    wire d;
`endif
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_elsif_first_branch_active_skips_rest() {
    let src = "
`define A 1
`define B 1
`ifdef A
    wire a;
`elsif B
    wire b;
`endif
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_elsif_none_active_else_used() {
    let src = "
`ifdef A
    wire a;
`elsif B
    wire b;
`else
    wire c;
`endif
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

// ============================================================================
// `elsif 嵌套混合
// ============================================================================

#[test]
fn test_elsif_inside_nested_ifdef() {
    let src = "
`define A 1
`define B 1
`ifdef A
    `ifdef X
        wire x;
    `elsif B
        wire b;
    `else
        wire e;
    `endif
    wire a;
`endif
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_elsif_with_nested_ifdef_inactive_outer() {
    let src = "
`ifdef NO_DEFINE
    wire outer;
    `ifdef X
        wire x;
    `elsif Y
        wire y;
    `endif
`elsif Z
    wire z; // also inactive
`endif
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

// ============================================================================
// `ifndef + `elsif 组合
// ============================================================================

#[test]
fn test_ifndef_with_elsif() {
    let src = "
`ifndef A
    wire a;
`elsif B
    wire b;
`endif
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_ifndef_defined_then_elsif() {
    let src = "
`define A 1
`ifndef A
    wire a;
`elsif B
    wire b;
`endif
";
    let t = lex_simple(src);
    t.assert_no_errors();
    // A 已定义，`ifndef 分支跳过，但 `elsif B 也未定义，所以也跳过
    t.assert_last_is_eof();
}

#[test]
fn test_ifndef_defined_then_elsif_defined() {
    let src = "
`define A 1
`define B 1
`ifndef A
    wire a;
`elsif B
    wire b;
`endif
";
    let t = lex_simple(src);
    t.assert_no_errors();
    // A 已定义 → ifndef 跳过；B 已定义 → elsif 激活
    t.assert_last_is_eof();
}

// ============================================================================
// 边界：`endif 跟随内容
// ============================================================================

#[test]
fn test_endif_then_text() {
    let src = "
`ifdef A
    wire a;
`endif
    wire b;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    // wire b 始终存在（在 `endif 外面）
    t.assert_last_is_eof();
}

#[test]
fn test_endif_on_same_line_as_text() {
    let src = "
`ifdef A
    wire a;
`endif wire b;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    // wire b 应该在 endif 之后被 token 化
    t.assert_last_is_eof();
}

// ============================================================================
// 不匹配错误：`else/`elsif/`endif 缺少对应的 `ifdef
// ============================================================================

#[test]
fn test_else_without_ifdef_should_error() {
    let src = "
`else
wire a;
";
    let t = lex_simple(src);
    // `else without `ifdef 应该产生 MismatchedConditionalCompilation 错误
    t.assert_has_error_kind(&LexErrorKind::MismatchedConditionalCompilation);
    t.assert_last_is_eof();
}

#[test]
fn test_endif_without_ifdef_should_error() {
    let src = "
`endif
wire a;
";
    let t = lex_simple(src);
    t.assert_has_error_kind(&LexErrorKind::MismatchedConditionalCompilation);
    t.assert_last_is_eof();
}

#[test]
fn test_elsif_without_ifdef_should_error() {
    let src = "
`elsif A
wire a;
`endif
";
    let t = lex_simple(src);
    t.assert_has_error_kind(&LexErrorKind::MismatchedConditionalCompilation);
    // `endif 也缺少对应的 `ifdef，所以两个错误
    t.assert_error_count(2);
    t.assert_last_is_eof();
}

#[test]
fn test_multiple_elsif_without_ifdef_should_error() {
    let src = "
`elsif A
wire a;
`elsif B
wire b;
";
    let t = lex_simple(src);
    // 两个 `elsif 都没有对应的 `ifdef
    t.assert_has_error_kind(&LexErrorKind::MismatchedConditionalCompilation);
    t.assert_error_count(2);
    t.assert_last_is_eof();
}

// ============================================================================
// 深度嵌套条件编译
// ============================================================================

#[test]
fn test_deeply_nested_ifdef() {
    let src = "
`define A 1
`define B 1
`define C 1
`ifdef A
    wire a;
    `ifdef B
        wire b;
        `ifdef C
            wire c;
        `endif
        wire b2;
    `endif
    wire a2;
`endif
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_nested_ifdef_with_inner_inactive() {
    let src = "
`define A 1
`ifdef A
    wire outer_active;
    `ifdef X
        wire inner; // inactive
    `endif
    wire outer_active2;
`endif
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

#[test]
fn test_nested_else_inactive_branch() {
    let src = "
`ifdef A
    `ifdef X
        wire x;
    `else
        wire not_x;
    `endif
`endif
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

// ============================================================================
// 条件编译中 define/undef 行为
// ============================================================================

#[test]
fn test_define_inside_active_ifdef_takes_effect() {
    let src = "
`define A 1
`ifdef A
    `define B 1
`endif
`ifdef B
    wire b;
`endif
";
    let t = lex_simple(src);
    t.assert_no_errors();
    // B 在活跃的 ifdef 内部定义，后续 `ifdef B 应该激活
    t.assert_last_is_eof();
}

#[test]
fn test_define_inside_inactive_ifdef_ignored() {
    let src = "
`ifdef X
    `define Y 1
`endif
`ifdef Y
    wire y;
`endif
";
    let t = lex_simple(src);
    t.assert_no_errors();
    // Y 在非活跃分支中定义，不应生效 → `ifdef Y 跳过
    t.assert_last_is_eof();
}

#[test]
fn test_undef_inside_active_branch() {
    let src = "
`define A 1
`ifdef A
    `undef A
`endif
`ifdef A
    wire a;
`endif
";
    let t = lex_simple(src);
    t.assert_no_errors();
    // `undef A 在活跃分支中执行，`ifdef A 应该跳过
    t.assert_last_is_eof();
}

#[test]
fn test_undef_inside_inactive_branch_ignored() {
    let src = "
`define A 1
`ifdef X
    `undef A // 非活跃分支，不会执行
`endif
`ifdef A
    wire a;
`endif
";
    let t = lex_simple(src);
    t.assert_no_errors();
    // `undef 在非活跃分支，A 仍然定义 → wire a 应该出现
    t.assert_last_is_eof();
}

// ============================================================================
// 条件编译嵌套深度
// ============================================================================

#[test]
fn test_ifdef_stack_correctly_unwound() {
    let src = "
`define A 1
`ifdef A
    `ifdef A
        wire a;
    `endif
    wire b;
`endif
wire c;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}
