module multidrive;
  reg [7:0] a = 8'h12;
  reg [7:0] b = 8'h34;

  initial begin
    $display("a=%h b=%h", a, b);
    $display("a|b=%h", a | b);
    $display("a&b=%h", a & b);
    $finish;
  end
endmodule
