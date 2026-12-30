`timescale 1ns/1ps

module cnn_conv_snn_chain #(
    parameter WEIGHT_DEPTH = 108, // 4*3*3*3
    parameter BIAS_DEPTH   = 4,   // 4 conv output channels
    parameter SHIFT        = 8,   // Q7.8 alignment (scale=256)
    parameter SNN_THRESH   = 32'sd16384
) (
    input  wire               clk,
    input  wire               rst,
    input  wire               in_valid,
    input  wire               acc_clear,
    input  wire signed [15:0] pixel_in,
    input  wire        [6:0]  w_addr,
    input  wire        [1:0]  ch_sel,      // output channel select (0..3) for b_conv
    output wire signed [31:0] mac_out,
    output wire signed [31:0] mac_biased,
    output wire signed [31:0] pool_out,
    output wire               pool_valid,
    output wire               spike_out
);
    // Load Q7.8 weights & biases exported from cnn_multi.onnx
    reg signed [15:0] w_conv_rom [0:WEIGHT_DEPTH-1];
    reg signed [15:0] b_conv_rom [0:BIAS_DEPTH-1];

    initial begin
        $readmemh("w_conv.hex", w_conv_rom);
        $readmemh("b_conv.hex", b_conv_rom);
    end

    wire signed [15:0] weight_in = w_conv_rom[w_addr];
    wire signed [15:0] bias_q    = b_conv_rom[ch_sel];

    // Align Q7.8 bias to the Q7.8 product domain (pixel_in * weight_in)
    wire signed [31:0] bias_scaled = {{16{bias_q[15]}}, bias_q} <<< SHIFT;

    // 1. Conv MAC stage
    reg signed [31:0] acc_reg;
    reg               acc_valid;

    always @(posedge clk) begin
        if (rst) begin
            acc_reg   <= 32'sd0;
            acc_valid <= 1'b0;
        end else begin
            acc_valid <= in_valid;
            if (in_valid) begin
                if (acc_clear)
                    acc_reg <= pixel_in * weight_in;
                else
                    acc_reg <= acc_reg + (pixel_in * weight_in);
            end
        end
    end

    assign mac_out    = acc_reg;
    assign mac_biased = acc_reg + bias_scaled;

    // 2. MaxPool 2x2 stage (operates on biased MAC output)
    reg signed [31:0] pool_max;
    reg        [1:0]  pool_cnt;
    reg signed [31:0] pool_out_r;
    reg               pool_valid_r;

    always @(posedge clk) begin
        if (rst) begin
            pool_max     <= 32'sd0;
            pool_cnt     <= 2'd0;
            pool_out_r   <= 32'sd0;
            pool_valid_r <= 1'b0;
        end else begin
            pool_valid_r <= 1'b0;
            if (acc_valid) begin
                if (pool_cnt == 2'd0) begin
                    pool_max <= mac_biased;
                    pool_cnt <= 2'd1;
                end else if (pool_cnt == 2'd3) begin
                    pool_out_r   <= (mac_biased > pool_max) ? mac_biased : pool_max;
                    pool_valid_r <= 1'b1;
                    pool_cnt     <= 2'd0;
                end else begin
                    if (mac_biased > pool_max)
                        pool_max <= mac_biased;
                    pool_cnt <= pool_cnt + 2'd1;
                end
            end
        end
    end

    assign pool_out   = pool_out_r;
    assign pool_valid = pool_valid_r;

    // 3. Simple LIF spike stage
    reg signed [31:0] v_mem;
    reg               spike_r;

    always @(posedge clk) begin
        if (rst) begin
            v_mem   <= 32'sd0;
            spike_r <= 1'b0;
        end else begin
            spike_r <= 1'b0;
            if (pool_valid_r) begin
                if ((v_mem + pool_out_r) >= SNN_THRESH) begin
                    v_mem   <= 32'sd0;
                    spike_r <= 1'b1;
                end else begin
                    v_mem <= (v_mem + pool_out_r) >>> 1; // leak factor 0.5
                end
            end
        end
    end

    assign spike_out = spike_r;
endmodule
