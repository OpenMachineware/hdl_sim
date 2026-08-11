// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

use super::common::*;

#[test]
fn test_constraint_inside() {
    let src = r#"
    class C;
        rand bit [7:0] data;
        constraint c1 { data inside {[0:10], [20:30], 99}; }
    endclass
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}

#[test]
fn test_constraint_dist() {
    let src = r#"
    class C;
        rand bit [3:0] prio;
        constraint c2 { prio dist { 0 := 1, 1 := 3, [2:15] :/ 4 }; }
    endclass
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}

#[test]
fn test_constraint_implication() {
    let src = r#"
    class C;
        rand bit a, b;
        constraint c3 { a -> b == 1; }
    endclass
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}
