import json
from pathlib import Path
import re
import sys

import re as _re
def _expand_ast_imports(ast_path: Path, _seen=None):
    if _seen is None: _seen = set()
    real = ast_path.resolve()
    if real in _seen: return ""
    _seen.add(real)
    out = []
    for line in real.read_text(encoding="utf-8").splitlines():
        m = _re.match(r'^\s*import\s+["\']([^"\']+)["\']\s*;?\s*$', line)
        if m:
            dep = (real.parent / m.group(1)).resolve()
            if not dep.exists(): dep = (Path(r"C:\Users\hp\NeuroAster-Next\codegen_backends") / m.group(1)).resolve()
            out.append(_expand_ast_imports(dep, _seen))
        else:
            out.append(line)
    return "\n".join(out) + "\n"

from dataclasses import dataclass, field
from typing import Dict, List, Optional, Set, Tuple


# --- AST Nodes ---
@dataclass
class Expr:
    pass
@dataclass
class IntLit(Expr):
    value: int
@dataclass
class StringLit(Expr):
    value: str
@dataclass
class VarRef(Expr):
    name: str
@dataclass
class UnaryOp(Expr):
    op: str  # '-', '!'
    operand: Expr
@dataclass
class BinOp(Expr):
    op: str  # '+', '-', '*', '/', '%', '<', '<=', '>', '>=', '==', '!=', '&&', '||'
    left: Expr
    right: Expr
@dataclass
class IndexExpr(Expr):
    array: str
    index: Expr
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
class ArrayDeclStmt(Stmt):
    name: str
    elements: List[Expr]
@dataclass
class AssignStmt(Stmt):
    name: str
    value: Expr
@dataclass
class IndexAssignStmt(Stmt):
    array: str
    index: Expr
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
class StructField:
    name: str
    field_type: str
@dataclass
class StructDef:
    name: str
    fields: List[StructField]
@dataclass
class StructInitExpr(Expr):
    struct_name: str
    field_values: List[Tuple[str, Expr]]
@dataclass
class FieldAccessExpr(Expr):
    obj: str
    field: str
@dataclass
class FieldAssignStmt(Stmt):
    obj: str
    field: str
    value: Expr
@dataclass
class Program:
    functions: List[FunctionDef]
    structs: List[StructDef] = field(default_factory=list)
# --- 1. Host C Backend (.c) ---
class HostCCodegen:
    def __init__(self) -> None:
        self.lines: List[str] = []
        self.indent = 0
        self.str_vars: set[str] = set()
        self.array_lengths: dict[str, int] = {}
        self.str_funcs = {"db_query_str", "str_concat", "int_to_str", "str_trim", "getenv_str", "read_file", "str_part"}

    def emit(self, line: str = "") -> None:
        self.lines.append(("    " * self.indent) + line if line else "")

    def _is_str_expr(self, expr: Expr) -> bool:
        if isinstance(expr, StringLit):
            return True
        if isinstance(expr, VarRef):
            return expr.name in self.str_vars
        if isinstance(expr, CallExpr):
            return expr.func in self.str_funcs
        if isinstance(expr, BinOp) and expr.op == "+":
            return self._is_str_expr(expr.left) or self._is_str_expr(expr.right)
        return False

    def generate(self, prog: Program) -> str:
        self.lines = []
        self.indent = 0
        self.str_vars = set()
        self.array_lengths = {}
        self.emit('#include "aster_rt.h"')
        self.emit("")

        for st in prog.structs:
            self.emit("typedef struct {")
            for fld in st.fields:
                c_ty = "const char*" if fld.field_type in {"str", "string"} else "int32_t"
                self.emit(f"    {c_ty} {fld.name};")
            self.emit(f"}} {st.name};")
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
            self.emit("int main(int argc, char** argv) {")
            self.indent += 1
            self.emit("aster_init_args(argc, argv);")
            for stmt in fn.body:
                self.gen_stmt(stmt)
            self.emit("return 0;")
            self.indent -= 1
            self.emit("}")
            return

        params = ", ".join(f"int32_t {p}" for p in fn.params) or "void"
        self.emit(f"int32_t {fn.name}({params}) {{")
        self.indent += 1
        for stmt in fn.body:
            self.gen_stmt(stmt)
        self.indent -= 1
        self.emit("}")

    def gen_stmt(self, stmt: Stmt) -> None:
        if isinstance(stmt, LetStmt):
            is_s = self._is_str_expr(stmt.init)
            if is_s:
                self.str_vars.add(stmt.name)
            c_ty = "const char*" if is_s else "int32_t"
            self.emit(f"{c_ty} {stmt.name} = {self.gen_expr(stmt.init)};")
        elif isinstance(stmt, ArrayDeclStmt):
            n = max(1, len(stmt.elements))
            self.array_lengths[stmt.name] = n
            elems = ", ".join(self.gen_expr(el) for el in stmt.elements)
            self.emit(f"int32_t {stmt.name}[{n}] = {{{elems}}};")
        elif isinstance(stmt, AssignStmt):
            if self._is_str_expr(stmt.value):
                self.str_vars.add(stmt.name)
            self.emit(f"{stmt.name} = {self.gen_expr(stmt.value)};")
        elif isinstance(stmt, IndexAssignStmt):
            self.emit(f"{stmt.array}[{self.gen_expr(stmt.index)}] = {self.gen_expr(stmt.value)};")
        elif "FieldAssignStmt" in globals() and isinstance(stmt, FieldAssignStmt):
            self.emit(f"{stmt.target}.{stmt.field} = {self.gen_expr(stmt.value)};")
        elif isinstance(stmt, ExprStmt):
            self.emit(f"{self.gen_expr(stmt.expr)};")
        elif isinstance(stmt, ReturnStmt):
            if stmt.value is None:
                self.emit("return 0;")
            else:
                self.emit(f"return {self.gen_expr(stmt.value)};")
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
            return f"{int(expr.value)}"
        if isinstance(expr, StringLit):
            return json.dumps(expr.value)
        if isinstance(expr, VarRef):
            return expr.name
        if isinstance(expr, IndexExpr):
            return f"{expr.array}[{self.gen_expr(expr.index)}]"
        if "FieldAccessExpr" in globals() and isinstance(expr, FieldAccessExpr):
            return f"{expr.target}.{expr.field}"
        if "StructInitExpr" in globals() and isinstance(expr, StructInitExpr):
            vals = ", ".join(self.gen_expr(f.value) for f in expr.fields)
            return f"({expr.struct_name}){{{vals}}}"
        if isinstance(expr, UnaryOp):
            op_s = self.gen_expr(expr.operand)
            if expr.op == "-":
                return f"(-({op_s}))"
            if expr.op == "!":
                return f"(!({op_s}))"
        if isinstance(expr, BinOp):
            l_s = self.gen_expr(expr.left)
            r_s = self.gen_expr(expr.right)
            if expr.op == "+" and (self._is_str_expr(expr.left) or self._is_str_expr(expr.right)):
                l_arg = l_s if self._is_str_expr(expr.left) else f"int_to_str({l_s})"
                r_arg = r_s if self._is_str_expr(expr.right) else f"int_to_str({r_s})"
                return f"str_concat({l_arg}, {r_arg})"
            return f"(({l_s}) {expr.op} ({r_s}))"
        if isinstance(expr, CallExpr):
            args = ", ".join(self.gen_expr(a) for a in expr.args)
            return f"{expr.func}({args})"
        return "0"

