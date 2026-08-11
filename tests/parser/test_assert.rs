// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

use super::common::*;

#[test]
fn test_assert_property() {
    let src = r#"
    module m;
        assert property (@(posedge clk) req |-> ack);
    endmodule
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}

#[test]
fn test_sequence_and_property_def() {
    let src = r#"
    module m;
        sequence s1; a && b; endsequence
        property p1; @(posedge clk) req |-> ack; endproperty
    endmodule
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}
