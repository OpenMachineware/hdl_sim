// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jia Liu

module top;
  logic [7:0] a = 8'h0f;
  logic [7:0] b = 8'h3c;
  wire [7:0] out;
  assign out = a & b;
  initial begin
    $display("a=%h b=%h", a, b);
    $display("out=%h", out);
    $finish;
  end
endmodule
