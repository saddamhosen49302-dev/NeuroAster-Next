`timescale 1ns/1ps

module fc_144x4 #(
    parameter IN_DIM  = 144,
    parameter OUT_DIM = 4,
    parameter SHIFT   = 8   // Align Q7.8 weights (scale=256)
) (
    input  wire               clk,
    input  wire               rst,
    input  wire               in_valid,
    input  wire               in_start,   // 1 on index 0 of a new 144-vector
    input  wire               in_last,    // 1 on index 143
    input  wire signed [15:0] in_data,
    output reg  signed [31:0] out_0,
    output reg  signed [31:0] out_1,
    output reg  signed [31:0] out_2,
    output reg  signed [31:0] out_3,
    output reg                out_valid
);
    localparam W_DEPTH = IN_DIM * OUT_DIM; // 576

    reg signed [15:0] w_fc_rom [0:W_DEPTH-1];
    reg signed [15:0] b_fc_rom [0:OUT_DIM-1];

    initial begin
        $readmemh("w_fc.hex", w_fc_rom);
        $readmemh("b_fc.hex", b_fc_rom);
    end

    reg [$clog2(IN_DIM)-1:0] idx;
    reg signed [31:0] acc [0:OUT_DIM-1];

    wire [9:0] base_addr = (in_start ? 10'd0 : idx) * 10'd4;

    wire signed [31:0] prod0 = in_data * w_fc_rom[base_addr + 0];
    wire signed [31:0] prod1 = in_data * w_fc_rom[base_addr + 1];
    wire signed [31:0] prod2 = in_data * w_fc_rom[base_addr + 2];
    wire signed [31:0] prod3 = in_data * w_fc_rom[base_addr + 3];

    // Bias scaled to match Q7.8 product domain before SHIFT
    wire signed [31:0] bias0 = {{16{b_fc_rom[0][15]}}, b_fc_rom[0]} <<< SHIFT;
    wire signed [31:0] bias1 = {{16{b_fc_rom[1][15]}}, b_fc_rom[1]} <<< SHIFT;
    wire signed [31:0] bias2 = {{16{b_fc_rom[2][15]}}, b_fc_rom[2]} <<< SHIFT;
    wire signed [31:0] bias3 = {{16{b_fc_rom[3][15]}}, b_fc_rom[3]} <<< SHIFT;

    integer c;
    always @(posedge clk) begin
        if (rst) begin
            idx       <= 0;
            out_valid <= 1'b0;
            out_0     <= 32'sd0;
            out_1     <= 32'sd0;
            out_2     <= 32'sd0;
            out_3     <= 32'sd0;
            for (c = 0; c < OUT_DIM; c = c + 1)
                acc[c] <= 32'sd0;
        end else begin
            out_valid <= 1'b0;
            if (in_valid) begin
                if (in_start) begin
                    acc[0] <= prod0;
                    acc[1] <= prod1;
                    acc[2] <= prod2;
                    acc[3] <= prod3;
                    idx    <= 1;
                end else begin
                    acc[0] <= acc[0] + prod0;
                    acc[1] <= acc[1] + prod1;
                    acc[2] <= acc[2] + prod2;
                    acc[3] <= acc[3] + prod3;
                    idx    <= idx + 1'b1;
                end

                if (in_last) begin
                    out_0 <= ((in_start ? prod0 : (acc[0] + prod0)) + bias0) >>> SHIFT;
                    out_1 <= ((in_start ? prod1 : (acc[1] + prod1)) + bias1) >>> SHIFT;
                    out_2 <= ((in_start ? prod2 : (acc[2] + prod2)) + bias2) >>> SHIFT;
                    out_3 <= ((in_start ? prod3 : (acc[3] + prod3)) + bias3) >>> SHIFT;
                    out_valid <= 1'b1;
                    idx       <= 0;
                end
            end
        end
    end
endmodule
