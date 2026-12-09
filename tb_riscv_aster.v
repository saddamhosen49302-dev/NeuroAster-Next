`timescale 1ns / 1ps

module tb_riscv_aster;

    // 1. Clock & Reset (50 MHz -> 20 ns period)
    reg clk = 1'b0;
    reg rst_n = 1'b0;
    always #10 clk = ~clk;

    // 2. Core Bus Interface Signals
    wire [31:0] imem_addr;
    wire [31:0] imem_rdata;
    wire        dmem_we;
    wire [3:0]  dmem_wstrb;
    wire [31:0] dmem_addr;
    wire [31:0] dmem_wdata;
    reg  [31:0] dmem_rdata;

    // SiFive Freedom E310 MMIO & CLINT State (matches hal_riscv.c)
    reg  [63:0] clint_mtime = 64'd0;          // 0x0200_BFF8
    reg  [31:0] gpio_dir    = 32'h0000_0000;  // 0x1001_2008
    reg  [31:0] gpio_out    = 32'h0000_0000;  // 0x1001_200C
    reg  [31:0] prev_gpio   = 32'h0000_0000;
    reg  [31:0] adc0_data   = 32'h0000_0290;  // 0x1001_6004 (656 -> 656/4 = 164 = 0xA4)

    // 3. Separate Code ROM (0x0000_0000) & Data/Stack SRAM (0x8000_0000)
    localparam MEM_WORDS = 16384; // 64 KB each
    reg [31:0] rom  [0:MEM_WORDS-1];
    reg [31:0] sram [0:MEM_WORDS-1];
    integer i;

    initial begin
        for (i = 0; i < MEM_WORDS; i = i + 1) begin
            rom[i]  = 32'h0000_0013; // NOP
            sram[i] = 32'h0000_0000;
        end
        $display("[TB] Loading firmware image: firmware.mem");
        $readmemh("firmware.mem", rom, 0, 263);
    end

    assign imem_rdata = rom[imem_addr[15:2]];

    // Advance CLINT mtime (1000 ticks/cycle -> 50 cycles = 1 ms @ 50 MHz)
    always @(posedge clk) begin
        if (!rst_n)
            clint_mtime <= 64'd0;
        else
            clint_mtime <= clint_mtime + 64'd1000;
    end

    // Memory-Mapped Peripheral, ROM & SRAM Read Mux
    always @(*) begin
        case (dmem_addr)
            32'h0200_BFF8: dmem_rdata = clint_mtime[31:0];
            32'h0200_BFFC: dmem_rdata = clint_mtime[63:32];
            32'h1001_2000: dmem_rdata = gpio_out; // GPIO_IN loopback
            32'h1001_2008: dmem_rdata = gpio_dir;
            32'h1001_200C: dmem_rdata = gpio_out;
            32'h1001_3000: dmem_rdata = 32'h0000_0000; // UART0_TXDATA ready
            32'h1001_6000: dmem_rdata = 32'h0000_0000; // ADC0_CTRL done
            32'h1001_6004: dmem_rdata = adc0_data;
            default: begin
                if (dmem_addr[31:28] == 4'h8)
                    dmem_rdata = sram[dmem_addr[15:2]];
                else
                    dmem_rdata = rom[dmem_addr[15:2]];
            end
        endcase
    end

    // Memory-Mapped Peripheral & SRAM Write
    always @(posedge clk) begin
        if (!rst_n) begin
            gpio_dir  <= 32'h0;
            gpio_out  <= 32'h0;
            prev_gpio <= 32'h0;
        end else if (dmem_we) begin
            case (dmem_addr)
                32'h1001_2008: begin
                    gpio_dir <= dmem_wdata;
                    $display("[%0t ns] [GPIO DIR] dir = 0x%08h (pin5_out=%b)",
                             $time, dmem_wdata, dmem_wdata[5]);
                end
                32'h1001_200C: begin
                    gpio_out <= dmem_wdata;
                    if (dmem_wdata !== prev_gpio) begin
                        $display("[%0t ns] [GPIO OUT] out = 0x%08h (LED pin5 = %b)",
                                 $time, dmem_wdata, dmem_wdata[5]);
                        prev_gpio <= dmem_wdata;
                    end
                end
                32'h1001_3000: begin
                    $display("[%0t ns] [UART0 TX] byte = 0x%02h (ADC/4 = %0d)",
                             $time, dmem_wdata[7:0], dmem_wdata[7:0]);
                    adc0_data <= adc0_data + 32'd16;
                end
                default: begin
                    if (dmem_addr[31:28] == 4'h8) begin
                        if (dmem_wstrb[0]) sram[dmem_addr[15:2]][ 7: 0] <= dmem_wdata[ 7: 0];
                        if (dmem_wstrb[1]) sram[dmem_addr[15:2]][15: 8] <= dmem_wdata[15: 8];
                        if (dmem_wstrb[2]) sram[dmem_addr[15:2]][23:16] <= dmem_wdata[23:16];
                        if (dmem_wstrb[3]) sram[dmem_addr[15:2]][31:24] <= dmem_wdata[31:24];
                    end
                end
            endcase
        end
    end

    // 4. DUT Instantiation
    simple_riscv_core_upgraded dut (
        .clk        (clk),
        .rst_n      (rst_n),
        .imem_addr  (imem_addr),
        .imem_rdata (imem_rdata),
        .dmem_we    (dmem_we),
        .dmem_wstrb (dmem_wstrb),
        .dmem_addr  (dmem_addr),
        .dmem_wdata (dmem_wdata),
        .dmem_rdata (dmem_rdata)
    );

    // 5. Simulation Control & VCD Waveform Dump
    initial begin
        $dumpfile("riscv_aster_sim.vcd");
        $dumpvars(0, tb_riscv_aster);

        #100 rst_n = 1'b1;
        $display("[TB] Reset released. Running Aster RV32IM firmware...");

        #1500000;
        $display("\n[TB] Simulation complete. Final GPIO = 0x%08h", gpio_out);
        $finish;
    end

endmodule
