module concat;
  reg [3:0] a = 4'ha;
  reg [3:0] b = 4'h5;

  initial begin
    $display("a=%h b=%h", a, b);
    $display("a|b=%h", a | b);
    $display("a&b=%h", a & b);
    $display("a^b=%h", a ^ b);
    $finish;
  end
endmodule
