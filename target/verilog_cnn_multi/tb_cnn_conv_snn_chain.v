`timescale 1ns/1ps
`include "cnn_conv_snn_chain.v"

module tb_cnn_conv_snn_chain;
    localparam W_DEPTH = 108;
    localparam LIF_W   = 16;

    reg clk = 1'b0;
    reg rst = 1'b1;
    reg in_valid = 1'b0;
    reg acc_clear = 1'b1;
    reg signed [15:0] pixel_in = 16'sd0;
    reg [$clog2(W_DEPTH)-1:0] w_addr = 0;

    wire signed [31:0] acc_out;
    wire acc_valid;
    wire signed [31:0] pool_out;
    wire pool_valid;
    wire spike_out;
    wire [LIF_W-1:0] v_mem;

    always #5 clk = ~clk;

    cnn_conv_snn_chain #(
        .W_DEPTH(W_DEPTH),
        .LIF_W(LIF_W),
        .THRESH(16'd256),
        .SHIFT(8)
    ) dut (
        .clk(clk),
        .rst(rst),
        .in_valid(in_valid),
        .acc_clear(acc_clear),
        .pixel_in(pixel_in),
        .w_addr(w_addr),
        .acc_out(acc_out),
        .acc_valid(acc_valid),
        .pool_out(pool_out),
        .pool_valid(pool_valid),
        .spike_out(spike_out),
        .v_mem(v_mem)
    );

    integer i;
    initial begin
        $dumpfile("cnn_conv_snn_chain.vcd");
        $dumpvars(0, tb_cnn_conv_snn_chain);

        #12 rst = 1'b0;

        // 16 feature windows x 2 taps = 32 cycles (feeds 4x MaxPool-2x2 outputs)
        for (i = 0; i < 32; i = i + 1) begin
            @(posedge clk);
            in_valid  <= 1'b1;
            acc_clear <= (i % 2 == 0) ? 1'b1 : 1'b0;
            pixel_in  <= 16'sd400 + (i * 16'sd12);
            w_addr    <= i % W_DEPTH;
        end

        @(posedge clk);
        in_valid <= 1'b0;

        repeat (25) @(posedge clk);
        $finish;
    end

    always @(posedge clk) begin
        if (pool_valid || spike_out) begin
            $display("t=%0t | pool_valid=%0b pool_out=%0d | spike=%0b v_mem=%0d",
                     $time, pool_valid, pool_out, spike_out, v_mem);
        end
    end
endmodule
