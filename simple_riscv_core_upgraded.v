`timescale 1ns / 1ps

module simple_riscv_core_upgraded (
    input  wire        clk,
    input  wire        rst_n,
    output reg  [31:0] imem_addr,
    input  wire [31:0] imem_rdata,
    output reg         dmem_we,
    output reg  [3:0]  dmem_wstrb,
    output reg  [31:0] dmem_addr,
    output reg  [31:0] dmem_wdata,
    input  wire [31:0] dmem_rdata
);
    reg [31:0] regs [0:31];
    reg [31:0] csr_mstatus, csr_mie, csr_mtvec, csr_mepc, csr_mcause;
    integer r;

    wire [31:0] instr  = imem_rdata;
    wire [6:0]  opcode = instr[6:0];
    wire [4:0]  rd     = instr[11:7];
    wire [2:0]  funct3 = instr[14:12];
    wire [4:0]  rs1    = instr[19:15];
    wire [4:0]  rs2    = instr[24:20];
    wire [6:0]  funct7 = instr[31:25];
    wire [11:0] csr_id = instr[31:20];

    wire [31:0] imm_i = {{20{instr[31]}}, instr[31:20]};
    wire [31:0] imm_s = {{20{instr[31]}}, instr[31:25], instr[11:7]};
    wire [31:0] imm_b = {{19{instr[31]}}, instr[31], instr[7], instr[30:25], instr[11:8], 1'b0};
    wire [31:0] imm_u = {instr[31:12], 12'b0};
    wire [31:0] imm_j = {{11{instr[31]}}, instr[31], instr[19:12], instr[20], instr[30:21], 1'b0};

    wire [31:0] v1 = (rs1 == 5'd0) ? 32'd0 : regs[rs1];
    wire [31:0] v2 = (rs2 == 5'd0) ? 32'd0 : regs[rs2];
    wire [63:0] mul_ss = $signed(v1) * $signed(v2);
    wire [63:0] mul_uu = v1 * v2;

    reg [31:0] alu_out;
    always @(*) begin
        case (opcode)
            7'b0110111: alu_out = imm_u;                  // LUI
            7'b0010111: alu_out = imem_addr + imm_u;      // AUIPC
            7'b0010011: begin                             // OP-IMM
                case (funct3)
                    3'b000: alu_out = v1 + imm_i;
                    3'b010: alu_out = ($signed(v1) < $signed(imm_i)) ? 32'd1 : 32'd0;
                    3'b011: alu_out = (v1 < imm_i) ? 32'd1 : 32'd0;
                    3'b100: alu_out = v1 ^ imm_i;
                    3'b110: alu_out = v1 | imm_i;
                    3'b111: alu_out = v1 & imm_i;
                    3'b001: alu_out = v1 << instr[24:20];
                    3'b101: alu_out = instr[30] ? ($signed(v1) >>> instr[24:20]) : (v1 >> instr[24:20]);
                    default: alu_out = 32'd0;
                endcase
            end
            7'b0110011: begin                             // OP (RV32I + RV32M)
                if (funct7 == 7'b0000001) begin
                    case (funct3)
                        3'b000: alu_out = mul_uu[31:0];                                                // MUL
                        3'b001: alu_out = mul_ss[63:32];                                               // MULH
                        3'b011: alu_out = mul_uu[63:32];                                               // MULHU
                        3'b100: alu_out = (v2 == 0) ? 32'hFFFF_FFFF : ($signed(v1) / $signed(v2));     // DIV
                        3'b101: alu_out = (v2 == 0) ? 32'hFFFF_FFFF : (v1 / v2);                       // DIVU
                        3'b110: alu_out = (v2 == 0) ? v1 : ($signed(v1) % $signed(v2));                // REM
                        3'b111: alu_out = (v2 == 0) ? v1 : (v1 % v2);                                  // REMU
                        default: alu_out = 32'd0;
                    endcase
                end else begin
                    case (funct3)
                        3'b000: alu_out = instr[30] ? (v1 - v2) : (v1 + v2);
                        3'b001: alu_out = v1 << v2[4:0];
                        3'b010: alu_out = ($signed(v1) < $signed(v2)) ? 32'd1 : 32'd0;
                        3'b011: alu_out = (v1 < v2) ? 32'd1 : 32'd0;
                        3'b100: alu_out = v1 ^ v2;
                        3'b101: alu_out = instr[30] ? ($signed(v1) >>> v2[4:0]) : (v1 >> v2[4:0]);
                        3'b110: alu_out = v1 | v2;
                        3'b111: alu_out = v1 & v2;
                        default: alu_out = 32'd0;
                    endcase
                end
            end
            default: alu_out = v1 + imm_i;
        endcase
    end

    reg take_branch;
    always @(*) begin
        case (funct3)
            3'b000: take_branch = (v1 == v2);
            3'b001: take_branch = (v1 != v2);
            3'b100: take_branch = ($signed(v1) < $signed(v2));
            3'b101: take_branch = ($signed(v1) >= $signed(v2));
            3'b110: take_branch = (v1 < v2);
            3'b111: take_branch = (v1 >= v2);
            default: take_branch = 1'b0;
        endcase
    end

    always @(*) begin
        dmem_we    = (opcode == 7'b0100011) && rst_n;
        dmem_addr  = (opcode == 7'b0100011) ? (v1 + imm_s) : (v1 + imm_i);
        dmem_wdata = v2 << (8 * dmem_addr[1:0]);
        case (funct3)
            3'b000:  dmem_wstrb = 4'b0001 << dmem_addr[1:0];
            3'b001:  dmem_wstrb = 4'b0011 << dmem_addr[1:0];
            default: dmem_wstrb = 4'b1111;
        endcase
    end

    wire [31:0] load_shifted = dmem_rdata >> (8 * dmem_addr[1:0]);
    reg  [31:0] load_val;
    always @(*) begin
        case (funct3)
            3'b000:  load_val = {{24{load_shifted[7]}}, load_shifted[7:0]};
            3'b001:  load_val = {{16{load_shifted[15]}}, load_shifted[15:0]};
            3'b100:  load_val = {24'd0, load_shifted[7:0]};
            3'b101:  load_val = {16'd0, load_shifted[15:0]};
            default: load_val = dmem_rdata;
        endcase
    end

    reg [31:0] csr_rdata;
    always @(*) begin
        case (csr_id)
            12'h300: csr_rdata = csr_mstatus;
            12'h304: csr_rdata = csr_mie;
            12'h305: csr_rdata = csr_mtvec;
            12'h341: csr_rdata = csr_mepc;
            12'h342: csr_rdata = csr_mcause;
            default: csr_rdata = 32'd0;
        endcase
    end

    wire [31:0] csr_wval = funct3[2] ? {27'd0, rs1} : v1;

    always @(posedge clk) begin
        if (!rst_n) begin
            imem_addr   <= 32'h0000_0000;
            csr_mstatus <= 32'd0;
            csr_mie     <= 32'd0;
            csr_mtvec   <= 32'd0;
            csr_mepc    <= 32'd0;
            csr_mcause  <= 32'd0;
            for (r = 0; r < 32; r = r + 1) regs[r] <= 32'd0;
        end else begin
            // CSR Write (SYSTEM opcode)
            if (opcode == 7'b1110011 && funct3 != 3'b000) begin
                case (csr_id)
                    12'h300: csr_mstatus <= (funct3[1:0] == 2'b01) ? csr_wval : (funct3[1:0] == 2'b10) ? (csr_mstatus | csr_wval) : (csr_mstatus & ~csr_wval);
                    12'h304: csr_mie     <= (funct3[1:0] == 2'b01) ? csr_wval : (funct3[1:0] == 2'b10) ? (csr_mie     | csr_wval) : (csr_mie     & ~csr_wval);
                    12'h305: csr_mtvec   <= (funct3[1:0] == 2'b01) ? csr_wval : (funct3[1:0] == 2'b10) ? (csr_mtvec   | csr_wval) : (csr_mtvec   & ~csr_wval);
                    12'h341: csr_mepc    <= (funct3[1:0] == 2'b01) ? csr_wval : (funct3[1:0] == 2'b10) ? (csr_mepc    | csr_wval) : (csr_mepc    & ~csr_wval);
                    12'h342: csr_mcause  <= (funct3[1:0] == 2'b01) ? csr_wval : (funct3[1:0] == 2'b10) ? (csr_mcause  | csr_wval) : (csr_mcause  & ~csr_wval);
                endcase
            end

            // Register Writeback
            if (rd != 5'd0) begin
                case (opcode)
                    7'b0110111, 7'b0010111, 7'b0010011, 7'b0110011: regs[rd] <= alu_out;
                    7'b0000011: regs[rd] <= load_val;
                    7'b1101111, 7'b1100111: regs[rd] <= imem_addr + 32'd4;
                    7'b1110011: if (funct3 != 3'b000) regs[rd] <= csr_rdata;
                endcase
            end

            // Next PC (with MRET support)
            if (opcode == 7'b1110011 && funct3 == 3'b000 && csr_id == 12'h302)
                imem_addr <= csr_mepc;
            else case (opcode)
                7'b1101111: imem_addr <= imem_addr + imm_j;
                7'b1100111: imem_addr <= (v1 + imm_i) & ~32'd1;
                7'b1100011: imem_addr <= take_branch ? (imem_addr + imm_b) : (imem_addr + 32'd4);
                default:    imem_addr <= imem_addr + 32'd4;
            endcase
        end
    end
endmodule
