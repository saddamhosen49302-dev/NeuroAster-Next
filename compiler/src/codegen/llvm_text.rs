//! LLVM IR text generation (step 5: assignment + while + if).

use crate::ast::{BinOp, Block, Expr, ExprKind, File, FnSig, ItemKind, Lit, Stmt, StmtKind, UnOp};
use crate::diagnostics::Diagnostic;
use crate::lexer::Span;
use std::collections::HashMap;
use std::fmt::Write;

pub fn emit_llvm(file: &File) -> Result<String, Vec<Diagnostic>> {
    let mut e = LlvmEmitter::new();
    e.emit_file(file);
    if e.errors.is_empty() { Ok(e.out) } else { Err(e.errors) }
}

#[derive(Clone)]
enum VarStore { Ssa(String), Ptr(String) }

struct LlvmEmitter {
    out: String,
    errors: Vec<Diagnostic>,
    next_tmp: usize,
    next_label: usize,
    string_pool: HashMap<String, usize>,
}

impl LlvmEmitter {
    fn new() -> Self {
        Self { out: String::new(), errors: Vec::new(), next_tmp: 0, next_label: 0, string_pool: HashMap::new() }
    }

    fn error(&mut self, msg: impl Into<String>, span: Span) {
        self.errors.push(Diagnostic::error(msg, span));
    }

    fn tmp(&mut self) -> String {
        let t = format!("%t{}", self.next_tmp);
        self.next_tmp += 1;
        t
    }

    fn label(&mut self) -> String {
        let l = format!("L{}", self.next_label);
        self.next_label += 1;
        l
    }

    fn escape_llvm_string(s: &str) -> String {
        let mut out = String::new();
        for &b in s.as_bytes() {
            if (0x20..=0x7E).contains(&b) && b != b'"' && b != b'\\' {
                out.push(b as char);
            } else {
                let _ = write!(out, "\\{:02X}", b);
            }
        }
        out
    }

    fn collect_strings_in_expr(e: &Expr, pool: &mut HashMap<String, usize>, counter: &mut usize) {
        match &e.kind {
            ExprKind::Lit(Lit::Str(s)) => {
                if !pool.contains_key(s) { pool.insert(s.clone(), *counter); *counter += 1; }
            }
            ExprKind::Call { callee, args } => {
                Self::collect_strings_in_expr(callee, pool, counter);
                for a in args { Self::collect_strings_in_expr(a, pool, counter); }
            }
            ExprKind::Binary { left, right, .. } => {
                Self::collect_strings_in_expr(left, pool, counter);
                Self::collect_strings_in_expr(right, pool, counter);
            }
            ExprKind::Unary { expr, .. } => Self::collect_strings_in_expr(expr, pool, counter),
            ExprKind::Paren(inner) => Self::collect_strings_in_expr(inner, pool, counter),
            _ => {}
        }
    }

    fn collect_strings_in_stmt(s: &Stmt, pool: &mut HashMap<String, usize>, counter: &mut usize) {
        match &s.kind {
            StmtKind::Let { init: Some(e), .. } => Self::collect_strings_in_expr(e, pool, counter),
            StmtKind::Assign { value, .. } => Self::collect_strings_in_expr(value, pool, counter),
            StmtKind::Expr(e) | StmtKind::Return(Some(e)) => Self::collect_strings_in_expr(e, pool, counter),
            StmtKind::While { cond, body } => {
                Self::collect_strings_in_expr(cond, pool, counter);
                for st in &body.stmts { Self::collect_strings_in_stmt(st, pool, counter); }
                if let Some(t) = &body.tail { Self::collect_strings_in_expr(t, pool, counter); }
            }
            _ => {}
        }
    }

