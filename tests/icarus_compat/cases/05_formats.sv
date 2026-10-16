// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jia Liu

module formats;
  reg [7:0] v = 8'b10100101;
  reg [15:0] big = 16'hbeef;
  reg [3:0] small = 4'h5;

  initial begin
    $display("d=%d h=%h b=%b o=%o", v, v, v, v);
    $display("big=%h", big);
    $display("small=%h", small);
    $display("v=%b", v);
    $finish;
  end
endmodule
