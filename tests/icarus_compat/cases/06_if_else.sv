// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jia Liu

module ifelse;
  reg [7:0] a = 8'd30;
  reg [7:0] b = 8'd12;
  reg [7:0] out;

  always_comb begin
    if (a > b) begin
      out = a;
    end else begin
      out = b;
    end
  end

  initial begin
    $display("out=%d", out);
    $display("a>b=%b", a > b);
    $finish;
  end
endmodule
