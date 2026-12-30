`timescale 1ns/1ps
`include "cnn_multi.v"
`include "cnn_conv_pool_pipe.v"

module cnn_conv_snn_chain #(
    parameter W_DEPTH = 108,
    parameter LIF_W   = 16,
    parameter THRESH  = 16'd256,
    parameter SHIFT   = 4
)(
    input  wire                 clk,
    input  wire                 rst,
    input  wire                 in_valid,
    input  wire                 acc_clear,
    input  wire signed [15:0]   pixel_in,
    input  wire [$clog2(W_DEPTH)-1:0] w_addr,
    output wire signed [31:0]   acc_out,
    output wire                 acc_valid,
    output wire signed [31:0]   pool_out,
    output wire                 pool_valid,
    output wire                 spike_out,
    output wire [LIF_W-1:0]     v_mem
);
    reg signed [15:0] w_rom [0:W_DEPTH-1];
    initial begin
        $readmemh("w_conv.hex", w_rom);
    end

    wire signed [15:0] weight_in = w_rom[w_addr];

    conv_mac_pipe #(.DATA_W(16), .ACC_W(32)) u_mac (
        .clk(clk),
        .rst(rst),
        .in_valid(in_valid),
        .acc_clear(acc_clear),
        .pixel_in(pixel_in),
        .weight_in(weight_in),
        .acc_out(acc_out),
        .out_valid(acc_valid)
    );

    maxpool2x2_pipe #(.DATA_W(32)) u_pool (
        .clk(clk),
        .rst(rst),
        .in_valid(acc_valid),
        .data_in(acc_out),
        .pool_out(pool_out),
        .pool_valid(pool_valid)
    );

    wire signed [31:0] scaled_pool = pool_out >>> SHIFT;
    wire [LIF_W-1:0] lif_current =
        (pool_valid == 1'b0) ? {LIF_W{1'b0}} :
        (scaled_pool < 0)    ? {LIF_W{1'b0}} :
        (scaled_pool > ((1 << (LIF_W-1)) - 1)) ? ((1 << (LIF_W-1)) - 1) :
        scaled_pool[LIF_W-1:0];

    aster_snn_lif_core #(.WIDTH(LIF_W), .THRESH(THRESH)) u_lif (
        .clk(clk),
        .rst(rst),
        .current_in(lif_current),
        .spike_out(spike_out),
        .v_mem(v_mem)
    );
endmodule
