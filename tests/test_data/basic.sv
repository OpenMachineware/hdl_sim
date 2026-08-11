// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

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
