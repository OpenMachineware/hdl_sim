// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jia Liu

module top;
    reg [7:0] data;
    wire [31:0] addr;

    initial begin
        data <= 8'hFF;
        addr <= 32'd1024;
    end

    always @(posedge clk) begin
        if (rst_n) begin
            data <= data + 1;
        end
    end
endmodule
