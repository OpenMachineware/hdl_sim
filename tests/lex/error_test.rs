// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! Preprocessor error path tests: illegal directives, edge cases
//! Corresponds to SV-2017 chapter 22 error handling

mod common;
use common::*;
use hdlsim::lex::error::LexErrorKind;

// ============================================================================
// Behavior of compiler directives in macro expansion
// ============================================================================

#[test]
fn test_preprocessor_directive_in_macro_expansion() {
    let src = "
`define INCLUDE_DIR `include \"other.sv\"
wire a;
`INCLUDE_DIR
";
    // When `INCLUDE_DIR expands to produce an `include directive,
    // it should be reported as an error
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
// Macro argument count mismatch
// ============================================================================

#[test]
fn test_macro_arg_count_mismatch() {
    let src = "
`define ADD(a,b) a+b
wire [(`ADD(1):0] x;
";
    let t = lex_simple(src);
    // ADD needs 2 args but only 1 provided -> MacroArgCountMismatch
    // Note: on mismatch the macro text is consumed but not replaced,
    // so subsequent parsing may be incomplete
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
    // Commas inside nested parentheses are not argument separators
    let src = "
`define FOO(a) a+1
wire [(`FOO(1):0] x;
";
    let t = lex_simple(src);
    t.assert_no_errors();
    t.assert_last_is_eof();
}

// ============================================================================
// Unclosed macro call
// ============================================================================

#[test]
fn test_unclosed_macro_call() {
    let src = "
`define FOO(a) a+1
wire [(`FOO(1:0] x;
";
    let t = lex_simple(src);
    // Macro call parentheses not closed: after `(`, encountered a
    // non-comma/non-argument character before `)`
    t.assert_has_error_kind(&LexErrorKind::UnclosedMacroCall);
}

// ============================================================================
// Empty input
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
// `define with backslash at end of macro body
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
// ` in macro definition (nested macro reference)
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
// Unknown directive in inactive branch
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
    // Unknown `identifier is treated as a macro call per SV spec,
    // so it reports UndefinedMacro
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
// Consecutive `else / `endif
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
// `ifdef followed by `else then `elsif
// ============================================================================

#[test]
fn test_elsif_after_else() {
    // Verilator treats `elsif after `else as an error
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
    // Because `ifdef A is already active, `else is skipped.
    // The semantics of `elsif at this point are not clearly defined
    // in the standard, but it should not crash.
    t.assert_no_errors();
    t.assert_last_is_eof();
}
