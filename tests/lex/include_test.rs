// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

// tests/lex/include_test.rs
extern crate hdlsim;

use super::common::{Tokens, with_lexer};
use hdlsim::TokenKind;

#[test]
fn test_include_after_eof_recovery_disk() {
    let src = r#"`include "include_sub.sv"
x = 1;"#;

    let include_dir = format!("{}/tests/test_data", env!("CARGO_MANIFEST_DIR"));
    let sub_path = format!("{}/include_sub.sv", include_dir);
    let include_sub_content = std::fs::read_to_string(&sub_path).unwrap();

    with_lexer(
        src,
        &[("include_sub.sv", &include_sub_content)],
        |lt, path_to_id| {
            let tokens = Tokens::collect(lt, |p| path_to_id.get(p).copied());
            tokens.assert_no_errors();
            tokens.assert_last_is_eof();
        },
    );
}

#[test]
fn test_include_after_eof_recovery_mem() {
    let src = r#"`include "include_sub.sv"
x = 1;"#;

    let include_sub_content = "y = 2;";

    with_lexer(
        src,
        &[("include_sub.sv", include_sub_content)],
        |lt, path_to_id| {
            let tokens = Tokens::collect(lt, |p| path_to_id.get(p).copied());
            tokens.assert_no_errors();
            tokens.assert_last_is_eof();
        },
    );
}

#[test]
fn test_include_inside_inactive_branch() {
    let src = r#"
`ifdef UNDEFINED
    `include "this_file_does_not_exist.sv"
`endif
"#;

    with_lexer(src, &[], |lt, _| {
        let tokens = Tokens::collect_simple(lt);

        // 1. should have no errors
        assert!(
            tokens.errors.is_empty(),
            "unexpected errors in inactive include: {:?}",
            tokens.errors
        );

        // 2. should have no pending include
        // (if you expose pending_include, you can also assert)
        //
        // e.g.:
        // assert!(lt.pending_include.is_none());

        // 3. token stream should be empty (except EOF)
        let non_eof: Vec<_> = tokens
            .tokens
            .iter()
            .filter_map(|r| r.as_ref().ok())
            .filter(|tok| tok.kind != TokenKind::Eof)
            .collect();

        assert!(
            non_eof.is_empty(),
            "expected no tokens from inactive include branch"
        );
    });
}

#[test]
fn test_nested_include_and_macro() {
    let top = r#"
`define ENABLE_B 1

`include "sub.sv"

module top;
`B
endmodule
"#;

    let sub = r#"
`ifdef ENABLE_B
    `define B 1
`else
    `define B 0
`endif
"#;

    // minimal file parsing: top can parse sub
    with_lexer(top, &[("sub.sv", sub)], |lt, _| {
        let tokens = Tokens::collect_simple(lt);

        // 1. should have no errors
        assert!(
            tokens.errors.is_empty(),
            "unexpected errors: {:?}",
            tokens.errors
        );

        // 2. `B should expand to 1
        let has_one =
            tokens.tokens.iter().filter_map(|r| r.as_ref().ok()).any(|tok| {
                if let TokenKind::IntegerLiteral(iv) = &tok.kind {
                    iv.digits == "1"
                } else {
                    false
                }
            });

        assert!(has_one, "expected `B to expand to 1");
    });
}
