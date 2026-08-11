// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

use super::common::*;

#[test]
fn test_typedef_struct() {
    let src = r#"
    module m;
        typedef struct packed { logic valid; logic [7:0] data; } pkt_t;
    endmodule
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}

#[test]
fn test_typedef_enum() {
    let src = r#"
    module m;
        typedef enum { IDLE, READ, WRITE } state_t;
    endmodule
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}

#[test]
fn test_typedef_union() {
    let src = r#"
    module m;
        typedef union packed { logic [31:0] word; logic [3:0][7:0] bytes; } u_t;
    endmodule
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}

#[test]
fn test_typedef_with_params() {
    let src = r#"
    module m;
        typedef logic [7:0] bus_t;
    endmodule
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}
