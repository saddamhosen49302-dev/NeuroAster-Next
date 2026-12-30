`timescale 1ns/1ps
`include "cnn_conv_snn_chain.v"

module tb_cnn_conv_bias;
    reg clk = 1'b0;
    reg rst = 1'b1;
    reg in_valid = 1'b0;
    reg acc_clear = 1'b0;
    reg signed [15:0] pixel_in = 16'sd0;
    reg [6:0] w_addr = 7'd0;
    reg [1:0] ch_sel = 2'd0;

    wire signed [31:0] mac_out, mac_biased, pool_out;
    wire pool_valid, spike_out;

    always #5 clk = ~clk;

    cnn_conv_snn_chain #(
        .WEIGHT_DEPTH(108),
        .BIAS_DEPTH(4),
        .SHIFT(8),
        .SNN_THRESH(32'sd16384)
    ) dut (
        .clk(clk), .rst(rst),
        .in_valid(in_valid), .acc_clear(acc_clear),
        .pixel_in(pixel_in), .w_addr(w_addr), .ch_sel(ch_sel),
        .mac_out(mac_out), .mac_biased(mac_biased),
        .pool_out(pool_out), .pool_valid(pool_valid),
        .spike_out(spike_out)
    );

    integer ch, k;
    reg [1:0] ch_d;
    reg [6:0] w_d;
    reg valid_d;

    // 1-cycle delayed labels matching acc_reg timing
    always @(posedge clk) begin
        if (rst) begin
            valid_d <= 1'b0;
            ch_d    <= 2'd0;
            w_d     <= 7'd0;
        end else begin
            valid_d <= in_valid;
            ch_d    <= ch_sel;
            w_d     <= w_addr;
            if (valid_d) begin
                $display("CH=%0d | W_ADDR=%0d | MAC=%0d | MAC_BIASED=%0d",
                         ch_d, w_d, mac_out, mac_biased);
            end
        end
    end

    initial begin
        #12 rst = 1'b0;

        // Test all 4 output channels (ch=0..3), 4 weights each
        for (ch = 0; ch < 4; ch = ch + 1) begin
            for (k = 0; k < 4; k = k + 1) begin
                @(posedge clk);
                in_valid  <= 1'b1;
                acc_clear <= (k == 0);
                ch_sel    <= ch[1:0];
                w_addr    <= ch * 27 + k;
                pixel_in  <= 16'sd120 + (k * 16'sd15) + (ch * 16'sd10);
            end
        end

        @(posedge clk);
        in_valid  <= 1'b0;
        acc_clear <= 1'b0;

        repeat (4) @(posedge clk);
        $finish;
    end
endmodule
