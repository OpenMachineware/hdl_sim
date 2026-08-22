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

module arithmetic;
  reg [7:0] a = 8'd25;
  reg [7:0] b = 8'd7;
  reg [7:0] c = 8'hf0;
  reg [7:0] d = 8'h0f;

  initial begin
    $display("a+b=%d", a + b);
    $display("a-b=%d", a - b);
    $display("a*b=%d", a * b);
    $display("a/b=%d", a / b);
    $display("a%%b=%d", a % b);
    $display("c&d=%h", c & d);
    $display("c|d=%h", c | d);
    $display("c^d=%h", c ^ d);
    $display("~c=%h", ~c);
    $finish;
  end
endmodule
