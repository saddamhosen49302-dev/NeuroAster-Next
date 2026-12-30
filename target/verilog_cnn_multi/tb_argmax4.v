`timescale 1ns/1ps
`include "argmax4.v"

module tb_argmax4;
    reg clk = 1'b0;
    reg rst = 1'b1;
    reg in_valid = 1'b0;
    reg signed [31:0] in_0 = 0, in_1 = 0, in_2 = 0, in_3 = 0;

    wire [1:0] pred_class;
    wire signed [31:0] max_val;
    wire out_valid;

    always #5 clk = ~clk;

    argmax4 dut (
        .clk(clk), .rst(rst), .in_valid(in_valid),
        .in_0(in_0), .in_1(in_1), .in_2(in_2), .in_3(in_3),
        .pred_class(pred_class), .max_val(max_val), .out_valid(out_valid)
    );

    task run_vec(
        input signed [31:0] v0,
        input signed [31:0] v1,
        input signed [31:0] v2,
        input signed [31:0] v3
    );
        begin
            @(posedge clk);
            in_valid <= 1'b1;
            in_0 <= v0; in_1 <= v1; in_2 <= v2; in_3 <= v3;
            @(posedge clk);
            in_valid <= 1'b0;
            @(posedge clk);
        end
    endtask

    initial begin
        #12 rst = 1'b0;

        // 1. Verified fc_144x4.v output -> expect class 2, max 95
        run_vec(-32'sd125,  32'sd42,   32'sd95,  -32'sd96);
        // 2. All negative values -> expect class 3, max -10
        run_vec(-32'sd50,  -32'sd20,  -32'sd30,  -32'sd10);
        // 3. Tie case (class 0 and 2 both 77) -> expect class 0, max 77
        run_vec( 32'sd77,   32'sd12,   32'sd77,  -32'sd5);

        repeat (2) @(posedge clk);
        $finish;
    end

    always @(posedge clk) begin
        if (out_valid) begin
            $display("t=%0t | IN=[%0d, %0d, %0d, %0d] -> PRED_CLASS=%0d | MAX_VAL=%0d",
                     $time, in_0, in_1, in_2, in_3, pred_class, max_val);
        end
    end
endmodule
