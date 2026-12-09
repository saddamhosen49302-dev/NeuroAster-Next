`timescale 1ns / 1ps

module cpu_8085 (
    input  wire        clk,
    input  wire        rst_n,
    output reg  [15:0] addr,
    input  wire [7:0]  data_in,
    output reg  [7:0]  data_out,
    output reg         mem_we,
    output reg         halted
);
    reg [7:0]  A, B, C, D, E, H, L;
    reg        f_z, f_s, f_p, f_cy, f_ac;
    reg [15:0] PC, SP;

    reg [3:0]  state;
    reg [7:0]  op, imm1, imm2;
    reg [15:0] ea;

    localparam S_WAIT  = 4'd0,
               S_FETCH = 4'd1,
               S_IMM1W = 4'd2,
               S_IMM1  = 4'd3,
               S_IMM2W = 4'd4,
               S_IMM2  = 4'd5,
               S_MEMRW = 4'd6,
               S_MEMR  = 4'd7,
               S_MEMW  = 4'd8,
               S_STK1  = 4'd9,
               S_STK2W = 4'd10,
               S_STK2  = 4'd11;

    wire [7:0] flags = {f_s, f_z, 1'b0, f_ac, 1'b0, f_p, 1'b1, f_cy};

    function parity8(input [7:0] v);
        parity8 = ~(^v);
    endfunction

    task set_szp(input [7:0] v);
        begin
            f_z <= (v == 8'h00);
            f_s <= v[7];
            f_p <= parity8(v);
        end
    endtask

    function [7:0] get_reg(input [2:0] idx);
        case (idx)
            3'd0: get_reg = B;
            3'd1: get_reg = C;
            3'd2: get_reg = D;
            3'd3: get_reg = E;
            3'd4: get_reg = H;
            3'd5: get_reg = L;
            3'd7: get_reg = A;
            default: get_reg = 8'h00;
        endcase
    endfunction

    task set_reg(input [2:0] idx, input [7:0] val);
        case (idx)
            3'd0: B <= val;
            3'd1: C <= val;
            3'd2: D <= val;
            3'd3: E <= val;
            3'd4: H <= val;
            3'd5: L <= val;
            3'd7: A <= val;
        endcase
    endtask

    reg [8:0] tmp9;
    reg [7:0] res8;

    always @(posedge clk) begin
        if (!rst_n) begin
            A <= 0; B <= 0; C <= 0; D <= 0; E <= 0; H <= 0; L <= 0;
            f_z <= 0; f_s <= 0; f_p <= 0; f_cy <= 0; f_ac <= 0;
            PC <= 16'h0000;
            SP <= 16'hFFFF;
            addr <= 16'h0000;
            data_out <= 8'h00;
            mem_we <= 1'b0;
            halted <= 1'b0;
            state <= S_WAIT;
        end else if (!halted) begin
            mem_we <= 1'b0;
            case (state)
                S_WAIT: begin
                    addr  <= PC;
                    state <= S_FETCH;
                end

                S_FETCH: begin
                    op <= data_in;
                    PC <= PC + 16'd1;
                    case (data_in)
                        8'h00: begin state <= S_WAIT; end // NOP
                        8'h76: begin halted <= 1'b1; end  // HLT
                        8'hC9: begin                      // RET
                            addr  <= SP;
                            state <= S_MEMRW;
                        end
                        8'hF5: begin                      // PUSH PSW
                            addr     <= SP - 16'd1;
                            data_out <= A;
                            mem_we   <= 1'b1;
                            SP       <= SP - 16'd1;
                            state    <= S_STK1;
                        end
                        8'hF1: begin                      // POP PSW
                            addr  <= SP;
                            state <= S_MEMRW;
                        end
                        // 2-byte immediate
                        8'h06, 8'h0E, 8'h16, 8'h1E, 8'h26, 8'h2E, 8'h3E,
                        8'hC6, 8'hCE, 8'hD6, 8'hDE, 8'hE6, 8'hEE, 8'hF6, 8'hFE: begin
                            addr  <= PC + 16'd1;
                            state <= S_IMM1W;
                        end
                        // 3-byte immediate / address
                        8'h01, 8'h11, 8'h21, 8'h31,
                        8'h32, 8'h3A,
                        8'hC3, 8'hC2, 8'hCA, 8'hD2, 8'hDA,
                        8'hCD: begin
                            addr  <= PC + 16'd1;
                            state <= S_IMM1W;
                        end
                        default: begin
                            if (data_in[7:6] == 2'b01) begin
                                set_reg(data_in[5:3], get_reg(data_in[2:0]));
                            end else if (data_in[7:6] == 2'b10) begin
                                res8 = get_reg(data_in[2:0]);
                                case (data_in[5:3])
                                    3'd0: begin tmp9 = {1'b0, A} + {1'b0, res8}; A <= tmp9[7:0]; f_cy <= tmp9[8]; set_szp(tmp9[7:0]); end
                                    3'd2: begin tmp9 = {1'b0, A} - {1'b0, res8}; A <= tmp9[7:0]; f_cy <= tmp9[8]; set_szp(tmp9[7:0]); end
                                    3'd4: begin A <= A & res8; f_cy <= 1'b0; set_szp(A & res8); end
                                    3'd5: begin A <= A ^ res8; f_cy <= 1'b0; set_szp(A ^ res8); end
                                    3'd6: begin A <= A | res8; f_cy <= 1'b0; set_szp(A | res8); end
                                    3'd7: begin tmp9 = {1'b0, A} - {1'b0, res8}; f_cy <= tmp9[8]; set_szp(tmp9[7:0]); end
                                endcase
                            end else if (data_in[7:6] == 2'b00 && data_in[2:0] == 3'd4) begin
                                res8 = get_reg(data_in[5:3]) + 8'd1;
                                set_reg(data_in[5:3], res8);
                                set_szp(res8);
                            end else if (data_in[7:6] == 2'b00 && data_in[2:0] == 3'd5) begin
                                res8 = get_reg(data_in[5:3]) - 8'd1;
                                set_reg(data_in[5:3], res8);
                                set_szp(res8);
                            end
                            state <= S_WAIT;
                        end
                    endcase
                end

                S_IMM1W: begin state <= S_IMM1; end

                S_IMM1: begin
                    imm1 <= data_in;
                    PC   <= PC + 16'd1;
                    case (op)
                        8'h06, 8'h0E, 8'h16, 8'h1E, 8'h26, 8'h2E, 8'h3E: begin
                            set_reg(op[5:3], data_in);
                            state <= S_WAIT;
                        end
                        8'hC6: begin tmp9 = {1'b0, A} + {1'b0, data_in}; A <= tmp9[7:0]; f_cy <= tmp9[8]; set_szp(tmp9[7:0]); state <= S_WAIT; end
                        8'hD6: begin tmp9 = {1'b0, A} - {1'b0, data_in}; A <= tmp9[7:0]; f_cy <= tmp9[8]; set_szp(tmp9[7:0]); state <= S_WAIT; end
                        8'hE6: begin A <= A & data_in; f_cy <= 1'b0; set_szp(A & data_in); state <= S_WAIT; end
                        8'hF6: begin A <= A | data_in; f_cy <= 1'b0; set_szp(A | data_in); state <= S_WAIT; end
                        8'hFE: begin tmp9 = {1'b0, A} - {1'b0, data_in}; f_cy <= tmp9[8]; set_szp(tmp9[7:0]); state <= S_WAIT; end
                        default: begin
                            addr  <= PC + 16'd1;
                            state <= S_IMM2W;
                        end
                    endcase
                end

                S_IMM2W: begin state <= S_IMM2; end

                S_IMM2: begin
                    imm2 <= data_in;
                    PC   <= PC + 16'd1;
                    case (op)
                        8'h01: begin C <= imm1; B <= data_in; state <= S_WAIT; end
                        8'h11: begin E <= imm1; D <= data_in; state <= S_WAIT; end
                        8'h21: begin L <= imm1; H <= data_in; state <= S_WAIT; end
                        8'h31: begin SP <= {data_in, imm1};   state <= S_WAIT; end
                        8'h32: begin // STA
                            addr     <= {data_in, imm1};
                            data_out <= A;
                            mem_we   <= 1'b1;
                            state    <= S_MEMW;
                        end
                        8'h3A: begin // LDA
                            addr  <= {data_in, imm1};
                            state <= S_MEMRW;
                        end
                        8'hC3: begin PC <= {data_in, imm1}; state <= S_WAIT; end
                        8'hC2: begin if (!f_z)  PC <= {data_in, imm1}; state <= S_WAIT; end
                        8'hCA: begin if (f_z)   PC <= {data_in, imm1}; state <= S_WAIT; end
                        8'hD2: begin if (!f_cy) PC <= {data_in, imm1}; state <= S_WAIT; end
                        8'hDA: begin if (f_cy)  PC <= {data_in, imm1}; state <= S_WAIT; end
                        8'hCD: begin // CALL
                            ea       <= {data_in, imm1};
                            imm1     <= (PC + 16'd1) & 16'h00FF;
                            addr     <= SP - 16'd1;
                            data_out <= (PC + 16'd1) >> 8;
                            mem_we   <= 1'b1;
                            SP       <= SP - 16'd1;
                            state    <= S_STK1;
                        end
                        default: begin state <= S_WAIT; end
                    endcase
                end

                S_MEMRW: begin state <= S_MEMR; end

                S_MEMR: begin
                    case (op)
                        8'h3A: begin A <= data_in; state <= S_WAIT; end
                        8'hF1: begin
                            {f_s, f_z, f_ac, f_p, f_cy} <= {data_in[7], data_in[6], data_in[4], data_in[2], data_in[0]};
                            addr  <= SP + 16'd1;
                            SP    <= SP + 16'd1;
                            state <= S_STK2W;
                        end
                        8'hC9: begin
                            imm1  <= data_in;
                            addr  <= SP + 16'd1;
                            SP    <= SP + 16'd1;
                            state <= S_STK2W;
                        end
                        default: begin state <= S_WAIT; end
                    endcase
                end

                S_MEMW: begin state <= S_WAIT; end

                S_STK1: begin
                    state <= S_STK2W;
                end

                S_STK2W: begin
                    if (op == 8'hF5) begin
                        addr     <= SP - 16'd1;
                        data_out <= flags;
                        mem_we   <= 1'b1;
                        SP       <= SP - 16'd1;
                        state    <= S_MEMW;
                    end else if (op == 8'hCD) begin
                        addr     <= SP - 16'd1;
                        data_out <= imm1;
                        mem_we   <= 1'b1;
                        SP       <= SP - 16'd1;
                        PC       <= ea;
                        state    <= S_MEMW;
                    end else begin
                        state <= S_STK2;
                    end
                end

                S_STK2: begin
                    case (op)
                        8'hF1: begin
                            A     <= data_in;
                            SP    <= SP + 16'd1;
                            state <= S_WAIT;
                        end
                        8'hC9: begin
                            PC    <= {data_in, imm1};
                            SP    <= SP + 16'd1;
                            state <= S_WAIT;
                        end
                        default: begin state <= S_WAIT; end
                    endcase
                end
            endcase
        end
    end
endmodule
