from typing import List, Set
from avr_plc_codegen import (
    AssignStmt,
    BinOp,
    CallExpr,
    Expr,
    ExprStmt,
    FunctionDef,
    IfStmt,
    IntLit,
    LetStmt,
    PlcStCodegen,
    AvrCodegen,
    Program,
    ReturnStmt,
    Stmt,
    VarRef,
    WhileStmt,
)


class HostCCodegen:
    """Lowers AST into clean ISO C99 (.c) with print_int runtime helper."""

    def __init__(self) -> None:
        self.lines: List[str] = []
        self.indent = 0

    def emit(self, line: str = "") -> None:
        if not line:
            self.lines.append("")
            return
        self.lines.append(("    " * self.indent) + line)

    def generate(self, prog: Program) -> str:
        self.lines = []
        self.emit("#include <stdio.h>")
        self.emit("#include <stdint.h>")
        self.emit("")
        self.emit("static int32_t print_int(int32_t v) {")
        self.emit('    printf("%d\\n", (int)v);')
        self.emit("    return v;")
        self.emit("}")
        self.emit("")

        for fn in prog.functions:
            if fn.name != "main":
                params = ", ".join(f"int32_t {p}" for p in fn.params) or "void"
                self.emit(f"int32_t {fn.name}({params});")
        self.emit("")

        for fn in prog.functions:
            self.gen_function(fn)
            self.emit("")

        return "\n".join(self.lines).strip() + "\n"

    def gen_function(self, fn: FunctionDef) -> None:
        if fn.name == "main":
            self.emit("int main(void) {")
        else:
            params = ", ".join(f"int32_t {p}" for p in fn.params) or "void"
            self.emit(f"int32_t {fn.name}({params}) {{")
        self.indent += 1
        for stmt in fn.body:
            self.gen_stmt(stmt)
        self.indent -= 1
        self.emit("}")

    def gen_stmt(self, stmt: Stmt) -> None:
        if isinstance(stmt, LetStmt):
            self.emit(f"int32_t {stmt.name} = {self.gen_expr(stmt.init)};")
        elif isinstance(stmt, AssignStmt):
            self.emit(f"{stmt.name} = {self.gen_expr(stmt.value)};")
        elif isinstance(stmt, ExprStmt):
            self.emit(f"(void){self.gen_expr(stmt.expr)};")
        elif isinstance(stmt, ReturnStmt):
            val = self.gen_expr(stmt.value) if stmt.value is not None else "0"
            self.emit(f"return {val};")
        elif isinstance(stmt, IfStmt):
            self.emit(f"if ({self.gen_expr(stmt.cond)}) {{")
            self.indent += 1
            for s in stmt.then_body:
                self.gen_stmt(s)
            self.indent -= 1
            if stmt.else_body:
                self.emit("} else {")
                self.indent += 1
                for s in stmt.else_body:
                    self.gen_stmt(s)
                self.indent -= 1
            self.emit("}")
        elif isinstance(stmt, WhileStmt):
            self.emit(f"while ({self.gen_expr(stmt.cond)}) {{")
            self.indent += 1
            for s in stmt.body:
                self.gen_stmt(s)
            self.indent -= 1
            self.emit("}")

    def gen_expr(self, expr: Expr) -> str:
        if isinstance(expr, IntLit):
            return str(expr.value)
        if isinstance(expr, VarRef):
            return expr.name
        if isinstance(expr, BinOp):
            return f"({self.gen_expr(expr.left)} {expr.op} {self.gen_expr(expr.right)})"
        if isinstance(expr, CallExpr):
            args = ", ".join(self.gen_expr(a) for a in expr.args)
            return f"{expr.func}({args})"
        return "0"


