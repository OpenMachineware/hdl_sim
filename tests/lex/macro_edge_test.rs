// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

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
