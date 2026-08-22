// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu & HDLSim Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later
//
// This file is part of hdl_sim.
//
// hdl_sim is free software: you can redistribute it and/or modify
// it under the terms of the GNU Affero General Public License as
// published by the Free Software Foundation, either version 3 of
// the License, or (at your option) any later version.
//
// hdl_sim is also available under a commercial license.
// See COMMERCIAL-LICENSE.md for details.
// For commercial licensing inquiries, please contact the author.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
// GNU Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

extern crate hdlsim;

use super::common::{Tokens, with_lexer};
use hdlsim::{LexErrorKind, TokenKind};

#[test]
fn test_macro_simple() {
    let src = r#"
`define FOO 1 + 1
module top;
    reg x;
    initial begin
        x = `FOO;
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
fn test_macro_nested() {
    let src = r#"
`define A 1
`define B `A
module top;
    reg y;
    initial begin
        y = `B;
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
fn test_macro_recursion_guard() {
    let src = "`define A `A\nx = `A;";
    with_lexer(src, &[], |lt, _path_to_id| {
        let tokens = Tokens::collect_simple(lt);
        tokens.assert_last_is_eof();
        // Errors are allowed, but must not loop infinitely
    });
}

#[test]
fn test_undef_inside_inactive_branch() {
    let src = r#"
`define FOO 1

`ifdef UNDEFINED
    `undef FOO
`endif

`FOO
"#;

    with_lexer(src, &[], |lt, _| {
        let tokens = Tokens::collect_simple(lt);

        // 1. Should have no UndefinedMacro
        let undef_errors: Vec<_> = tokens
            .errors
            .iter()
            .filter(|e| matches!(e.kind, LexErrorKind::UndefinedMacro { .. }))
            .collect();

        assert!(
            undef_errors.is_empty(),
            "unexpected UndefinedMacro errors: {:?}",
            undef_errors
        );

        // 2. Should have expanded token (IntegerLiteral 1)
        let has_literal = tokens
            .tokens
            .iter()
            .filter_map(|r| r.as_ref().ok())
            .any(|tok| matches!(tok.kind, TokenKind::IntegerLiteral(_)));

        assert!(has_literal, "expected IntegerLiteral from active macro");
    });
}

#[test]
fn test_macro_redefinition_error() {
    let src = r#"
`define FOO 1
`define FOO 2
"#;

    with_lexer(src, &[], |lt, _| {
        let tokens = Tokens::collect_simple(lt);

        let redef_errors: Vec<_> = tokens
            .errors
            .iter()
            .filter(|e| matches!(e.kind, LexErrorKind::MacroRedefined { .. }))
            .collect();

        assert_eq!(
            redef_errors.len(),
            1,
            "expected exactly one MacroRedefined error, got: {:?}",
            redef_errors
        );
    });
}

#[test]
fn test_macro_argument_mismatch() {
    let src = r#"
`define ADD(a,b) a + b
`ADD(1)
"#;

    with_lexer(src, &[], |lt, _| {
        let tokens = Tokens::collect_simple(lt);

        let mismatch_errors: Vec<_> = tokens
            .errors
            .iter()
            .filter(|e| {
                matches!(e.kind, LexErrorKind::MacroArgCountMismatch { .. })
            })
            .collect();

        assert_eq!(
            mismatch_errors.len(),
            1,
            "expected exactly one MacroArgCountMismatch error, got: {:?}",
            mismatch_errors
        );

        // Optional: further assert field values
        if let LexErrorKind::MacroArgCountMismatch { expected, found, .. } =
            &mismatch_errors[0].kind
        {
            assert_eq!(*expected, 2);
            assert_eq!(*found, 1);
        }
    });
}