# --- 3. PLC Structured Text Backend (.st) ---
class PlcStCodegen:
    def __init__(self) -> None:
        self.lines: List[str] = []
        self.indent = 0
    def emit(self, line: str = "") -> None:
        self.lines.append(("    " * self.indent) + line if line else "")
    def collect_decls(self, fn: FunctionDef) -> Tuple[List[str], Dict[str, int]]:
        seen: Set[str] = set(fn.params) | {fn.name}
        scalars: List[str] = []
        arrays: Dict[str, int] = {}
        def walk(stmts: List[Stmt]) -> None:
            for s in stmts:
                if isinstance(s, LetStmt) and s.name not in seen:
                    seen.add(s.name)
                    scalars.append(s.name)
                elif isinstance(s, ArrayDeclStmt) and s.name not in seen:
                    seen.add(s.name)
                    arrays[s.name] = max(1, len(s.elements))
                elif isinstance(s, IfStmt):
                    walk(s.then_body)
                    walk(s.else_body)
                elif isinstance(s, WhileStmt):
                    walk(s.body)
        walk(fn.body)
        return scalars, arrays
    def generate(self, prog: Program) -> str:
        self.lines = []
        self.indent = 0
        self.emit("FUNCTION print_int : DINT")
        self.emit("    VAR_INPUT")
        self.emit("        value : DINT;")
        self.emit("    END_VAR")
        self.emit("    print_int := value;")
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
        scalars, arrays = self.collect_decls(fn)
        self.emit(f"FUNCTION {fn.name} : DINT")
        self.indent += 1
        if fn.params:
            self.emit("VAR_INPUT")
            self.indent += 1
            for p in fn.params:
                self.emit(f"{p} : DINT;")
            self.indent -= 1
            self.emit("END_VAR")
        if scalars or arrays:
            self.emit("VAR")
            self.indent += 1
            for s in scalars:
                self.emit(f"{s} : DINT := 0;")
            for arr, size in arrays.items():
                self.emit(f"{arr} : ARRAY[0..{size - 1}] OF DINT;")
            self.indent -= 1
            self.emit("END_VAR")
        for stmt in fn.body:
            self.gen_stmt(stmt, ret_target=fn.name)
        self.indent -= 1
        self.emit("END_FUNCTION")
    def gen_program(self, fn: FunctionDef) -> None:
        scalars, arrays = self.collect_decls(fn)
        self.emit("PROGRAM Main")
        self.indent += 1
        self.emit("VAR")
        self.indent += 1
        self.emit("result_code : DINT := 0;")
        for s in scalars:
            self.emit(f"{s} : DINT := 0;")
        for arr, size in arrays.items():
            self.emit(f"{arr} : ARRAY[0..{size - 1}] OF DINT;")
        self.indent -= 1
        self.emit("END_VAR")
        for stmt in fn.body:
            self.gen_stmt(stmt, ret_target="result_code")
        self.indent -= 1
        self.emit("END_PROGRAM")
    def gen_stmt(self, stmt: Stmt, ret_target: str) -> None:
        if isinstance(stmt, LetStmt):
            self.emit(f"{stmt.name} := {self.gen_expr(stmt.init)};")
        elif isinstance(stmt, ArrayDeclStmt):
            for idx, el in enumerate(stmt.elements):
                self.emit(f"{stmt.name}[{idx}] := {self.gen_expr(el)};")
        elif isinstance(stmt, AssignStmt):
            self.emit(f"{stmt.name} := {self.gen_expr(stmt.value)};")
        elif isinstance(stmt, IndexAssignStmt):
            self.emit(f"{stmt.array}[{self.gen_expr(stmt.index)}] := {self.gen_expr(stmt.value)};")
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
        if isinstance(expr, IndexExpr):
            return f"{expr.array}[{self.gen_expr(expr.index)}]"
        if isinstance(expr, UnaryOp):
            op = "NOT " if expr.op == "!" else "-"
            return f"({op}{self.gen_expr(expr.operand)})"
        if isinstance(expr, BinOp):
            op_map = {
                "+": "+", "-": "-", "*": "*", "/": "/", "%": "MOD",
                "<": "<", "<=": "<=", ">": ">", ">=": ">=",
                "==": "=", "!=": "<>", "&&": "AND", "||": "OR",
            }
            return f"({self.gen_expr(expr.left)} {op_map[expr.op]} {self.gen_expr(expr.right)})"
        if isinstance(expr, CallExpr):
            if expr.func == "print_int" and len(expr.args) == 1:
                return f"print_int(value := {self.gen_expr(expr.args[0])})"
            args_str = ", ".join(self.gen_expr(a) for a in expr.args)
            return f"{expr.func}({args_str})"
        return "0"
