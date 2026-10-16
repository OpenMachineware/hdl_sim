// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jia Liu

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
