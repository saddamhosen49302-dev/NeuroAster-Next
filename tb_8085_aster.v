`timescale 1ns / 1ps

module tb_8085_aster;
    reg clk = 1'b0;
    reg rst_n = 1'b0;
    always #160 clk = ~clk;

    wire [15:0] addr;
    wire [7:0]  data_out;
    wire        mem_we;
    wire        halted;

    reg [7:0] mem [0:65535];
    reg [7:0] prev_ppi_a = 8'h00;
    integer i;

    initial begin
        for (i = 0; i < 65536; i = i + 1)
            mem[i] = 8'h00;
        $display("[8085 TB] Loading assembled firmware: blink_8085.mem");
        $readmemh("blink_8085.mem", mem, 0, 1023);
        mem[16'h8120] = 8'h80;
    end

    always @(posedge clk) begin
        if (rst_n && mem_we) begin
            mem[addr] <= data_out;
            if (addr == 16'h8103)
                $display("[%0t ns] [8255A PPI CTRL] <= 0x%02h (Port A Output Mode)", $time, data_out);
            else if (addr == 16'h8100 && data_out !== prev_ppi_a) begin
                $display("[%0t ns] [8255A PORT A]   <= 0x%02h (LED Pin 5 = %b)", $time, data_out, data_out[5]);
                prev_ppi_a <= data_out;
            end else if (addr == 16'h8110)
                $display("[%0t ns] [8251A USART TX] <= 0x%02h (ADC/4 = %0d)", $time, data_out, data_out);
        end
    end

    cpu_8085 dut (
        .clk      (clk),
        .rst_n    (rst_n),
        .addr     (addr),
        .data_in  (mem[addr]),
        .data_out (data_out),
        .mem_we   (mem_we),
        .halted   (halted)
    );

    initial begin
        $dumpfile("i8085_aster_sim.vcd");
        $dumpvars(0, tb_8085_aster);

        #1000 rst_n = 1'b1;
        $display("[8085 TB] Reset released. Running Aster on Intel 8085A...");

        #25000000;
        $display("[8085 TB] Simulation complete. Final 8255A Port A = 0x%02h", mem[16'h8100]);
        $finish;
    end
endmodule
