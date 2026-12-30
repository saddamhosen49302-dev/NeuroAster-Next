`timescale 1ns/1ps
`include "cnn_conv_pool_pipe.v"

module tb_conv_pool_pipe;
    reg clk = 1'b0;
    reg rst = 1'b1;

    reg                 in_valid = 1'b0;
    reg                 acc_clear = 1'b1;
    reg  signed [15:0]  pixel_in = 16'sd0;
    reg  signed [15:0]  weight_in = 16'sd0;

    wire signed [31:0]  acc_out;
    wire                acc_valid;

    // Treat each completed MAC accumulation as one feature value into MaxPool-2x2
    reg                 pool_in_valid;
    reg  signed [31:0]  pool_in_data;
    wire signed [31:0]  pool_out;
    wire                pool_valid;

    always #5 clk = ~clk;

    conv_mac_pipe #(.DATA_W(16), .ACC_W(32)) u_mac (
        .clk(clk), .rst(rst),
        .in_valid(in_valid), .acc_clear(acc_clear),
        .pixel_in(pixel_in), .weight_in(weight_in),
        .acc_out(acc_out), .out_valid(acc_valid)
    );

    maxpool2x2_pipe #(.DATA_W(32)) u_pool (
        .clk(clk), .rst(rst),
        .in_valid(pool_in_valid), .data_in(pool_in_data),
        .pool_out(pool_out), .pool_valid(pool_valid)
    );

    // Every 2nd acc_valid pulse (for a 2-tap MAC example) feeds pool
    reg mac_tap_toggle;
    always @(posedge clk or posedge rst) begin
        if (rst) begin
            mac_tap_toggle <= 1'b0;
            pool_in_valid  <= 1'b0;
            pool_in_data   <= 32'sd0;
        end else begin
            pool_in_valid <= 1'b0;
            if (acc_valid) begin
                mac_tap_toggle <= ~mac_tap_toggle;
                if (mac_tap_toggle) begin
                    pool_in_valid <= 1'b1;
                    pool_in_data  <= acc_out;
                end
            end
        end
    end

    integer k;
    initial begin
        $dumpfile("cnn_conv_pool_pipe.vcd");
        $dumpvars(0, tb_conv_pool_pipe);

        #12 rst = 1'b0;

        // 4 feature values x 2 MAC taps = 8 cycles
        for (k = 0; k < 8; k = k + 1) begin
            @(posedge clk);
            in_valid  <= 1'b1;
            acc_clear <= (k % 2 == 0) ? 1'b1 : 1'b0;
            pixel_in  <= 16'sd10 + k;
            weight_in <= 16'sd2;
        end

        @(posedge clk);
        in_valid <= 1'b0;

        repeat (15) @(posedge clk);
        if (pool_valid)
            $display("t=%0t | POOL_OUT=%0d", $time, pool_out);
        $finish;
    end

    always @(posedge clk) begin
        if (pool_valid)
            $display("t=%0t | pool_out=%0d", $time, pool_out);
    end
endmodule
