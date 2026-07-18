`define A 1
`define B `A
module top;
    reg y;
    initial begin
        y = `B;
    end
endmodule
