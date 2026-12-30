`timescale 1ns/1ps
`include "cnn_multi.v"

module tb_cnn_multi_pipe;
    localparam WIDTH  = 16;
    localparam THRESH = 16'd256;

    reg clk = 1'b0;
    reg rst = 1'b1;
    reg [WIDTH-1:0] current_in = 16'd0;
    reg [WIDTH-1:0] pipe_curr_s1 = 16'd0;
    reg             pipe_valid_s1 = 1'b0;
    reg             pipe_valid_s2 = 1'b0;

    wire spike_out;
    wire [WIDTH-1:0] v_mem;

    always #5 clk = ~clk; // 100 MHz clock (10 ns period)

    aster_snn_lif_core #(.WIDTH(WIDTH), .THRESH(THRESH)) dut (
        .clk(clk),
        .rst(rst),
        .current_in(current_in),
        .spike_out(spike_out),
        .v_mem(v_mem)
    );

    // 2-stage pipeline metadata/valid tracking around DUT
    always @(posedge clk or posedge rst) begin
        if (rst) begin
            pipe_curr_s1  <= 16'd0;
            pipe_valid_s1 <= 1'b0;
            pipe_valid_s2 <= 1'b0;
        end else begin
            pipe_curr_s1  <= current_in;
            pipe_valid_s1 <= 1'b1;
            pipe_valid_s2 <= pipe_valid_s1;
        end
    end

    integer i;
    initial begin
        $dumpfile("cnn_multi_pipe.vcd");
        $dumpvars(0, tb_cnn_multi_pipe);

        #12 rst = 1'b0;

        for (i = 0; i < 20; i = i + 1) begin
            @(posedge clk);
            current_in <= (i % 4 == 0) ? 16'd180 : 16'd90;
            $display("t=%0t ns | curr_in=%0d | s1_curr=%0d | v_mem=%0d | spike=%0b | vld_s2=%0b",
                     $time, current_in, pipe_curr_s1, v_mem, spike_out, pipe_valid_s2);
        end

        #20 $finish;
    end
endmodule
