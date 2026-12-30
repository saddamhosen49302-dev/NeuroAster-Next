`timescale 1ns/1ps
`include "fc_144x4.v"
`include "argmax4.v"

module fc_argmax_top #(
    parameter IN_DIM  = 144,
    parameter OUT_DIM = 4,
    parameter SHIFT   = 8
) (
    input  wire               clk,
    input  wire               rst,
    input  wire               in_valid,
    input  wire               in_start,
    input  wire               in_last,
    input  wire signed [15:0] in_data,
    output wire signed [31:0] fc_out_0,
    output wire signed [31:0] fc_out_1,
    output wire signed [31:0] fc_out_2,
    output wire signed [31:0] fc_out_3,
    output wire               fc_out_valid,
    output wire        [1:0]  pred_class,
    output wire signed [31:0] max_val,
    output wire               out_valid
);
    fc_144x4 #(
        .IN_DIM(IN_DIM),
        .OUT_DIM(OUT_DIM),
        .SHIFT(SHIFT)
    ) u_fc (
        .clk(clk),
        .rst(rst),
        .in_valid(in_valid),
        .in_start(in_start),
        .in_last(in_last),
        .in_data(in_data),
        .out_0(fc_out_0),
        .out_1(fc_out_1),
        .out_2(fc_out_2),
        .out_3(fc_out_3),
        .out_valid(fc_out_valid)
    );

    argmax4 u_argmax (
        .clk(clk),
        .rst(rst),
        .in_valid(fc_out_valid),
        .in_0(fc_out_0),
        .in_1(fc_out_1),
        .in_2(fc_out_2),
        .in_3(fc_out_3),
        .pred_class(pred_class),
        .max_val(max_val),
        .out_valid(out_valid)
    );
endmodule