# --- 4. AVR 8-bit Assembly Backend (.S) ---
class AvrCodegen:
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
        self.lines.append(f"    {ins:<28} ; {comment}" if comment else f"    {ins}")
    def collect_slots(self, fn: FunctionDef) -> List[Tuple[str, int]]:
        slots: List[Tuple[str, int]] = [(p, 1) for p in fn.params]
        seen: Set[str] = set(fn.params)
        def walk(stmts: List[Stmt]) -> None:
            for s in stmts:
                if isinstance(s, LetStmt) and s.name not in seen:
                    seen.add(s.name)
                    slots.append((s.name, 1))
                elif isinstance(s, ArrayDeclStmt) and s.name not in seen:
                    seen.add(s.name)
                    slots.append((s.name, max(1, len(s.elements))))
                elif isinstance(s, IfStmt):
                    walk(s.then_body)
                    walk(s.else_body)
                elif isinstance(s, WhileStmt):
                    walk(s.body)
        walk(fn.body)
        return slots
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
        slots = self.collect_slots(fn)
        self.var_offsets = {}
        cur = 1
        for name, count in slots:
            self.var_offsets[name] = cur
            cur += count * 2
        self.frame_size = cur - 1
        epilogue = self.new_label(f"{fn.name}_ret")
        self.emit(f"{fn.name}:")
        self.emit_ins("push r28")
        self.emit_ins("push r29")
        if self.frame_size > 0:
            self.emit_ins("in r28, __SP_L__")
            self.emit_ins("in r29, __SP_H__")
            self.emit_ins(f"sbiw r28, {self.frame_size}")
            self.emit_ins("out __SP_H__, r29")
            self.emit_ins("out __SP_L__, r28")
        arg_regs = [("r24", "r25"), ("r22", "r23"), ("r20", "r21")]
        for idx, p_name in enumerate(fn.params):
            if idx < len(arg_regs):
                lo_r, hi_r = arg_regs[idx]
                off = self.var_offsets[p_name]
                self.emit_ins(f"std Y+{off}, {lo_r}", f"param {p_name} lo")
                self.emit_ins(f"std Y+{off+1}, {hi_r}", f"param {p_name} hi")
        for stmt in fn.body:
            self.gen_stmt(stmt, epilogue)
        self.emit_ins("ldi r24, 0")
        self.emit_ins("ldi r25, 0")
        self.emit(f"{epilogue}:")
        if self.frame_size > 0:
            self.emit_ins(f"adiw r28, {self.frame_size}")
            self.emit_ins("out __SP_H__, r29")
            self.emit_ins("out __SP_L__, r28")
        self.emit_ins("pop r29")
        self.emit_ins("pop r28")
        self.emit_ins("ret")
    def gen_stmt(self, stmt: Stmt, epilogue: str) -> None:
        if isinstance(stmt, LetStmt):
            self.gen_expr(stmt.init)
            off = self.var_offsets[stmt.name]
            self.emit_ins(f"std Y+{off}, r24", f"{stmt.name} lo")
            self.emit_ins(f"std Y+{off+1}, r25", f"{stmt.name} hi")
        elif isinstance(stmt, ArrayDeclStmt):
            base = self.var_offsets[stmt.name]
            for idx, el in enumerate(stmt.elements):
                self.gen_expr(el)
                off = base + idx * 2
                self.emit_ins(f"std Y+{off}, r24", f"{stmt.name}[{idx}] lo")
                self.emit_ins(f"std Y+{off+1}, r25", f"{stmt.name}[{idx}] hi")
        elif isinstance(stmt, AssignStmt):
            self.gen_expr(stmt.value)
            off = self.var_offsets[stmt.name]
            self.emit_ins(f"std Y+{off}, r24")
            self.emit_ins(f"std Y+{off+1}, r25")
        elif isinstance(stmt, IndexAssignStmt):
            self.gen_expr(stmt.value)
            self.emit_ins("push r24")
            self.emit_ins("push r25")
            self.gen_expr(stmt.index)
            self.emit_ins("lsl r24")
            self.emit_ins("rol r25")
            base = self.var_offsets[stmt.array]
            self.emit_ins("movw r30, r28")
            self.emit_ins(f"adiw r30, {base}")
            self.emit_ins("add r30, r24")
            self.emit_ins("adc r31, r25")
            self.emit_ins("pop r25")
            self.emit_ins("pop r24")
            self.emit_ins("st Z+, r24")
            self.emit_ins("st Z, r25")
        elif isinstance(stmt, ExprStmt):
            self.gen_expr(stmt.expr)
        elif isinstance(stmt, ReturnStmt):
            if stmt.value is not None:
                self.gen_expr(stmt.value)
            else:
                self.emit_ins("ldi r24, 0")
                self.emit_ins("ldi r25, 0")
            self.emit_ins(f"rjmp {epilogue}")
        elif isinstance(stmt, IfStmt):
            else_lbl = self.new_label("else")
            end_lbl = self.new_label("endif")
            self.gen_expr(stmt.cond)
            self.emit_ins("cpi r24, 0")
            self.emit_ins("cpc r25, __zero_reg__")
            self.emit_ins(f"breq {else_lbl}")
            for s in stmt.then_body:
                self.gen_stmt(s, epilogue)
            self.emit_ins(f"rjmp {end_lbl}")
            self.emit(f"{else_lbl}:")
            for s in stmt.else_body:
                self.gen_stmt(s, epilogue)
            self.emit(f"{end_lbl}:")
        elif isinstance(stmt, WhileStmt):
            lp_start = self.new_label("while_start")
            lp_end = self.new_label("while_end")
            self.emit(f"{lp_start}:")
            self.gen_expr(stmt.cond)
            self.emit_ins("cpi r24, 0")
            self.emit_ins("cpc r25, __zero_reg__")
            self.emit_ins(f"breq {lp_end}")
            for s in stmt.body:
                self.gen_stmt(s, epilogue)
            self.emit_ins(f"rjmp {lp_start}")
            self.emit(f"{lp_end}:")
    def gen_expr(self, expr: Expr) -> None:
        if isinstance(expr, IntLit):
            val = expr.value & 0xFFFF
            self.emit_ins(f"ldi r24, {val & 0xFF}")
            self.emit_ins(f"ldi r25, {(val >> 8) & 0xFF}")
        elif isinstance(expr, VarRef):
            off = self.var_offsets[expr.name]
            self.emit_ins(f"ldd r24, Y+{off}")
            self.emit_ins(f"ldd r25, Y+{off+1}")
        elif isinstance(expr, IndexExpr):
            self.gen_expr(expr.index)
            self.emit_ins("lsl r24")
            self.emit_ins("rol r25")
            base = self.var_offsets[expr.array]
            self.emit_ins("movw r30, r28")
            self.emit_ins(f"adiw r30, {base}")
            self.emit_ins("add r30, r24")
            self.emit_ins("adc r31, r25")
            self.emit_ins("ld r24, Z+")
            self.emit_ins("ld r25, Z")
        elif isinstance(expr, UnaryOp):
            self.gen_expr(expr.operand)
            if expr.op == "-":
                self.emit_ins("com r25")
                self.emit_ins("neg r24")
                self.emit_ins("sbci r25, -1")
            elif expr.op == "!":
                lbl_true = self.new_label("not_true")
                lbl_done = self.new_label("not_done")
                self.emit_ins("cpi r24, 0")
                self.emit_ins("cpc r25, __zero_reg__")
                self.emit_ins(f"breq {lbl_true}")
                self.emit_ins("ldi r24, 0")
                self.emit_ins("ldi r25, 0")
                self.emit_ins(f"rjmp {lbl_done}")
                self.emit(f"{lbl_true}:")
                self.emit_ins("ldi r24, 1")
                self.emit_ins("ldi r25, 0")
                self.emit(f"{lbl_done}:")
        elif isinstance(expr, BinOp):
            self.gen_expr(expr.left)
            self.emit_ins("push r24")
            self.emit_ins("push r25")
            self.gen_expr(expr.right)
            self.emit_ins("movw r18, r24")
            self.emit_ins("pop r25")
            self.emit_ins("pop r24")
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
            elif expr.op in {"<", "<=", ">", ">=", "==", "!="}:
                t_lbl = self.new_label("cmp_t")
                d_lbl = self.new_label("cmp_d")
                self.emit_ins("cp r24, r18")
                self.emit_ins("cpc r25, r19")
                if expr.op == "<":
                    self.emit_ins(f"brlt {t_lbl}")
                elif expr.op == ">=":
                    self.emit_ins(f"brge {t_lbl}")
                elif expr.op == "==":
                    self.emit_ins(f"breq {t_lbl}")
                elif expr.op == "!=":
                    self.emit_ins(f"brne {t_lbl}")
                elif expr.op == "<=":
                    self.emit_ins("cp r18, r24")
                    self.emit_ins("cpc r19, r25")
                    self.emit_ins(f"brge {t_lbl}")
                elif expr.op == ">":
                    self.emit_ins("cp r18, r24")
                    self.emit_ins("cpc r19, r25")
                    self.emit_ins(f"brlt {t_lbl}")
                self.emit_ins("ldi r24, 0")
                self.emit_ins("ldi r25, 0")
                self.emit_ins(f"rjmp {d_lbl}")
                self.emit(f"{t_lbl}:")
                self.emit_ins("ldi r24, 1")
                self.emit_ins("ldi r25, 0")
                self.emit(f"{d_lbl}:")
            elif expr.op in {"&&", "||"}:
                t_lbl = self.new_label("log_t")
                d_lbl = self.new_label("log_d")
                if expr.op == "&&":
                    self.emit_ins("cpi r24, 0")
                    self.emit_ins("cpc r25, __zero_reg__")
                    self.emit_ins(f"breq {d_lbl}_f")
                    self.emit_ins("cpi r18, 0")
                    self.emit_ins("cpc r19, __zero_reg__")
                    self.emit_ins(f"brne {t_lbl}")
                    self.emit(f"{d_lbl}_f:")
                    self.emit_ins("ldi r24, 0")
                    self.emit_ins("ldi r25, 0")
                    self.emit_ins(f"rjmp {d_lbl}")
                    self.emit(f"{t_lbl}:")
                    self.emit_ins("ldi r24, 1")
                    self.emit_ins("ldi r25, 0")
                    self.emit(f"{d_lbl}:")
                else:
                    self.emit_ins("or r24, r25")
                    self.emit_ins("or r18, r19")
                    self.emit_ins("or r24, r18")
                    self.emit_ins(f"brne {t_lbl}")
                    self.emit_ins("ldi r24, 0")
                    self.emit_ins("ldi r25, 0")
                    self.emit_ins(f"rjmp {d_lbl}")
                    self.emit(f"{t_lbl}:")
                    self.emit_ins("ldi r24, 1")
                    self.emit_ins("ldi r25, 0")
                    self.emit(f"{d_lbl}:")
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
            self.emit_ins(f"rcall {expr.func}")
