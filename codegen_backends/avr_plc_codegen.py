from dataclasses import dataclass, field
from typing import Dict, List, Optional, Set


@dataclass
class Expr:
    pass


@dataclass
class IntLit(Expr):
    value: int


@dataclass
class VarRef(Expr):
    name: str


@dataclass
class BinOp(Expr):
    op: str  # '+', '-', '*', '<', '<=', '>', '>=', '==', '!='
    left: Expr
    right: Expr


@dataclass
class CallExpr(Expr):
    func: str
    args: List[Expr]


@dataclass
class Stmt:
    pass


@dataclass
class LetStmt(Stmt):
    name: str
    init: Expr


@dataclass
class AssignStmt(Stmt):
    name: str
    value: Expr


@dataclass
class IfStmt(Stmt):
    cond: Expr
    then_body: List[Stmt]
    else_body: List[Stmt] = field(default_factory=list)


@dataclass
class WhileStmt(Stmt):
    cond: Expr
    body: List[Stmt]


@dataclass
class ReturnStmt(Stmt):
    value: Optional[Expr] = None


@dataclass
class ExprStmt(Stmt):
    expr: Expr


@dataclass
class FunctionDef:
    name: str
    params: List[str]
    body: List[Stmt]


@dataclass
class Program:
    functions: List[FunctionDef]


