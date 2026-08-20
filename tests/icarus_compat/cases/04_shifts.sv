module shifts;
  reg [7:0] a = 8'b10010110;
  reg [3:0] s = 4'd3;

  initial begin
    $display("a<<s=%b", a << s);
    $display("a>>s=%b", a >> s);
    $display("a<<<1=%b", a <<< 1);
    $display("a>>>2=%b", a >>> 2);
    $display("a<<1=%b", a << 1);
    $finish;
  end
endmodule