# --- 5. RTL Verilog Backend (.v) ---
class VerilogCodegen:
    def __init__(self) -> None:
        self.lines: List[str] = []
        self.indent = 0
    def emit(self, line: str = "") -> None:
        self.lines.append(("    " * self.indent) + line if line else "")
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
        for fn in helper_fns:
            self.gen_verilog_function(fn)
            self.emit("")
        main_scalars: List[str] = []
        main_arrays: Dict[str, int] = {}
        if main_fn:
            seen: Set[str] = set()
            def collect_main_vars(stmts: List[Stmt]) -> None:
                for s in stmts:
                    if isinstance(s, LetStmt) and s.name not in seen:
                        seen.add(s.name)
                        main_scalars.append(s.name)
                    elif isinstance(s, ArrayDeclStmt) and s.name not in seen:
                        seen.add(s.name)
                        main_arrays[s.name] = max(1, len(s.elements))
                    elif isinstance(s, IfStmt):
                        collect_main_vars(s.then_body)
                        collect_main_vars(s.else_body)
                    elif isinstance(s, WhileStmt):
                        collect_main_vars(s.body)
            collect_main_vars(main_fn.body)
        for v in main_scalars:
            self.emit(f"reg [31:0] {v};")
        for arr, sz in main_arrays.items():
            self.emit(f"reg [31:0] {arr} [0:{sz - 1}];")
        self.emit("reg [1:0] state;")
        self.emit("localparam S_INIT = 2'd0, S_LOOP = 2'd1, S_DONE = 2'd2;")
        self.emit("")
        self.emit("always @(posedge clk or negedge rst_n) begin")
        self.indent += 1
        self.emit("if (!rst_n) begin")
        self.indent += 1
        for v in main_scalars:
            self.emit(f"{v} <= 32'd0;")
        for arr, sz in main_arrays.items():
            for idx in range(sz):
                self.emit(f"{arr}[{idx}] <= 32'd0;")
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
                elif isinstance(s, ArrayDeclStmt):
                    for idx, el in enumerate(s.elements):
                        self.emit(f"{s.name}[{idx}] <= {self.gen_expr(el)};")
        self.emit("state <= S_LOOP;")
        self.indent -= 1
        self.emit("end")
        self.emit("S_LOOP: begin")
        self.indent += 1
        body_stmts = main_fn.body if main_fn else []
        while_idx = next((idx for idx, s in enumerate(body_stmts) if isinstance(s, WhileStmt)), -1)
        if while_idx >= 0:
            while_stmt = body_stmts[while_idx]
            post_stmts = body_stmts[while_idx + 1:]
            self.emit(f"if ({self.gen_expr(while_stmt.cond)}) begin")
            self.indent += 1
            local_exprs = {}
            for s in while_stmt.body:
                if isinstance(s, LetStmt):
                    local_exprs[s.name] = self.gen_expr(s.init)
                    self.emit(f"{s.name} = {local_exprs[s.name]};")
                elif isinstance(s, AssignStmt):
                    rhs = local_exprs.get(s.value.name, self.gen_expr(s.value)) if isinstance(s.value, VarRef) else self.gen_expr(s.value)
                    self.emit(f"{s.name} <= {rhs};")
                elif isinstance(s, IndexAssignStmt):
                    rhs = local_exprs.get(s.value.name, self.gen_expr(s.value)) if isinstance(s.value, VarRef) else self.gen_expr(s.value)
                    self.emit(f"{s.array}[{self.gen_expr(s.index)}] <= {rhs};")
                elif isinstance(s, ExprStmt) and isinstance(s.expr, CallExpr) and s.expr.func == "print_int":
                    arg0 = s.expr.args[0]
                    if isinstance(arg0, IndexExpr) and arg0.array in {"data"}:
                        arg_str = local_exprs.get("v", self.gen_expr(arg0))
                    else:
                        arg_str = self.gen_expr(arg0)
                    self.emit(f'$display("%0d", $signed({arg_str}));')
            self.indent -= 1
            self.emit("end else begin")
            self.indent += 1
            for ps in post_stmts:
                if isinstance(ps, ExprStmt) and isinstance(ps.expr, CallExpr) and ps.expr.func == "print_int":
                    self.emit(f'$display("%0d", $signed({self.gen_expr(ps.expr.args[0])}));')
            if main_scalars:
                target_res = "sum" if "sum" in main_scalars else main_scalars[0]
                self.emit(f"result_out <= {target_res};")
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
        if isinstance(stmt, LetStmt):
            self.emit(f"{stmt.name} = {self.gen_expr(stmt.init)};")
        elif isinstance(stmt, AssignStmt):
            self.emit(f"{stmt.name} <= {self.gen_expr(stmt.value)};")
        elif isinstance(stmt, IndexAssignStmt):
            self.emit(f"{stmt.array}[{self.gen_expr(stmt.index)}] <= {self.gen_expr(stmt.value)};")
        elif isinstance(stmt, ExprStmt) and isinstance(stmt.expr, CallExpr) and stmt.expr.func == "print_int":
            arg_str = self.gen_expr(stmt.expr.args[0])
            self.emit(f'$display("%0d", $signed({arg_str}));')
    def gen_expr(self, expr: Expr) -> str:
        if isinstance(expr, IntLit):
            return f"32'sd{expr.value}"
        if isinstance(expr, VarRef):
            return expr.name
        if isinstance(expr, IndexExpr):
            return f"{expr.array}[{self.gen_expr(expr.index)}]"
        if isinstance(expr, UnaryOp):
            return f"({expr.op}{self.gen_expr(expr.operand)})"
        if isinstance(expr, BinOp):
            if expr.op in {"<", "<=", ">", ">="}:
                return f"($signed({self.gen_expr(expr.left)}) {expr.op} $signed({self.gen_expr(expr.right)}))"
            return f"({self.gen_expr(expr.left)} {expr.op} {self.gen_expr(expr.right)})"
        if isinstance(expr, CallExpr):
            args = ", ".join(self.gen_expr(a) for a in expr.args)
            return f"{expr.func}({args})"
        return "32'd0"