class WasmWatCodegen:
    """Lowers AST into WebAssembly Text Format (.wat)."""

    def __init__(self) -> None:
        self.lines: List[str] = []
        self.indent = 0
        self.counter = 0

    def emit(self, line: str) -> None:
        self.lines.append(("  " * self.indent) + line)

    def collect_locals(self, fn: FunctionDef) -> List[str]:
        seen: Set[str] = set(fn.params)
        out: List[str] = []

        def walk(stmts: List[Stmt]) -> None:
            for s in stmts:
                if isinstance(s, LetStmt) and s.name not in seen:
                    seen.add(s.name)
                    out.append(s.name)
                elif isinstance(s, IfStmt):
                    walk(s.then_body)
                    walk(s.else_body)
                elif isinstance(s, WhileStmt):
                    walk(s.body)

        walk(fn.body)
        return out

    def generate(self, prog: Program) -> str:
        self.lines = []
        self.indent = 0
        self.emit("(module")
        self.indent += 1
        self.emit('(import "env" "print_int" (func $print_int (param i32) (result i32)))')

        for fn in prog.functions:
            self.gen_function(fn)

        self.indent -= 1
        self.emit(")")
        return "\n".join(self.lines).strip() + "\n"

    def gen_function(self, fn: FunctionDef) -> None:
        params = " ".join(f"(param ${p} i32)" for p in fn.params)
        export_part = f'(export "{fn.name}") ' if fn.name == "main" else ""
        header = f"(func ${fn.name} {export_part}{params} (result i32)".replace("  ", " ")
        self.emit(header)
        self.indent += 1
        for loc in self.collect_locals(fn):
            self.emit(f"(local ${loc} i32)")
        for stmt in fn.body:
            self.gen_stmt(stmt)
        self.emit("(i32.const 0)")
        self.indent -= 1
        self.emit(")")

    def gen_stmt(self, stmt: Stmt) -> None:
        if isinstance(stmt, LetStmt):
            self.emit(f"(local.set ${stmt.name} {self.gen_expr(stmt.init)})")
        elif isinstance(stmt, AssignStmt):
            self.emit(f"(local.set ${stmt.name} {self.gen_expr(stmt.value)})")
        elif isinstance(stmt, ExprStmt):
            self.emit(f"(drop {self.gen_expr(stmt.expr)})")
        elif isinstance(stmt, ReturnStmt):
            val = self.gen_expr(stmt.value) if stmt.value is not None else "(i32.const 0)"
            self.emit(f"(return {val})")
        elif isinstance(stmt, IfStmt):
            self.emit(f"(if {self.gen_expr(stmt.cond)}")
            self.indent += 1
            self.emit("(then")
            self.indent += 1
            for s in stmt.then_body:
                self.gen_stmt(s)
            self.indent -= 1
            self.emit(")")
            if stmt.else_body:
                self.emit("(else")
                self.indent += 1
                for s in stmt.else_body:
                    self.gen_stmt(s)
                self.indent -= 1
                self.emit(")")
            self.indent -= 1
            self.emit(")")
        elif isinstance(stmt, WhileStmt):
            self.counter += 1
            blk = f"$exit_{self.counter}"
            lp = f"$loop_{self.counter}"
            self.emit(f"(block {blk}")
            self.indent += 1
            self.emit(f"(loop {lp}")
            self.indent += 1
            self.emit(f"(br_if {blk} (i32.eqz {self.gen_expr(stmt.cond)}))")
            for s in stmt.body:
                self.gen_stmt(s)
            self.emit(f"(br {lp})")
            self.indent -= 1
            self.emit(")")
            self.indent -= 1
            self.emit(")")

    def gen_expr(self, expr: Expr) -> str:
        if isinstance(expr, IntLit):
            return f"(i32.const {expr.value})"
        if isinstance(expr, VarRef):
            return f"(local.get ${expr.name})"
        if isinstance(expr, BinOp):
            wat_ops = {
                "+": "i32.add",
                "-": "i32.sub",
                "*": "i32.mul",
                "<": "i32.lt_s",
                "<=": "i32.le_s",
                ">": "i32.gt_s",
                ">=": "i32.ge_s",
                "==": "i32.eq",
                "!=": "i32.ne",
            }
            op = wat_ops[expr.op]
            return f"({op} {self.gen_expr(expr.left)} {self.gen_expr(expr.right)})"
        if isinstance(expr, CallExpr):
            args = " ".join(self.gen_expr(a) for a in expr.args)
            return f"(call ${expr.func} {args})".strip()
        return "(i32.const 0)"


