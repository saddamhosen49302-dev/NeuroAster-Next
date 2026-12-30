`timescale 1ns/1ps
`include "fc_argmax_top.v"

module tb_fc_argmax_top;
    reg clk = 1'b0;
    reg rst = 1'b1;
    reg in_valid = 1'b0;
    reg in_start = 1'b0;
    reg in_last  = 1'b0;
    reg signed [15:0] in_data = 16'sd0;

    wire signed [31:0] fc_out_0, fc_out_1, fc_out_2, fc_out_3;
    wire fc_out_valid;
    wire [1:0] pred_class;
    wire signed [31:0] max_val;
    wire out_valid;

    always #5 clk = ~clk;

    fc_argmax_top #(
        .IN_DIM(144),
        .OUT_DIM(4),
        .SHIFT(8)
    ) dut (
        .clk(clk), .rst(rst),
        .in_valid(in_valid), .in_start(in_start), .in_last(in_last),
        .in_data(in_data),
        .fc_out_0(fc_out_0), .fc_out_1(fc_out_1),
        .fc_out_2(fc_out_2), .fc_out_3(fc_out_3),
        .fc_out_valid(fc_out_valid),
        .pred_class(pred_class), .max_val(max_val), .out_valid(out_valid)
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

        repeat (6) @(posedge clk);
        $finish;
    end

    always @(posedge clk) begin
        if (fc_out_valid) begin
            $display("t=%0t | FC OUT: [%0d, %0d, %0d, %0d]",
                     $time, fc_out_0, fc_out_1, fc_out_2, fc_out_3);
        end
        if (out_valid) begin
            $display("t=%0t | PRED_CLASS=%0d | MAX_VAL=%0d",
                     $time, pred_class, max_val);
        end
    end
endmodule
