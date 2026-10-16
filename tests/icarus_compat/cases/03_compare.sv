// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jia Liu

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