class AvrCodegen:
    """Lowers AST functions, loops, conditionals, and print_int into AVR assembly (.S)."""

    def __init__(self) -> None:
        self.lines: List[str] = []
        self.label_counter = 0
        self.var_offsets: Dict[str, int] = {}
        self.frame_size = 0

    def new_label(self, prefix: str = "L") -> str:
        self.label_counter += 1
        return f".{prefix}_{self.label_counter}"

    def emit(self, line: str = "") -> None:
        self.lines.append(line)

    def emit_ins(self, ins: str, comment: str = "") -> None:
        if comment:
            self.lines.append(f"    {ins:<28} ; {comment}")
        else:
            self.lines.append(f"    {ins}")

    def collect_locals(self, fn: FunctionDef) -> List[str]:
        names: List[str] = []

        def walk_stmt(s: Stmt) -> None:
            if isinstance(s, LetStmt):
                if s.name not in names and s.name not in fn.params:
                    names.append(s.name)
            elif isinstance(s, IfStmt):
                for sub in s.then_body:
                    walk_stmt(sub)
                for sub in s.else_body:
                    walk_stmt(sub)
            elif isinstance(s, WhileStmt):
                for sub in s.body:
                    walk_stmt(sub)

        for st in fn.body:
            walk_stmt(st)
        return names

    def generate(self, prog: Program) -> str:
        self.lines = []
        self.emit(".text")
        seen_globals: Set[str] = set()
        for fn in prog.functions:
            if fn.name not in seen_globals:
                seen_globals.add(fn.name)
                self.emit(f".global {fn.name}")
        self.emit("")

        for fn in prog.functions:
            self.gen_function(fn)
            self.emit("")

        return "\n".join(self.lines).strip() + "\n"

    def gen_function(self, fn: FunctionDef) -> None:
        locals_list = self.collect_locals(fn)
        all_vars = list(fn.params) + locals_list
        self.var_offsets = {name: idx * 2 + 1 for idx, name in enumerate(all_vars)}
        self.frame_size = len(all_vars) * 2
        epilogue_label = self.new_label(f"{fn.name}_ret")

        self.emit(f"{fn.name}:")
        self.emit_ins("push r28", "save Y low")
        self.emit_ins("push r29", "save Y high")
        if self.frame_size > 0:
            self.emit_ins("in r28, __SP_L__", "load SPL")
            self.emit_ins("in r29, __SP_H__", "load SPH")
            self.emit_ins(f"sbiw r28, {self.frame_size}", f"allocate {self.frame_size} bytes")
            self.emit_ins("out __SP_H__, r29", "update SPH")
            self.emit_ins("out __SP_L__, r28", "update SPL")

        arg_regs = [("r24", "r25"), ("r22", "r23"), ("r20", "r21")]
        for idx, p_name in enumerate(fn.params):
            if idx < len(arg_regs):
                lo_r, hi_r = arg_regs[idx]
                off = self.var_offsets[p_name]
                self.emit_ins(f"std Y+{off}, {lo_r}", f"param {p_name} lo")
                self.emit_ins(f"std Y+{off+1}, {hi_r}", f"param {p_name} hi")

        for stmt in fn.body:
            self.gen_stmt(stmt, epilogue_label)

        self.emit_ins("ldi r24, 0", "default return lo")
        self.emit_ins("ldi r25, 0", "default return hi")

        self.emit(f"{epilogue_label}:")
        if self.frame_size > 0:
            self.emit_ins(f"adiw r28, {self.frame_size}", "release stack frame")
            self.emit_ins("out __SP_H__, r29", "restore SPH")
            self.emit_ins("out __SP_L__, r28", "restore SPL")
        self.emit_ins("pop r29", "restore Y high")
        self.emit_ins("pop r28", "restore Y low")
        self.emit_ins("ret")

    def store_var_r24_r25(self, name: str) -> None:
        off = self.var_offsets[name]
        self.emit_ins(f"std Y+{off}, r24", f"store {name} lo")
        self.emit_ins(f"std Y+{off+1}, r25", f"store {name} hi")

    def load_var_r24_r25(self, name: str) -> None:
        off = self.var_offsets[name]
        self.emit_ins(f"ldd r24, Y+{off}", f"load {name} lo")
        self.emit_ins(f"ldd r25, Y+{off+1}", f"load {name} hi")

    def gen_stmt(self, stmt: Stmt, epilogue_label: str) -> None:
        if isinstance(stmt, LetStmt):
            self.gen_expr(stmt.init)
            self.store_var_r24_r25(stmt.name)

        elif isinstance(stmt, AssignStmt):
            self.gen_expr(stmt.value)
            self.store_var_r24_r25(stmt.name)

        elif isinstance(stmt, ExprStmt):
            self.gen_expr(stmt.expr)

        elif isinstance(stmt, ReturnStmt):
            if stmt.value is not None:
                self.gen_expr(stmt.value)
            else:
                self.emit_ins("ldi r24, 0")
                self.emit_ins("ldi r25, 0")
            self.emit_ins(f"rjmp {epilogue_label}")

        elif isinstance(stmt, IfStmt):
            else_label = self.new_label("else")
            end_label = self.new_label("endif")
            self.gen_branch_if_false(stmt.cond, else_label)
            for s in stmt.then_body:
                self.gen_stmt(s, epilogue_label)
            self.emit_ins(f"rjmp {end_label}")
            self.emit(f"{else_label}:")
            for s in stmt.else_body:
                self.gen_stmt(s, epilogue_label)
            self.emit(f"{end_label}:")

        elif isinstance(stmt, WhileStmt):
            loop_start = self.new_label("while_start")
            loop_end = self.new_label("while_end")
            self.emit(f"{loop_start}:")
            self.gen_branch_if_false(stmt.cond, loop_end)
            for s in stmt.body:
                self.gen_stmt(s, epilogue_label)
            self.emit_ins(f"rjmp {loop_start}")
            self.emit(f"{loop_end}:")

    def gen_branch_if_false(self, cond: Expr, false_label: str) -> None:
        if isinstance(cond, BinOp) and cond.op in {"<", "<=", ">", ">=", "==", "!="}:
            self.gen_expr(cond.left)
            self.emit_ins("push r24")
            self.emit_ins("push r25")
            self.gen_expr(cond.right)
            self.emit_ins("movw r18, r24", "rhs -> r19:r18")
            self.emit_ins("pop r25", "lhs hi -> r25")
            self.emit_ins("pop r24", "lhs lo -> r24")
            self.emit_ins("cp r24, r18", "compare lo")
            self.emit_ins("cpc r25, r19", "compare hi")

            jump_map = {
                "<": "brge",
                ">=": "brlt",
                "==": "brne",
                "!=": "breq",
            }
            if cond.op == "<=":
                self.emit_ins("cp r18, r24")
                self.emit_ins("cpc r19, r25")
                self.emit_ins(f"brlt {false_label}")
            elif cond.op == ">":
                self.emit_ins("cp r18, r24")
                self.emit_ins("cpc r19, r25")
                self.emit_ins("brlt .+4")
                self.emit_ins(f"rjmp {false_label}")
            else:
                self.emit_ins(f"{jump_map[cond.op]} {false_label}")
            return

        self.gen_expr(cond)
        self.emit_ins("cpi r24, 0")
        self.emit_ins("cpc r25, __zero_reg__")
        self.emit_ins(f"breq {false_label}")

    def gen_expr(self, expr: Expr) -> None:
        if isinstance(expr, IntLit):
            val = expr.value & 0xFFFF
            lo = val & 0xFF
            hi = (val >> 8) & 0xFF
            self.emit_ins(f"ldi r24, {lo}", f"int {expr.value} lo")
            self.emit_ins(f"ldi r25, {hi}", f"int {expr.value} hi")

        elif isinstance(expr, VarRef):
            self.load_var_r24_r25(expr.name)

        elif isinstance(expr, BinOp):
            self.gen_expr(expr.left)
            self.emit_ins("push r24")
            self.emit_ins("push r25")
            self.gen_expr(expr.right)
            self.emit_ins("movw r18, r24", "rhs -> r19:r18")
            self.emit_ins("pop r25", "lhs hi -> r25")
            self.emit_ins("pop r24", "lhs lo -> r24")

            if expr.op == "+":
                self.emit_ins("add r24, r18")
                self.emit_ins("adc r25, r19")
            elif expr.op == "-":
                self.emit_ins("sub r24, r18")
                self.emit_ins("sbc r25, r19")
            elif expr.op == "*":
                self.emit_ins("mul r24, r18")
                self.emit_ins("mov r24, r0")
                self.emit_ins("clr r1")

        elif isinstance(expr, CallExpr):
            arg_regs = [("r24", "r25"), ("r22", "r23"), ("r20", "r21")]
            for arg in expr.args:
                self.gen_expr(arg)
                self.emit_ins("push r24")
                self.emit_ins("push r25")

            for idx in range(len(expr.args) - 1, -1, -1):
                lo_r, hi_r = arg_regs[idx]
                self.emit_ins(f"pop {hi_r}")
                self.emit_ins(f"pop {lo_r}")

            self.emit_ins(f"rcall {expr.func}", f"call {expr.func}")


