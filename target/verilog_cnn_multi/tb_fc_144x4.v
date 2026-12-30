`timescale 1ns/1ps
`include "fc_144x4.v"

module tb_fc_144x4;
    reg clk = 1'b0;
    reg rst = 1'b1;
    reg in_valid = 1'b0;
    reg in_start = 1'b0;
    reg in_last  = 1'b0;
    reg signed [15:0] in_data = 16'sd0;

    wire signed [31:0] out_0, out_1, out_2, out_3;
    wire out_valid;

    always #5 clk = ~clk;

    fc_144x4 #(
        .IN_DIM(144),
        .OUT_DIM(4),
        .SHIFT(8)
    ) dut (
        .clk(clk), .rst(rst),
        .in_valid(in_valid), .in_start(in_start), .in_last(in_last),
        .in_data(in_data),
        .out_0(out_0), .out_1(out_1), .out_2(out_2), .out_3(out_3),
        .out_valid(out_valid)
    );

    integer i;
    initial begin
        #12 rst = 1'b0;

        for (i = 0; i < 144; i = i + 1) begin
            @(posedge clk);
            in_valid <= 1'b1;
            in_start <= (i == 0);
            in_last  <= (i == 143);
            in_data  <= 16'sd100 + (i * 16'sd2);
        end

        @(posedge clk);
        in_valid <= 1'b0;
        in_start <= 1'b0;
        in_last  <= 1'b0;

        repeat (5) @(posedge clk);
        $finish;
    end

    always @(posedge clk) begin
        if (out_valid) begin
            $display("t=%0t | FC OUT: [%0d, %0d, %0d, %0d]",
                     $time, out_0, out_1, out_2, out_3);
        end
    end
endmodule
