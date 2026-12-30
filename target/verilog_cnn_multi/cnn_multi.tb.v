`timescale 1ns/1ps
`include "cnn_multi.v"
module aster_auto_tb;
  reg clk = 0;
  reg rst_n = 0;
  always #5 clk = ~clk;
  initial begin
    $dumpfile("cnn_multi.vcd");
    $dumpvars(0, aster_auto_tb);
    #20 rst_n = 1;
    #200 $finish;
  end
endmodule