class PlcStCodegen:
    """Lowers AST functions, loops, conditionals, and print_int into IEC 61131-3 ST (.st)."""

    def __init__(self) -> None:
        self.lines: List[str] = []
        self.indent = 0

    def emit(self, line: str = "") -> None:
        if not line:
            self.lines.append("")
            return
        self.lines.append(("    " * self.indent) + line)

    def collect_locals(self, fn: FunctionDef) -> List[str]:
        seen: Set[str] = set(fn.params) | {fn.name}
        locals_found: List[str] = []

        def walk(stmts: List[Stmt]) -> None:
            for s in stmts:
                if isinstance(s, LetStmt) and s.name not in seen:
                    seen.add(s.name)
                    locals_found.append(s.name)
                elif isinstance(s, IfStmt):
                    walk(s.then_body)
                    walk(s.else_body)
                elif isinstance(s, WhileStmt):
                    walk(s.body)

        walk(fn.body)
        return locals_found

    def generate(self, prog: Program) -> str:
        self.lines = []
        self.indent = 0

        self.emit("FUNCTION print_int : DINT")
        self.indent += 1
        self.emit("VAR_INPUT")
        self.indent += 1
        self.emit("value : DINT;")
        self.indent -= 1
        self.emit("END_VAR")
        self.emit("print_int := value;")
        self.indent -= 1
        self.emit("END_FUNCTION")
        self.emit("")

        for fn in prog.functions:
            if fn.name == "main":
                self.gen_program(fn)
            else:
                self.gen_function(fn)
            self.emit("")

        return "\n".join(self.lines).strip() + "\n"

    def gen_function(self, fn: FunctionDef) -> None:
        locals_list = self.collect_locals(fn)
        self.emit(f"FUNCTION {fn.name} : DINT")
        self.indent += 1

        if fn.params:
            self.emit("VAR_INPUT")
            self.indent += 1
            for p in fn.params:
                self.emit(f"{p} : DINT;")
            self.indent -= 1
            self.emit("END_VAR")

        if locals_list:
            self.emit("VAR")
            self.indent += 1
            for loc in locals_list:
                self.emit(f"{loc} : DINT := 0;")
            self.indent -= 1
            self.emit("END_VAR")

        for stmt in fn.body:
            self.gen_stmt(stmt, ret_target=fn.name)

        self.indent -= 1
        self.emit("END_FUNCTION")

    def gen_program(self, fn: FunctionDef) -> None:
        locals_list = self.collect_locals(fn)
        self.emit("PROGRAM Main")
        self.indent += 1

        self.emit("VAR")
        self.indent += 1
        self.emit("result_code : DINT := 0;")
        for loc in locals_list:
            self.emit(f"{loc} : DINT := 0;")
        self.indent -= 1
        self.emit("END_VAR")

        for stmt in fn.body:
            self.gen_stmt(stmt, ret_target="result_code")

        self.indent -= 1
        self.emit("END_PROGRAM")

    def gen_stmt(self, stmt: Stmt, ret_target: str) -> None:
        if isinstance(stmt, LetStmt):
            self.emit(f"{stmt.name} := {self.gen_expr(stmt.init)};")

        elif isinstance(stmt, AssignStmt):
            self.emit(f"{stmt.name} := {self.gen_expr(stmt.value)};")

        elif isinstance(stmt, ExprStmt):
            self.emit(f"{self.gen_expr(stmt.expr)};")

        elif isinstance(stmt, ReturnStmt):
            if stmt.value is not None:
                self.emit(f"{ret_target} := {self.gen_expr(stmt.value)};")
            self.emit("RETURN;")

        elif isinstance(stmt, IfStmt):
            self.emit(f"IF {self.gen_expr(stmt.cond)} THEN")
            self.indent += 1
            for s in stmt.then_body:
                self.gen_stmt(s, ret_target)
            self.indent -= 1
            if stmt.else_body:
                self.emit("ELSE")
                self.indent += 1
                for s in stmt.else_body:
                    self.gen_stmt(s, ret_target)
                self.indent -= 1
            self.emit("END_IF;")

        elif isinstance(stmt, WhileStmt):
            self.emit(f"WHILE {self.gen_expr(stmt.cond)} DO")
            self.indent += 1
            for s in stmt.body:
                self.gen_stmt(s, ret_target)
            self.indent -= 1
            self.emit("END_WHILE;")

    def gen_expr(self, expr: Expr) -> str:
        if isinstance(expr, IntLit):
            return f"DINT#{expr.value}"
        if isinstance(expr, VarRef):
            return expr.name
        if isinstance(expr, BinOp):
            op_map = {
                "+": "+",
                "-": "-",
                "*": "*",
                "<": "<",
                "<=": "<=",
                ">": ">",
                ">=": ">=",
                "==": "=",
                "!=": "<>",
            }
            st_op = op_map.get(expr.op, expr.op)
            return f"({self.gen_expr(expr.left)} {st_op} {self.gen_expr(expr.right)})"
        if isinstance(expr, CallExpr):
            if expr.func == "print_int" and len(expr.args) == 1:
                return f"print_int(value := {self.gen_expr(expr.args[0])})"
            args_str = ", ".join(self.gen_expr(a) for a in expr.args)
            return f"{expr.func}({args_str})"
        return "0"
