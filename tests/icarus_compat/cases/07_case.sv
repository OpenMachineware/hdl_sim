// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jia Liu

module case_stmt;
  reg [1:0] sel = 2'b10;
  reg [3:0] out;

  always_comb begin
    case (sel)
      2'b00: out = 4'd0;
      2'b01: out = 4'd1;
      2'b10: out = 4'd2;
      default: out = 4'hf;
    endcase
  end

  initial begin
    $display("sel=%b out=%d", sel, out);
    $finish;
  end
endmodule