    fn emit_file(&mut self, file: &File) {
        writeln!(self.out, "; ModuleID = 'aster'").ok();
        writeln!(self.out, "source_filename = \"aster\"").ok();
        writeln!(self.out).ok();
        // Pass: collect string literals and emit globals
        {
            let mut counter = 0usize;
            let mut pool = std::collections::HashMap::new();
            for item in &file.items {
                if let ItemKind::Fn(sig) = &item.kind {
                    for s in &sig.body.stmts { Self::collect_strings_in_stmt(s, &mut pool, &mut counter); }
                    if let Some(t) = &sig.body.tail { Self::collect_strings_in_expr(t, &mut pool, &mut counter); }
                }
            }
            self.string_pool = pool;
        }
        let mut sorted_strings: Vec<(&String, &usize)> = self.string_pool.iter().collect();
        sorted_strings.sort_by_key(|(_, idx)| **idx);
        for (s, idx) in &sorted_strings {
            let len = s.len() + 1;
            let escaped = Self::escape_llvm_string(s);
            writeln!(self.out, "@.str.{} = private constant [{} x i8] c\"{}\\00\"", idx, len, escaped).ok();
        }
        if !self.string_pool.is_empty() { writeln!(self.out).ok(); }
        // FFI: emit `declare` stubs for extern fns so call sites resolve.
        for item in &file.items {
            if let ItemKind::ExternBlock(eb) = &item.kind {
                for f in &eb.fns {
                    let params: Vec<&str> = f.params.iter().map(|_| "i64").collect();
                    let ret = if f.ret.is_some() { "i64" } else { "void" };
                    writeln!(self.out, "declare {} @{}({})", ret, f.name, params.join(", ")).ok();
                }
            }
        }
        // Builtin function declares - Aster provides these as runtime imports.
        // Match call-site signatures from emit_expr: i64 for int returns,
        // i64 args for print_int, i64 for print_str pointer-as-i64.
        writeln!(self.out, "declare i64 @print_int(i64)").ok();
        writeln!(self.out, "declare i64 @print_str(i64)").ok();
        writeln!(self.out, "declare i64 @print(i64)").ok();
        writeln!(self.out, "declare i64 @print_float(double)").ok();
        writeln!(self.out, "declare i64 @print_bool(i64)").ok();
        writeln!(self.out, "declare i64 @strlen(i64)").ok();
        writeln!(self.out, "declare i64 @aster_str_trim(i64)").ok();
        writeln!(self.out, "declare i64 @aster_str_trim_start(i64)").ok();
        writeln!(self.out, "declare i64 @aster_str_trim_end(i64)").ok();
        writeln!(self.out, "declare i64 @aster_str_to_uppercase(i64)").ok();
        writeln!(self.out, "declare i64 @aster_str_to_lowercase(i64)").ok();
        writeln!(self.out, "declare i64 @aster_str_replace(i64, i64, i64)").ok();
        writeln!(self.out, "declare i64 @aster_str_substring(i64, i64, i64)").ok();
        writeln!(self.out, "declare i64 @aster_str_char_at(i64, i64)").ok();
        writeln!(self.out, "declare i64 @aster_str_repeat(i64, i64)").ok();
        writeln!(self.out, "declare i64 @aster_str_pad_left(i64, i64, i64)").ok();
        writeln!(self.out, "declare i64 @aster_str_pad_right(i64, i64, i64)").ok();
        writeln!(self.out, "declare i64 @aster_str_index_of(i64, i64)").ok();
        writeln!(self.out, "declare i64 @aster_str_is_empty(i64)").ok();
        writeln!(self.out, "declare i64 @aster_str_contains(i64, i64)").ok();
        writeln!(self.out, "declare i64 @aster_str_starts_with(i64, i64)").ok();
        writeln!(self.out, "declare i64 @aster_str_ends_with(i64, i64)").ok();
        for item in &file.items {
            if let ItemKind::Fn(sig) = &item.kind {
                self.emit_fn(sig);
            }
        }
    }

