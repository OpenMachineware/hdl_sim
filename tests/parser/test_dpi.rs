// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

use super::common::*;

#[test]
fn test_dpi_import() {
    let src = r#"
    module m;
        import "DPI-C" function int add(input int a, input int b);
        import "DPI-C" pure function void display(string s);
    endmodule
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}

#[test]
fn test_dpi_export() {
    let src = r#"
    module m;
        export "DPI-C" function my_func;
        export "DPI-C" my_task = c_my_task;
    endmodule
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}
