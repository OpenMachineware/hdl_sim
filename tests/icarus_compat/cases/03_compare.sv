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

module compare;
  reg [7:0] a = 8'd10;
  reg [7:0] b = 8'd20;
  reg [7:0] c = 8'd10;

  initial begin
    $display("a==c %d", a == c);
    $display("a!=b %d", a != b);
    $display("a<b %d", a < b);
    $display("a>b %d", a > b);
    $display("a<=c %d", a <= c);
    $display("a>=b %d", a >= b);
    $display("max=%d", (a > b) ? a : b);
    $display("min=%d", (a < b) ? a : b);
    $finish;
  end
endmodule
