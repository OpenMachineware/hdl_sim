// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jia Liu

`define A 1
`define B `A
module top;
    reg y;
    initial begin
        y = `B;
    end
endmodule