class VerilogCodegen:
    """Lowers AST into synthesizable RTL Verilog (.v) with FSM loop execution."""

    def __init__(self) -> None:
        self.lines: List[str] = []
        self.indent = 0

    def emit(self, line: str = "") -> None:
        if not line:
            self.lines.append("")
            return
        self.lines.append(("    " * self.indent) + line)

    def generate(self, prog: Program) -> str:
        self.lines = []
        self.indent = 0

        helper_fns = [f for f in prog.functions if f.name != "main"]
        main_fn = next((f for f in prog.functions if f.name == "main"), None)

        self.emit("module aster_top (")
        self.emit("    input  wire        clk,")
        self.emit("    input  wire        rst_n,")
        self.emit("    output reg  [31:0] result_out,")
        self.emit("    output reg         done")
        self.emit(");")
        self.indent += 1

        # Emit helper AST functions as Verilog automatic functions
        for fn in helper_fns:
            self.gen_verilog_function(fn)
            self.emit("")

        # Collect registers from main
        main_vars: List[str] = []
        if main_fn:
            seen: Set[str] = set()
            for s in main_fn.body:
                if isinstance(s, LetStmt) and s.name not in seen:
                    seen.add(s.name)
                    main_vars.append(s.name)

        for v in main_vars:
            self.emit(f"reg [31:0] {v};")
        self.emit("reg [1:0] state;")
        self.emit("localparam S_INIT = 2'd0, S_LOOP = 2'd1, S_DONE = 2'd2;")
        self.emit("")

        self.emit("always @(posedge clk or negedge rst_n) begin")
        self.indent += 1
        self.emit("if (!rst_n) begin")
        self.indent += 1
        for v in main_vars:
            self.emit(f"{v} <= 32'd0;")
        self.emit("result_out <= 32'd0;")
        self.emit("done <= 1'b0;")
        self.emit("state <= S_INIT;")
        self.indent -= 1
        self.emit("end else begin")
        self.indent += 1
        self.emit("case (state)")
        self.indent += 1

        self.emit("S_INIT: begin")
        self.indent += 1
        if main_fn:
            for s in main_fn.body:
                if isinstance(s, LetStmt):
                    self.emit(f"{s.name} <= {self.gen_expr(s.init)};")
        self.emit("state <= S_LOOP;")
        self.indent -= 1
        self.emit("end")

        self.emit("S_LOOP: begin")
        self.indent += 1
        while_stmt = next((s for s in (main_fn.body if main_fn else []) if isinstance(s, WhileStmt)), None)
        if while_stmt:
            self.emit(f"if ({self.gen_expr(while_stmt.cond)}) begin")
            self.indent += 1
            for s in while_stmt.body:
                self.gen_nb_stmt(s)
            self.indent -= 1
            self.emit("end else begin")
            self.indent += 1
            if main_vars:
                self.emit(f"result_out <= {main_vars[-1]};")
            self.emit("done <= 1'b1;")
            self.emit("state <= S_DONE;")
            self.indent -= 1
            self.emit("end")
        else:
            self.emit("done <= 1'b1;")
            self.emit("state <= S_DONE;")
        self.indent -= 1
        self.emit("end")

        self.emit("S_DONE: begin")
        self.emit("    done <= 1'b1;")
        self.emit("end")

        self.indent -= 1
        self.emit("endcase")
        self.indent -= 1
        self.emit("end")
        self.indent -= 1
        self.emit("end")

        self.indent -= 1
        self.emit("endmodule")
        return "\n".join(self.lines).strip() + "\n"

    def gen_verilog_function(self, fn: FunctionDef) -> None:
        self.emit(f"function automatic [31:0] {fn.name};")
        self.indent += 1
        for p in fn.params:
            self.emit(f"input [31:0] {p};")
        seen: Set[str] = set(fn.params)
        for s in fn.body:
            if isinstance(s, LetStmt) and s.name not in seen:
                seen.add(s.name)
                self.emit(f"reg [31:0] {s.name};")
        self.emit("begin")
        self.indent += 1
        for s in fn.body:
            self.gen_blocking_stmt(s, fn.name)
        self.indent -= 1
        self.emit("end")
        self.indent -= 1
        self.emit("endfunction")

    def gen_blocking_stmt(self, stmt: Stmt, fn_name: str) -> None:
        if isinstance(stmt, LetStmt):
            self.emit(f"{stmt.name} = {self.gen_expr(stmt.init)};")
        elif isinstance(stmt, AssignStmt):
            self.emit(f"{stmt.name} = {self.gen_expr(stmt.value)};")
        elif isinstance(stmt, ReturnStmt):
            val = self.gen_expr(stmt.value) if stmt.value is not None else "32'd0"
            self.emit(f"{fn_name} = {val};")
        elif isinstance(stmt, IfStmt):
            self.emit(f"if ({self.gen_expr(stmt.cond)}) begin")
            self.indent += 1
            for s in stmt.then_body:
                self.gen_blocking_stmt(s, fn_name)
            self.indent -= 1
            if stmt.else_body:
                self.emit("end else begin")
                self.indent += 1
                for s in stmt.else_body:
                    self.gen_blocking_stmt(s, fn_name)
                self.indent -= 1
            self.emit("end")

    def gen_nb_stmt(self, stmt: Stmt) -> None:
        if isinstance(stmt, AssignStmt):
            self.emit(f"{stmt.name} <= {self.gen_expr(stmt.value)};")
        elif isinstance(stmt, ExprStmt) and isinstance(stmt.expr, CallExpr) and stmt.expr.func == "print_int":
            arg_str = self.gen_expr(stmt.expr.args[0])
            self.emit(f'$display("%0d", $signed({arg_str}));')

    def gen_expr(self, expr: Expr) -> str:
        if isinstance(expr, IntLit):
            return f"32'sd{expr.value}"
        if isinstance(expr, VarRef):
            return expr.name
        if isinstance(expr, BinOp):
            if expr.op in {"<", "<=", ">", ">="}:
                return f"($signed({self.gen_expr(expr.left)}) {expr.op} $signed({self.gen_expr(expr.right)}))"
            return f"({self.gen_expr(expr.left)} {expr.op} {self.gen_expr(expr.right)})"
        if isinstance(expr, CallExpr):
            args = ", ".join(self.gen_expr(a) for a in expr.args)
            return f"{expr.func}({args})"
        return "32'd0"


