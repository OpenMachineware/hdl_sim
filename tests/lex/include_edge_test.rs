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
use hdlsim::LexErrorKind;

#[test]
fn test_empty_include_file() {
    let src = r#"`include "empty.sv"
x = 1;"#;

    with_lexer(src, &[("empty.sv", "")], |lt, path_to_id| {
        let tokens = Tokens::collect(lt, |p| path_to_id.get(p).copied());
        tokens.assert_no_errors();
        tokens.assert_last_is_eof();
    });
}

#[test]
fn test_nested_include_3levels() {
    // level1.sv -> level2.sv -> level3.sv -> "DEEP = 3;"
    let level3 = "DEEP = 3;";
    let level2 = "`include \"level3.sv\"\nMID = 2;";
    let level1 = "`include \"level2.sv\"\nTOP = 1;";

    let src = format!("`include \"level1.sv\"\nMAIN = 0;");

    with_lexer(
        &src,
        &[("level1.sv", level1), ("level2.sv", level2), ("level3.sv", level3)],
        |lt, path_to_id| {
            let tokens = Tokens::collect(lt, |p| path_to_id.get(p).copied());
            tokens.assert_no_errors();
            tokens.assert_last_is_eof();

            // verify all tokens have valid spans from different files
            let file_ids: std::collections::HashSet<_> = tokens
                .tokens
                .iter()
                .filter_map(|t| t.as_ref().ok())
                .map(|t| t.span.file)
                .collect();
            // expect at least 4 distinct file_ids
            // (main + level1 + level2 + level3)
            assert!(
                file_ids.len() >= 4,
                "Expected at least 4 different files, got {}",
                file_ids.len()
            );
        },
    );
}

#[test]
fn test_include_defines_then_uses_macro() {
    let defs = "`define WIDTH 32\n`define NAME top";
    let src = r#"
`include "defs.sv"
module `NAME;
    reg [`WIDTH-1:0] data;
endmodule
"#;

    with_lexer(src, &[("defs.sv", defs)], |lt, path_to_id| {
        let tokens = Tokens::collect(lt, |p| path_to_id.get(p).copied());
        tokens.assert_no_errors();
        tokens.assert_last_is_eof();

        // verify that expected token kinds appear after macro expansion
        let has_module = tokens.tokens.iter().any(|t| matches!(t, Ok(t) if t.kind == hdlsim::lex::token::TokenKind::KwModule));
        let has_reg = tokens.tokens.iter().any(|t| matches!(t, Ok(t) if t.kind == hdlsim::lex::token::TokenKind::KwReg));
        let has_endmodule = tokens.tokens.iter().any(|t| matches!(t, Ok(t) if t.kind == hdlsim::lex::token::TokenKind::KwEndmodule));

        assert!(has_module, "missing module keyword after macro expansion");
        assert!(has_reg, "missing reg keyword after macro expansion");
        assert!(
            has_endmodule,
            "missing endmodule keyword after macro expansion"
        );
    });
}

#[test]
fn test_include_path_with_parent_dir() {
    let src = r#"`include "../shared/defs.sv"
x = 1;"#;

    let defs_content = "parameter WIDTH = 8;";

    with_lexer(
        src,
        &[("../shared/defs.sv", defs_content)],
        |lt, path_to_id| {
            // resolver matches by raw path (registered with the same key)
            let tokens = Tokens::collect(lt, |p| path_to_id.get(p).copied());
            tokens.assert_no_errors();
            tokens.assert_last_is_eof();
        },
    );
}

#[test]
fn test_macro_expands_to_include() {
    let src = r#"
`define SUB `include "sub.sv"
x = 1;
`SUB
y = 2;
"#;

    with_lexer(src, &[("sub.sv", "z = 3;")], |lt, path_to_id| {
        let tokens = Tokens::collect(lt, |p| path_to_id.get(p).copied());

        // use Debug, don't touch Display
        for e in &tokens.errors {
            eprintln!("{:?}", e);
        }

        assert!(
            tokens.errors.iter().any(|e| matches!(
                e.kind,
                LexErrorKind::MacroExpandsToInclude { .. }
            )),
            "expected MacroExpandsToInclude fatal error"
        );
    });
}
