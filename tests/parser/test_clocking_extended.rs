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

use super::common::*;

#[test]
fn test_clocking_with_input_skew_only() {
    let src = r#"
    module m;
        clocking cb @(posedge clk);
            input #1step req;
            output gnt;
        endclocking
    endmodule
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}

#[test]
fn test_clocking_default_skew() {
    let src = r#"
    module m;
        clocking cb @(posedge clk);
            default input #1step output #0;
            input req;
            output gnt;
        endclocking
    endmodule
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}

#[test]
fn test_clocking_inout() {
    let src = r#"
    module m;
        clocking cb @(posedge clk);
            inout data;
        endclocking
    endmodule
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}

#[test]
fn test_clocking_with_default_value() {
    let src = r#"
    module m;
        clocking cb @(posedge clk);
            input req = 1'b0;
            output gnt = 1'b1;
        endclocking
    endmodule
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}