    fn fn_ret(sig: &FnSig) -> &'static str {
        let is_main = sig.name == "main" && sig.params.is_empty();
        if is_main { "i32" } else if sig.ret.is_none() { "void" } else { "i64" }
    }

    fn emit_fn(&mut self, sig: &FnSig) {
        let is_main = sig.name == "main" && sig.params.is_empty();
        let ret_ty = Self::fn_ret(sig);

        write!(self.out, "define {} @{}(", ret_ty, sig.name).ok();
        if !sig.params.is_empty() {
            for (i, (pname, pty)) in sig.params.iter().enumerate() {
                if i > 0 { self.out.push_str(", "); }
                let pt = self.param_ty(pty, sig.body.span);
                write!(self.out, "{} %{}", pt, pname).ok();
            }
        }
        writeln!(self.out, ") {{").ok();
        writeln!(self.out, "entry:").ok();

        let mut locals: HashMap<String, VarStore> = HashMap::new();
        for (pname, _) in &sig.params {
            let ptr = format!("%{}_ptr", pname);
            writeln!(self.out, "  {} = alloca i64", ptr).ok();
            writeln!(self.out, "  store i64 %{}, i64* {}", pname, ptr).ok();
            locals.insert(pname.clone(), VarStore::Ptr(ptr));
        }

        let mut returned = false;
        for stmt in &sig.body.stmts {
            self.emit_stmt(stmt, &mut locals, is_main, ret_ty);
            if matches!(stmt.kind, StmtKind::Return(_)) { returned = true; break; }
        }
        if !returned {
            if let Some(tail) = &sig.body.tail {
                self.emit_return_expr(tail, &locals, is_main, ret_ty);
            } else {
                self.emit_default_return(ret_ty);
            }
        }

        writeln!(self.out, "}}").ok();
        writeln!(self.out).ok();
    }

    fn emit_stmt(&mut self, stmt: &Stmt, locals: &mut HashMap<String, VarStore>, is_main: bool, ret_ty: &str) {
        match &stmt.kind {
            StmtKind::Let { mutable, name, init, .. } => {
                if *mutable {
                    let ptr = format!("%{}_ptr", name);
                    writeln!(self.out, "  {} = alloca i64", ptr).ok();
                    let val = init.as_ref().map(|e| self.emit_expr(e, locals)).unwrap_or_else(|| "0".to_string());
                    writeln!(self.out, "  store i64 {}, i64* {}", val, ptr).ok();
                    locals.insert(name.clone(), VarStore::Ptr(ptr));
                } else {
                    let val = match init { Some(e) => self.emit_expr(e, locals), None => "0".to_string() };
                    let ssa = format!("%{}", name);
                    writeln!(self.out, "  {} = add i64 0, {}", ssa, val).ok();
                    locals.insert(name.clone(), VarStore::Ssa(ssa));
                }
            }
            StmtKind::Assign { target, value } => {
                if let ExprKind::Path(segs) = &target.kind {
                    if segs.len() == 1 {
                        let name = &segs[0];
                        let val = self.emit_expr(value, locals);
                        match locals.get(name).cloned() {
                            Some(VarStore::Ptr(ptr)) => { writeln!(self.out, "  store i64 {}, i64* {}", val, ptr).ok(); }
                            _ => self.error(format!("cannot assign to `{}` (not let mut)", name), stmt.span),
                        }
                    }
                }
            }
            StmtKind::Expr(e) => match &e.kind {
                ExprKind::If { cond, then_block, else_branch } => {
                    self.emit_if_stmt(cond, then_block, else_branch.as_deref(), locals, is_main, ret_ty);
                }
                ExprKind::Block(b) => {
                    for s in &b.stmts { self.emit_stmt(s, locals, is_main, ret_ty); }
                }
                _ => { let _ = self.emit_expr(e, locals); }
            },
            StmtKind::While { cond, body } => self.emit_while(cond, body, locals, is_main, ret_ty),
            StmtKind::Return(Some(e)) => self.emit_return_expr(e, locals, is_main, ret_ty),
            StmtKind::Return(None) => self.emit_default_return(ret_ty),
            _ => self.error("step 5: unsupported statement", stmt.span),
        }
    }

    fn emit_if_stmt(&mut self, cond: &Expr, then_block: &Block, else_branch: Option<&Expr>, locals: &mut HashMap<String, VarStore>, is_main: bool, ret_ty: &str) {
        let then_lbl = self.label();
        let else_lbl = self.label();
        let end_lbl = self.label();
        let cond_val = self.emit_expr(cond, locals);
        let cmp = self.tmp();
        writeln!(self.out, "  {} = icmp ne i64 {}, 0", cmp, cond_val).ok();
        let else_target = if else_branch.is_some() { &else_lbl } else { &end_lbl };
        writeln!(self.out, "  br i1 {}, label %{}, label %{}", cmp, then_lbl, else_target).ok();

        writeln!(self.out, "{}:", then_lbl).ok();
        for s in &then_block.stmts { self.emit_stmt(s, locals, is_main, ret_ty); }
        if !block_ends_with_return(then_block) {
            writeln!(self.out, "  br label %{}", end_lbl).ok();
        }

        if let Some(eb) = else_branch {
            writeln!(self.out, "{}:", else_lbl).ok();
            if let ExprKind::Block(b) = &eb.kind {
                for s in &b.stmts { self.emit_stmt(s, locals, is_main, ret_ty); }
                if !block_ends_with_return(b) {
                    writeln!(self.out, "  br label %{}", end_lbl).ok();
                }
            } else {
                writeln!(self.out, "  br label %{}", end_lbl).ok();
            }
        }

        writeln!(self.out, "{}:", end_lbl).ok();
    }

    fn emit_while(&mut self, cond: &Expr, body: &Block, locals: &mut HashMap<String, VarStore>, is_main: bool, ret_ty: &str) {
        let start = self.label();
        let body_lbl = self.label();
        let end = self.label();
        writeln!(self.out, "  br label %{}", start).ok();
        writeln!(self.out, "{}:", start).ok();
        let cond_val = self.emit_expr(cond, locals);
        let cmp = self.tmp();
        writeln!(self.out, "  {} = icmp ne i64 {}, 0", cmp, cond_val).ok();
        writeln!(self.out, "  br i1 {}, label %{}, label %{}", cmp, body_lbl, end).ok();
        writeln!(self.out, "{}:", body_lbl).ok();
        for s in &body.stmts { self.emit_stmt(s, locals, is_main, ret_ty); }
        writeln!(self.out, "  br label %{}", start).ok();
        writeln!(self.out, "{}:", end).ok();
    }

    fn emit_return_expr(&mut self, e: &Expr, locals: &HashMap<String, VarStore>, is_main: bool, ret_ty: &str) {
        if is_main {
            if let ExprKind::Lit(Lit::Int(s)) = &e.kind {
                writeln!(self.out, "  ret i32 {}", s).ok();
                return;
            }
            let val = self.emit_expr(e, locals);
            writeln!(self.out, "  %_ret = trunc i64 {} to i32", val).ok();
            writeln!(self.out, "  ret i32 %_ret").ok();
        } else {
            match ret_ty {
                "i64" => { let v = self.emit_expr(e, locals); writeln!(self.out, "  ret i64 {}", v).ok(); }
                _ => { let _ = self.emit_expr(e, locals); writeln!(self.out, "  ret void").ok(); }
            }
        }
    }

    fn emit_default_return(&mut self, ret_ty: &str) {
        match ret_ty {
            "i32" => { writeln!(self.out, "  ret i32 0").ok(); }
            "i64" => { writeln!(self.out, "  ret i64 0").ok(); }
            _ => { writeln!(self.out, "  ret void").ok(); }
        }
    }

    fn emit_expr(&mut self, e: &Expr, locals: &HashMap<String, VarStore>) -> String {
        match &e.kind {
            ExprKind::Lit(Lit::Int(s)) => s.clone(),
            ExprKind::Lit(Lit::Bool(b)) => if *b { "1".to_string() } else { "0".to_string() },
            ExprKind::Path(segs) if segs.len() == 1 => {
                match locals.get(&segs[0]) {
                    Some(VarStore::Ssa(s)) => s.clone(),
                    Some(VarStore::Ptr(p)) => {
                        let t = self.tmp();
                        writeln!(self.out, "  {} = load i64, i64* {}", t, p).ok();
                        t
                    }
                    None => { self.error(format!("undefined variable `{}`", segs[0]), e.span); "0".to_string() }
                }
            }
            ExprKind::Paren(inner) => self.emit_expr(inner, locals),
            ExprKind::Unary { op, expr } => {
                let inner = self.emit_expr(expr, locals);
                let t = self.tmp();
                match op {
                    UnOp::Neg => { writeln!(self.out, "  {} = sub i64 0, {}", t, inner).ok(); t }
                    UnOp::Not => { writeln!(self.out, "  {} = xor i64 {}, -1", t, inner).ok(); t }
                    _ => { self.error("step 5: unsupported unary", e.span); "0".to_string() }
                }
            }
            ExprKind::Binary { op, left, right } => {
                let l = self.emit_expr(left, locals);
                let r = self.emit_expr(right, locals);
                let t = self.tmp();
                match op {
                    BinOp::Add => { writeln!(self.out, "  {} = add i64 {}, {}", t, l, r).ok(); t }
                    BinOp::Sub => { writeln!(self.out, "  {} = sub i64 {}, {}", t, l, r).ok(); t }
                    BinOp::Mul => { writeln!(self.out, "  {} = mul i64 {}, {}", t, l, r).ok(); t }
                    BinOp::Div => { writeln!(self.out, "  {} = sdiv i64 {}, {}", t, l, r).ok(); t }
                    BinOp::Rem => { writeln!(self.out, "  {} = srem i64 {}, {}", t, l, r).ok(); t }
                    BinOp::BitAnd => { writeln!(self.out, "  {} = and i64 {}, {}", t, l, r).ok(); t }
                    BinOp::BitOr => { writeln!(self.out, "  {} = or i64 {}, {}", t, l, r).ok(); t }
                    BinOp::BitXor => { writeln!(self.out, "  {} = xor i64 {}, {}", t, l, r).ok(); t }
                    BinOp::Shl => { writeln!(self.out, "  {} = shl i64 {}, {}", t, l, r).ok(); t }
                    BinOp::Shr => { writeln!(self.out, "  {} = ashr i64 {}, {}", t, l, r).ok(); t }
                    BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                        let cmp = self.tmp();
                        let opc = match op { BinOp::Eq=>"eq", BinOp::Ne=>"ne", BinOp::Lt=>"slt", BinOp::Le=>"sle", BinOp::Gt=>"sgt", BinOp::Ge=>"sge", _=>unreachable!("comparison outer arm filtered Eq|Ne|Lt|Le|Gt|Ge, inner match should never see other variants") };
                        writeln!(self.out, "  {} = icmp {} i64 {}, {}", cmp, opc, l, r).ok();
                        writeln!(self.out, "  {} = zext i1 {} to i64", t, cmp).ok();
                        t
                    }
                    BinOp::And | BinOp::Or => {
                        let a = self.tmp(); let b = self.tmp(); let c = self.tmp();
                        writeln!(self.out, "  {} = icmp ne i64 {}, 0", a, l).ok();
                        writeln!(self.out, "  {} = icmp ne i64 {}, 0", b, r).ok();
                        if matches!(op, BinOp::And) {
                            writeln!(self.out, "  {} = and i1 {}, {}", c, a, b).ok();
                        } else {
                            writeln!(self.out, "  {} = or i1 {}, {}", c, a, b).ok();
                        }
                        writeln!(self.out, "  {} = zext i1 {} to i64", t, c).ok();
                        t
                    }
                }
            }
            ExprKind::Call { callee, args } => {
                let name = match &callee.kind {
                    ExprKind::Path(segs) if segs.len() == 1 => segs[0].clone(),
                    _ => { self.error("step 5: only direct calls", callee.span); return "0".to_string(); }
                };
                let mut arg_strs = Vec::new();
                for arg in args { arg_strs.push(self.emit_expr(arg, locals)); }
                let t = self.tmp();
                write!(self.out, "  {} = call i64 @{}(", t, name).ok();
                for (i, a) in arg_strs.iter().enumerate() {
                    if i > 0 { self.out.push_str(", "); }
                    write!(self.out, "i64 {}", a).ok();
                }
                writeln!(self.out, ")").ok();
                t
            }
            ExprKind::Lit(Lit::Str(s)) => {
                let idx = self.string_pool.get(s).copied().unwrap_or(0);
                let len = s.len() + 1;
                let gep = self.tmp();
                writeln!(self.out, "  {} = getelementptr inbounds [{} x i8], [{} x i8]* @.str.{}, i32 0, i32 0", gep, len, len, idx).ok();
                let as_i64 = self.tmp();
                writeln!(self.out, "  {} = ptrtoint i8* {} to i64", as_i64, gep).ok();
                as_i64
            }
            _ => { self.error("step 5: unsupported expression", e.span); "0".to_string() }
        }
    }

    fn param_ty(&mut self, ty: &crate::ast::Ty, span: Span) -> &'static str {
        use crate::ast::TyKind;
        match &ty.kind {
            TyKind::Path(segs) if segs.len() == 1 && segs[0] == "int" => "i64",
            _ => { self.error("step 5 supports only int params", span); "i64" }
        }
    }
}

fn block_ends_with_return(block: &Block) -> bool {
    matches!(block.stmts.last().map(|s| &s.kind), Some(StmtKind::Return(_)))
}