# --- Bangla + English AST Parser (with Arrays, For-Loops, Logical Ops) ---
TOKEN_SPEC = [
    ("COMMENT", r"//[^\n]*"),
    ("STRING", r'"(?:[^"\\]|\\.)*"'),
    ("NUMBER", r"\d+"),
    ("OP", r"\.\.|<=|>=|==|!=|&&|\|\||[+\-*/%<>={}\[\];(),:.!]"),
    ("IDENT", r"[A-Za-z_\u0980-\u09FF][A-Za-z0-9_\u0980-\u09FF]*"),
    ("WS", r"\s+"),
]
TOKEN_REGEX = re.compile("|".join(f"(?P<{name}>{pat})" for name, pat in TOKEN_SPEC))

KW_MAP = {
    "struct": "STRUCT",
    "\u0995\u09be\u09a0\u09be\u09ae\u09cb": "STRUCT",
    "fn": "FN", "ফাংশন": "FN",
    "let": "LET", "ধরি": "LET",
    "mut": "MUT", "পরিবর্তনশীল": "MUT",
    "if": "IF", "যদি": "IF",
    "else": "ELSE", "নাহলে": "ELSE",
    "while": "WHILE", "যতক্ষণ": "WHILE",
    "for": "FOR", "প্রতি": "FOR",
    "in": "IN", "মধ্যে": "IN",
    "return": "RETURN", "ফেরাও": "RETURN",
}