if __name__ == "__main__":
    sample = Program(functions=[
        FunctionDef(
            name="add_or_step",
            params=["acc", "step"],
            body=[
                LetStmt("mut_val", VarRef("acc")),
                IfStmt(
                    cond=BinOp(">", VarRef("step"), IntLit(0)),
                    then_body=[AssignStmt("mut_val", BinOp("+", VarRef("mut_val"), VarRef("step")))],
                    else_body=[AssignStmt("mut_val", BinOp("-", VarRef("mut_val"), IntLit(1)))],
                ),
                ReturnStmt(VarRef("mut_val")),
            ],
        ),
        FunctionDef(
            name="main",
            params=[],
            body=[
                LetStmt("i", IntLit(0)),
                LetStmt("total", IntLit(0)),
                WhileStmt(
                    cond=BinOp("<", VarRef("i"), IntLit(5)),
                    body=[
                        AssignStmt("total", CallExpr("add_or_step", [VarRef("total"), VarRef("i")])),
                        ExprStmt(CallExpr("print_int", [VarRef("total")])),
                        AssignStmt("i", BinOp("+", VarRef("i"), IntLit(1))),
                    ],
                ),
                ReturnStmt(IntLit(0)),
            ],
        ),
    ])

    out_dir = r"C:\Users\hp\NeuroAster-Next\codegen_backends"
    outputs = {
        "test_out.c": HostCCodegen().generate(sample),
        "test_out.wat": WasmWatCodegen().generate(sample),
        "test_out.S": AvrCodegen().generate(sample),
        "test_out.st": PlcStCodegen().generate(sample),
        "test_out.v": VerilogCodegen().generate(sample),
    }
    for fname, text in outputs.items():
        with open(f"{out_dir}\\{fname}", "w", encoding="utf-8") as f:
            f.write(text)
    print("All 5 targets generated successfully:", ", ".join(outputs.keys()))
