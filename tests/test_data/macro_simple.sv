`define FOO 1 + 1
module top;
    reg x;
    initial begin
        x = `FOO;
    end
endmodule