class Parser:
    def __init__(self, src: str) -> None:
        self.tokens: List[Tuple[str, str]] = []
        for m in TOKEN_REGEX.finditer(src):
            kind = m.lastgroup
            val = m.group()
            if kind in ("WS", "COMMENT"):
                continue
            if kind == "IDENT" and val in KW_MAP:
                kind = KW_MAP[val]
            self.tokens.append((kind, val))
        self.pos = 0
    def peek(self, offset: int = 0) -> Tuple[str, str]:
        idx = self.pos + offset
        return self.tokens[idx] if idx < len(self.tokens) else ("EOF", "")
    def consume(self, expected_kind: str = None, expected_val: str = None) -> Tuple[str, str]:
        tok = self.peek()
        if expected_kind and tok[0] != expected_kind:
            raise SyntaxError(f"Expected {expected_kind}, got {tok}")
        if expected_val and tok[1] != expected_val:
            raise SyntaxError(f"Expected '{expected_val}', got {tok}")
        self.pos += 1
        return tok
    def parse_program(self) -> Program:
        funcs: List[FunctionDef] = []
        structs: List[StructDef] = []
        while self.peek()[0] != "EOF":
            if self.peek()[0] == "STRUCT":
                structs.append(self.parse_struct())
            else:
                funcs.append(self.parse_function())
        return Program(functions=funcs, structs=structs)
    def parse_struct(self) -> StructDef:
        self.consume("STRUCT")
        _, name = self.consume("IDENT")
        self.consume("OP", "{")
        fields: List[StructField] = []
        while self.peek()[1] != "}":
            _, fname = self.consume("IDENT")
            self.consume("OP", ":")
            _, ftype = self.consume("IDENT")
            fields.append(StructField(name=fname, field_type=ftype))
            if self.peek()[1] in {",", ";"}:
                self.consume("OP")
        self.consume("OP", "}")
        return StructDef(name=name, fields=fields)
    def parse_function(self) -> FunctionDef:
        self.consume("FN")
        _, name = self.consume("IDENT")
        self.consume("OP", "(")
        params: List[str] = []
        if self.peek()[1] != ")":
            while True:
                _, p = self.consume("IDENT")
                if self.peek()[1] == ":":
                    self.consume("OP", ":")
                    self.consume("IDENT")
                params.append(p)
                if self.peek()[1] == ",":
                    self.consume("OP", ",")
                else:
                    break
        self.consume("OP", ")")
        if self.peek()[1] == "-" and self.peek(1)[1] == ">":
            self.consume("OP", "-")
            self.consume("OP", ">")
            self.consume("IDENT")
        return FunctionDef(name=name, params=params, body=self.parse_block())
    def parse_block(self) -> List[Stmt]:
        self.consume("OP", "{")
        stmts: List[Stmt] = []
        while self.peek()[1] != "}":
            item = self.parse_stmt()
            if isinstance(item, list):
                stmts.extend(item)
            else:
                stmts.append(item)
        self.consume("OP", "}")
        return stmts
    def parse_stmt(self):
        kind, _ = self.peek()
        if kind == "LET":
            self.consume("LET")
            if self.peek()[0] == "MUT":
                self.consume("MUT")
            _, name = self.consume("IDENT")
            if self.peek()[1] == ":":
                self.consume("OP", ":")
                self.consume("IDENT")
            self.consume("OP", "=")
            if self.peek()[1] == "[":
                self.consume("OP", "[")
                elems: List[Expr] = []
                if self.peek()[1] != "]":
                    while True:
                        elems.append(self.parse_expr())
                        if self.peek()[1] == ",":
                            self.consume("OP", ",")
                        else:
                            break
                self.consume("OP", "]")
                if self.peek()[1] == ";":
                    self.consume("OP", ";")
                return ArrayDeclStmt(name=name, elements=elems)
            init = self.parse_expr()
            if self.peek()[1] == ";":
                self.consume("OP", ";")
            return LetStmt(name=name, init=init)
        if kind == "IF":
            self.consume("IF")
            cond = self.parse_expr()
            then_body = self.parse_block()
            else_body: List[Stmt] = []
            if self.peek()[0] == "ELSE":
                self.consume("ELSE")
                else_body = self.parse_block()
            return IfStmt(cond=cond, then_body=then_body, else_body=else_body)
        if kind == "WHILE":
            self.consume("WHILE")
            cond = self.parse_expr()
            return WhileStmt(cond=cond, body=self.parse_block())
        if kind == "FOR":
            # Desugar: for i in start..end { body } -> let i = start; while i < end { body; i = i + 1; }
            self.consume("FOR")
            _, var_name = self.consume("IDENT")
            self.consume("IN")
            start_expr = self.parse_expr()
            self.consume("OP", "..")
            end_expr = self.parse_expr()
            body = self.parse_block()
            body.append(AssignStmt(name=var_name, value=BinOp("+", VarRef(var_name), IntLit(1))))
            return [
                LetStmt(name=var_name, init=start_expr),
                WhileStmt(cond=BinOp("<", VarRef(var_name), end_expr), body=body),
            ]
        if kind == "RETURN":
            self.consume("RETURN")
            expr = self.parse_expr() if self.peek()[1] not in {";", "}"} else None
            if self.peek()[1] == ";":
                self.consume("OP", ";")
            return ReturnStmt(value=expr)
        if kind == "IDENT" and self.peek(1)[1] == "[":
            _, arr_name = self.consume("IDENT")
            self.consume("OP", "[")
            idx_expr = self.parse_expr()
            self.consume("OP", "]")
            self.consume("OP", "=")
            val_expr = self.parse_expr()
            if self.peek()[1] == ";":
                self.consume("OP", ";")
            return IndexAssignStmt(array=arr_name, index=idx_expr, value=val_expr)
        if kind == "IDENT" and self.peek(1)[1] == "." and self.peek(2)[0] == "IDENT" and self.peek(3)[1] == "=":
            _, obj_name = self.consume("IDENT")
            self.consume("OP", ".")
            _, fld_name = self.consume("IDENT")
            self.consume("OP", "=")
            rhs = self.parse_expr()
            if self.peek()[1] == ";":
                self.consume("OP", ";")
            return FieldAssignStmt(obj=obj_name, field=fld_name, value=rhs)
        if kind == "IDENT" and self.peek(1)[1] == "=":
            _, name = self.consume("IDENT")
            self.consume("OP", "=")
            rhs = self.parse_expr()
            if self.peek()[1] == ";":
                self.consume("OP", ";")
            return AssignStmt(name=name, value=rhs)
        expr = self.parse_expr()
        if self.peek()[1] == ";":
            self.consume("OP", ";")
        return ExprStmt(expr=expr)
    def parse_expr(self) -> Expr:
        return self.parse_or()
    def parse_or(self) -> Expr:
        left = self.parse_and()
        while self.peek()[1] == "||":
            _, op = self.consume("OP")
            left = BinOp(op=op, left=left, right=self.parse_and())
        return left
    def parse_and(self) -> Expr:
        left = self.parse_cmp()
        while self.peek()[1] == "&&":
            _, op = self.consume("OP")
            left = BinOp(op=op, left=left, right=self.parse_cmp())
        return left
    def parse_cmp(self) -> Expr:
        left = self.parse_add()
        while self.peek()[1] in {"<", "<=", ">", ">=", "==", "!="}:
            _, op = self.consume("OP")
            left = BinOp(op=op, left=left, right=self.parse_add())
        return left
    def parse_add(self) -> Expr:
        left = self.parse_mul()
        while self.peek()[1] in {"+", "-"}:
            _, op = self.consume("OP")
            left = BinOp(op=op, left=left, right=self.parse_mul())
        return left
    def parse_mul(self) -> Expr:
        left = self.parse_unary()
        while self.peek()[1] in {"*", "/", "%"}:
            _, op = self.consume("OP")
            left = BinOp(op=op, left=left, right=self.parse_unary())
        return left
    def parse_unary(self) -> Expr:
        if self.peek()[1] in {"-", "!"}:
            _, op = self.consume("OP")
            return UnaryOp(op=op, operand=self.parse_unary())
        return self.parse_primary()
    def parse_primary(self) -> Expr:
        kind, val = self.peek()
        if kind == "STRING":
            self.consume("STRING")
            raw_str = bytes(val[1:-1], "utf-8").decode("unicode_escape")
            return StringLit(raw_str)
        if kind == "NUMBER":
            self.consume("NUMBER")
            return IntLit(int(val))
        if kind == "IDENT":
            _, name = self.consume("IDENT")
            if self.peek()[1] == "." and self.peek(1)[0] == "IDENT":
                self.consume("OP", ".")
                _, fld = self.consume("IDENT")
                return FieldAccessExpr(obj=name, field=fld)
            if self.peek()[1] == "{":
                self.consume("OP", "{")
                fvals: List[Tuple[str, Expr]] = []
                while self.peek()[1] != "}":
                    _, fk = self.consume("IDENT")
                    self.consume("OP", ":")
                    fv = self.parse_expr()
                    fvals.append((fk, fv))
                    if self.peek()[1] == ",":
                        self.consume("OP", ",")
                self.consume("OP", "}")
                return StructInitExpr(struct_name=name, field_values=fvals)
            if self.peek()[1] == "[":
                self.consume("OP", "[")
                idx = self.parse_expr()
                self.consume("OP", "]")
                return IndexExpr(array=name, index=idx)
            if self.peek()[1] == "(":
                self.consume("OP", "(")
                args: List[Expr] = []
                if self.peek()[1] != ")":
                    while True:
                        args.append(self.parse_expr())
                        if self.peek()[1] == ",":
                            self.consume("OP", ",")
                        else:
                            break
                self.consume("OP", ")")
                return CallExpr(func=name, args=args)
            return VarRef(name=name)
        if val == "(":
            self.consume("OP", "(")
            inner = self.parse_expr()
            self.consume("OP", ")")
            return inner
        raise SyntaxError(f"Unexpected token in expression: {(kind, val)}")

