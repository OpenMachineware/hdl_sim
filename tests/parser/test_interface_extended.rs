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
fn test_interface_with_modport() {
    let src = r#"
    interface my_if;
        logic req, gnt;
        modport master (output req, input gnt);
        modport slave (input req, output gnt);
    endinterface
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}

#[test]
fn test_interface_with_clocking_and_modport() {
    let src = r#"
    interface my_if;
        logic clk, req, gnt;
        clocking cb @(posedge clk);
            input gnt;
            output req;
        endclocking
        modport master (clocking cb, output req);
        modport slave (clocking cb);
    endinterface
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}

#[test]
fn test_interface_with_method() {
    let src = r#"
    interface my_if;
        logic data;
        task send(input logic [7:0] d);
            data = d;
        endtask
        function logic [7:0] recv();
            return data;
        endfunction
    endinterface
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}

#[test]
fn test_interface_parameterized() {
    let src = r#"
    interface my_if #(parameter WIDTH = 8);
        logic [WIDTH-1:0] data;
    endinterface
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}
