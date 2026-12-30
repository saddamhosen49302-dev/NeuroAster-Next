`timescale 1ns/1ps

module argmax4 (
    input  wire               clk,
    input  wire               rst,
    input  wire               in_valid,
    input  wire signed [31:0] in_0,
    input  wire signed [31:0] in_1,
    input  wire signed [31:0] in_2,
    input  wire signed [31:0] in_3,
    output reg         [1:0]  pred_class,
    output reg  signed [31:0] max_val,
    output reg                out_valid
);
    reg signed [31:0] best_v;
    reg        [1:0]  best_c;

    always @(*) begin
        best_v = in_0;
        best_c = 2'd0;

        if (in_1 > best_v) begin
            best_v = in_1;
            best_c = 2'd1;
        end
        if (in_2 > best_v) begin
            best_v = in_2;
            best_c = 2'd2;
        end
        if (in_3 > best_v) begin
            best_v = in_3;
            best_c = 2'd3;
        end
    end

    always @(posedge clk) begin
        if (rst) begin
            pred_class <= 2'd0;
            max_val    <= 32'sd0;
            out_valid  <= 1'b0;
        end else begin
            out_valid <= in_valid;
            if (in_valid) begin
                pred_class <= best_c;
                max_val    <= best_v;
            end
        end
    end
endmodule