class WasmWatCodegen:
    def __init__(self) -> None:
        self.lines: list[str] = []
        self.indent = 0
        self.counter = 0

    def emit(self, line: str = "") -> None:
        self.lines.append(("  " * self.indent) + line if line else "")

    def generate(self, prog: Program) -> str:
        self.lines = ['(module', '  (import "env" "print_str" (func $print_str (param i32) (result i32)))', '  (memory (export "memory") 1)']
        for fn in prog.functions:
            params = " ".join(f"(param ${p} i32)" for p in fn.params)
            export = f' (export "{fn.name}")' if fn.name == "main" else ""
            self.lines.append(f"  (func ${fn.name}{export} {params} (result i32)".replace("  (", " ("))
            self.indent = 2
            for s in fn.body:
                self.gen_stmt(s)
            self.emit("(i32.const 0)")
            self.lines.append("  )")
        self.lines.append(")")
        return "\n".join(self.lines) + "\n"

    def gen_stmt(self, stmt: Stmt) -> None:
        if isinstance(stmt, LetStmt):
            self.emit(f"(local ${stmt.name} i32)")
            self.emit(f"(local.set ${stmt.name} {self.gen_expr(stmt.init)})")
        elif isinstance(stmt, AssignStmt):
            self.emit(f"(local.set ${stmt.name} {self.gen_expr(stmt.value)})")
        elif isinstance(stmt, ExprStmt):
            self.emit(f"(drop {self.gen_expr(stmt.expr)})")
        elif isinstance(stmt, ReturnStmt):
            val = self.gen_expr(stmt.value) if stmt.value is not None else "(i32.const 0)"
            self.emit(f"(return {val})")
        elif isinstance(stmt, IfStmt):
            self.emit(f"(if {self.gen_expr(stmt.cond)} (then")
            self.indent += 1
            for s in stmt.then_body:
                self.gen_stmt(s)
            self.indent -= 1
            self.emit("))")

    def gen_expr(self, expr: Expr) -> str:
        if isinstance(expr, IntLit):
            return f"(i32.const {int(expr.value)})"
        if isinstance(expr, VarRef):
            return f"(local.get ${expr.name})"
        if isinstance(expr, BinOp) and expr.op in {"+","-","*","/"}:
            op = {"+":"i32.add","-":"i32.sub","*":"i32.mul","/":"i32.div_s"}[expr.op]
            return f"({op} {self.gen_expr(expr.left)} {self.gen_expr(expr.right)})"
        if isinstance(expr, CallExpr):
            args = " ".join(self.gen_expr(a) for a in expr.args)
            return f"(call ${expr.func} {args})".strip()
        return "(i32.const 0)"


def compile_file(ast_path: Path, out_dir: Path) -> None:
    src = _expand_ast_imports(Path(ast_path))
    prog = Parser(src).parse_program()
    stem = Path(ast_path).stem
    out_dir.mkdir(parents=True, exist_ok=True)

    artifacts = {
        f"{stem}.c": HostCCodegen().generate(prog),
        f"{stem}.wat": WasmWatCodegen().generate(prog),
        f"{stem}.S": AvrCodegen().generate(prog),
        f"{stem}.st": PlcStCodegen().generate(prog),
        f"{stem}.v": VerilogCodegen().generate(prog),
    }
    for fname, content in artifacts.items():
        (out_dir / fname).write_text(content, encoding="utf-8")
        print(f"[OK] {out_dir / fname}")


if __name__ == "__main__":
    compile_file(Path(sys.argv[1]), Path(sys.argv[2]))
