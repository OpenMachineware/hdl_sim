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

#[test]
fn test_undefined_macro_in_arg() {
    let src = r#"
`define ADD(a, b) (a + b)
x = `ADD(`UNDEF, 1);
"#;

    with_lexer(src, &[], |lt, _path_to_id| {
        let tokens = Tokens::collect_simple(lt);
        // no crash, normal exit
        tokens.assert_last_is_eof();
        // warning/error is fine, but must not panic
    });
}

#[test]
fn test_deep_nesting_exceeds_max_depth() {
    // Generate 200 levels of nested macro defs, far exceeding the
    // default max_expand_depth (typically 100 or 200)
    let mut defs = String::new();
    for i in 0..200 {
        defs.push_str(&format!("`define M{} `M{}\n", i, i + 1));
    }
    defs.push_str("`define M200 42\n");

    let src = format!("{}\nx = `M0;", defs);

    with_lexer(&src, &[], |lt, _path_to_id| {
        let tokens = Tokens::collect_simple(lt);
        // no crash, normal exit (either truncates with error, or
        // successfully expands)
        tokens.assert_last_is_eof();
    });
}
