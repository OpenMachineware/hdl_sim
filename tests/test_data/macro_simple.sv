// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jia Liu

`define FOO 1 + 1
module top;
    reg x;
    initial begin
        x = `FOO;
    end
endmodule
