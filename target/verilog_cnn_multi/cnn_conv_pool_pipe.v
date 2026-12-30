`timescale 1ns/1ps

// 3-stage pipelined MAC unit for Conv layers (signed Q7.8 / INT16-friendly)
module conv_mac_pipe #(
    parameter DATA_W = 16,
    parameter ACC_W  = 32
)(
    input  wire                 clk,
    input  wire                 rst,
    input  wire                 in_valid,
    input  wire                 acc_clear,
    input  wire signed [DATA_W-1:0] pixel_in,
    input  wire signed [DATA_W-1:0] weight_in,
    output reg  signed [ACC_W-1:0]  acc_out,
    output reg                      out_valid
);
    reg signed [DATA_W-1:0] r_pix;
    reg signed [DATA_W-1:0] r_w;
    reg                     r_v1;
    reg                     r_clr1;

    wire signed [(2*DATA_W)-1:0] prod_w = r_pix * r_w;
    reg  signed [(2*DATA_W)-1:0] r_prod;
    reg                          r_v2;
    reg                          r_clr2;

    always @(posedge clk or posedge rst) begin
        if (rst) begin
            r_pix     <= 0;
            r_w       <= 0;
            r_v1      <= 1'b0;
            r_clr1    <= 1'b0;

            r_prod    <= 0;
            r_v2      <= 1'b0;
            r_clr2    <= 1'b0;

            acc_out   <= 0;
            out_valid <= 1'b0;
        end else begin
            // Stage 1: Latch operands
            r_pix     <= pixel_in;
            r_w       <= weight_in;
            r_v1      <= in_valid;
            r_clr1    <= acc_clear;

            // Stage 2: Register product
            r_prod    <= prod_w;
            r_v2      <= r_v1;
            r_clr2    <= r_clr1;

            // Stage 3: Accumulate
            out_valid <= r_v2;
            if (r_v2) begin
                if (r_clr2)
                    acc_out <= {{(ACC_W-(2*DATA_W)){r_prod[(2*DATA_W)-1]}}, r_prod};
                else
                    acc_out <= acc_out + {{(ACC_W-(2*DATA_W)){r_prod[(2*DATA_W)-1]}}, r_prod};
            end
        end
    end
endmodule

// Streaming 2x2 Max Pooling over valid feature-map samples
module maxpool2x2_pipe #(
    parameter DATA_W = 32
)(
    input  wire                      clk,
    input  wire                      rst,
    input  wire                      in_valid,
    input  wire signed [DATA_W-1:0]  data_in,
    output reg  signed [DATA_W-1:0]  pool_out,
    output reg                       pool_valid
);
    reg [1:0]               cnt;
    reg signed [DATA_W-1:0] max_val;

    always @(posedge clk or posedge rst) begin
        if (rst) begin
            cnt        <= 2'd0;
            max_val    <= 0;
            pool_out   <= 0;
            pool_valid <= 1'b0;
        end else begin
            pool_valid <= 1'b0;
            if (in_valid) begin
                if (cnt == 2'd0) begin
                    max_val <= data_in;
                    cnt     <= 2'd1;
                end else if (cnt == 2'd3) begin
                    pool_out   <= (data_in > max_val) ? data_in : max_val;
                    pool_valid <= 1'b1;
                    cnt        <= 2'd0;
                end else begin
                    if (data_in > max_val)
                        max_val <= data_in;
                    cnt <= cnt + 2'd1;
                end
            end
        end
    end
endmodule
