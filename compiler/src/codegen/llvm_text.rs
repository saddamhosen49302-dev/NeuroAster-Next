//! LLVM IR text generation (step 5 + capturing HRTB closures).

use crate::ast::{BinOp, Block, Expr, ExprKind, File, FnSig, ItemKind, Lit, Stmt, StmtKind, UnOp};
use crate::diagnostics::Diagnostic;
use crate::lexer::Span;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt::Write;

pub fn emit_llvm(file: &File) -> Result<String, Vec<Diagnostic>> {
    let mut e = LlvmEmitter::new();
    e.emit_file(file);
    if e.errors.is_empty() {
        Ok(e.out)
    } else {
        Err(e.errors)
    }
}

#[derive(Clone)]
enum VarStore {
    Ssa(String),
    Ptr(String),
    /// Closure variable bound to synthesized `@__closure_N` with env `i64` pointer.
    Closure {
        id: usize,
        env_i64: String,
    },
}

struct ClosureInfo {
    id: usize,
    params: Vec<String>,
    captures: Vec<String>,
    by_ref_captures: HashSet<String>,
    body: Expr,
    is_void: bool,
}

struct LlvmEmitter {
    out: String,
    errors: Vec<Diagnostic>,
    next_tmp: usize,
    next_label: usize,
    next_closure: usize,
    string_pool: HashMap<String, usize>,
    closures: Vec<ClosureInfo>,
    float_vars: HashSet<String>,
    fn_ret_floats: HashSet<String>,
}

impl LlvmEmitter {
    fn new() -> Self {
        Self {
            out: String::new(),
            errors: Vec::new(),
            next_tmp: 0,
            next_label: 0,
            next_closure: 0,
            string_pool: HashMap::new(),
            closures: Vec::new(),
            float_vars: HashSet::new(),
            fn_ret_floats: HashSet::new(),
        }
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
                if !pool.contains_key(s) {
                    pool.insert(s.clone(), *counter);
                    *counter += 1;
                }
            }
            ExprKind::Call { callee, args } => {
                Self::collect_strings_in_expr(callee, pool, counter);
                for a in args {
                    Self::collect_strings_in_expr(a, pool, counter);
                }
            }
            ExprKind::Binary { left, right, .. } => {
                Self::collect_strings_in_expr(left, pool, counter);
                Self::collect_strings_in_expr(right, pool, counter);
            }
            ExprKind::Unary { expr, .. } | ExprKind::Paren(expr) | ExprKind::Cast { expr, .. } => {
                Self::collect_strings_in_expr(expr, pool, counter);
            }
            ExprKind::Closure { body, .. } => Self::collect_strings_in_expr(body, pool, counter),
            ExprKind::StructLit { fields, .. } => {
                for (_, fe) in fields {
                    Self::collect_strings_in_expr(fe, pool, counter);
                }
            }
            ExprKind::Block(b) => {
                for st in &b.stmts {
                    Self::collect_strings_in_stmt(st, pool, counter);
                }
                if let Some(t) = &b.tail {
                    Self::collect_strings_in_expr(t, pool, counter);
                }
            }
            ExprKind::If { cond, then_block, else_branch } => {
                Self::collect_strings_in_expr(cond, pool, counter);
                for st in &then_block.stmts {
                    Self::collect_strings_in_stmt(st, pool, counter);
                }
                if let Some(t) = &then_block.tail {
                    Self::collect_strings_in_expr(t, pool, counter);
                }
                if let Some(eb) = else_branch {
                    Self::collect_strings_in_expr(eb, pool, counter);
                }
            }
            _ => {}
        }
    }

    fn collect_strings_in_stmt(s: &Stmt, pool: &mut HashMap<String, usize>, counter: &mut usize) {
        match &s.kind {
            StmtKind::Let { init: Some(e), .. } => Self::collect_strings_in_expr(e, pool, counter),
            StmtKind::Assign { value, .. } => Self::collect_strings_in_expr(value, pool, counter),
            StmtKind::Expr(e) | StmtKind::Return(Some(e)) => {
                Self::collect_strings_in_expr(e, pool, counter)
            }
            StmtKind::While { cond, body } => {
                Self::collect_strings_in_expr(cond, pool, counter);
                for st in &body.stmts {
                    Self::collect_strings_in_stmt(st, pool, counter);
                }
                if let Some(t) = &body.tail {
                    Self::collect_strings_in_expr(t, pool, counter);
                }
            }
            _ => {}
        }
    }

    fn collect_free_vars(e: &Expr, bound: &HashSet<String>, out: &mut BTreeSet<String>) {
        match &e.kind {
            ExprKind::Path(segs) if segs.len() == 1 => {
                let name = &segs[0];
                if !bound.contains(name) {
                    out.insert(name.clone());
                }
            }
            ExprKind::Unary { expr, .. } | ExprKind::Paren(expr) | ExprKind::Cast { expr, .. } => {
                Self::collect_free_vars(expr, bound, out);
            }
            ExprKind::Binary { left, right, .. } => {
                Self::collect_free_vars(left, bound, out);
                Self::collect_free_vars(right, bound, out);
            }
            ExprKind::Call { callee, args } => {
                if !matches!(&callee.kind, ExprKind::Path(segs) if segs.len() == 1) {
                    Self::collect_free_vars(callee, bound, out);
                }
                for a in args {
                    Self::collect_free_vars(a, bound, out);
                }
            }
            ExprKind::Field { object, .. } => Self::collect_free_vars(object, bound, out),
            ExprKind::Index { object, index } => {
                Self::collect_free_vars(object, bound, out);
                Self::collect_free_vars(index, bound, out);
            }
            ExprKind::StructLit { fields, .. } => {
                for (_, fe) in fields {
                    Self::collect_free_vars(fe, bound, out);
                }
            }
            ExprKind::Block(b) => {
                let mut inner_bound = bound.clone();
                for st in &b.stmts {
                    Self::collect_free_vars_stmt(st, &mut inner_bound, out);
                }
                if let Some(t) = &b.tail {
                    Self::collect_free_vars(t, &inner_bound, out);
                }
            }
            ExprKind::If { cond, then_block, else_branch } => {
                Self::collect_free_vars(cond, bound, out);
                let mut tb = bound.clone();
                for st in &then_block.stmts {
                    Self::collect_free_vars_stmt(st, &mut tb, out);
                }
                if let Some(t) = &then_block.tail {
                    Self::collect_free_vars(t, &tb, out);
                }
                if let Some(eb) = else_branch {
                    Self::collect_free_vars(eb, bound, out);
                }
            }
            ExprKind::Closure { params, body, .. } => {
                let mut cb = bound.clone();
                for (p, _) in params {
                    cb.insert(p.clone());
                }
                Self::collect_free_vars(body, &cb, out);
            }
            _ => {}
        }
    }

    fn collect_free_vars_stmt(
        s: &Stmt,
        bound: &mut HashSet<String>,
        out: &mut BTreeSet<String>,
    ) {
        match &s.kind {
            StmtKind::Let { name, init, .. } => {
                if let Some(e) = init {
                    Self::collect_free_vars(e, bound, out);
                }
                bound.insert(name.clone());
            }
            StmtKind::Assign { target, value } => {
                Self::collect_free_vars(target, bound, out);
                Self::collect_free_vars(value, bound, out);
            }
            StmtKind::Expr(e) | StmtKind::Return(Some(e)) => {
                Self::collect_free_vars(e, bound, out);
            }
            StmtKind::While { cond, body } => {
                Self::collect_free_vars(cond, bound, out);
                let mut wb = bound.clone();
                for st in &body.stmts {
                    Self::collect_free_vars_stmt(st, &mut wb, out);
                }
                if let Some(t) = &body.tail {
                    Self::collect_free_vars(t, &wb, out);
                }
            }
            _ => {}
        }
    }

    fn collect_mutated_vars_expr(e: &Expr, out: &mut BTreeSet<String>) {
        match &e.kind {
            ExprKind::Block(b) => {
                for st in &b.stmts {
                    Self::collect_mutated_vars_stmt(st, out);
                }
                if let Some(t) = &b.tail {
                    Self::collect_mutated_vars_expr(t, out);
                }
            }
            ExprKind::If { cond, then_block, else_branch } => {
                Self::collect_mutated_vars_expr(cond, out);
                for st in &then_block.stmts {
                    Self::collect_mutated_vars_stmt(st, out);
                }
                if let Some(t) = &then_block.tail {
                    Self::collect_mutated_vars_expr(t, out);
                }
                if let Some(eb) = else_branch {
                    Self::collect_mutated_vars_expr(eb, out);
                }
            }
            ExprKind::Paren(inner) | ExprKind::Unary { expr: inner, .. } | ExprKind::Cast { expr: inner, .. } => {
                Self::collect_mutated_vars_expr(inner, out);
            }
            ExprKind::Binary { left, right, .. } => {
                Self::collect_mutated_vars_expr(left, out);
                Self::collect_mutated_vars_expr(right, out);
            }
            _ => {}
        }
    }

    fn collect_mutated_vars_stmt(s: &Stmt, out: &mut BTreeSet<String>) {
        match &s.kind {
            StmtKind::Assign { target, value } => {
                if let ExprKind::Path(segs) = &target.kind {
                    if segs.len() == 1 {
                        out.insert(segs[0].clone());
                    }
                }
                Self::collect_mutated_vars_expr(value, out);
            }
            StmtKind::Let { init: Some(e), .. } | StmtKind::Expr(e) | StmtKind::Return(Some(e)) => {
                Self::collect_mutated_vars_expr(e, out);
            }
            StmtKind::While { cond, body } => {
                Self::collect_mutated_vars_expr(cond, out);
                for st in &body.stmts {
                    Self::collect_mutated_vars_stmt(st, out);
                }
                if let Some(t) = &body.tail {
                    Self::collect_mutated_vars_expr(t, out);
                }
            }
            _ => {}
        }
    }
    fn llvm_fn_ptr_ty(param_count: usize, is_void: bool) -> String {
        let ret = if is_void { "void" } else { "i64" };
        let params = vec!["i64"; param_count].join(", ");
        format!("{} ({})*", ret, params)
    }

    fn emit_file(&mut self, file: &File) {
        writeln!(self.out, "; ModuleID = 'aster'").ok();
        writeln!(self.out, "source_filename = \"aster\"").ok();
        let dbg_ast = format!("{:?}", file);
        let uses_ai = dbg_ast.contains("\"nn_")
            || dbg_ast.contains("\"cnn_")
            || dbg_ast.contains("\"snn_")
            || dbg_ast.contains("\"onnx_")
            || dbg_ast.contains("\"tensor_")
            || dbg_ast.contains("Conv2d")
            || dbg_ast.contains("MaxPool2d")
            || dbg_ast.contains("LIFLayer")
            || dbg_ast.contains("LIFStep")
            || dbg_ast.contains("কনভ")
            || dbg_ast.contains("স্পাইক");        if uses_ai {
            writeln!(self.out, "; NeuroAster Neuromorphic SNN LIF & Neural MAC Core (LLVM IR)").ok();
            writeln!(self.out, "define i32 @aster_snn_lif_step(i32 %v_mem, i32 %cur, i32 %thresh) {{").ok();
            writeln!(self.out, "  %leak = ashr i32 %v_mem, 1").ok();
            writeln!(self.out, "  %sum = add i32 %leak, %cur").ok();
            writeln!(self.out, "  %fired = icmp sge i32 %sum, %thresh").ok();
            writeln!(self.out, "  %res = zext i1 %fired to i32").ok();
            writeln!(self.out, "  ret i32 %res").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "define i32 @aster_nn_mac(i32 %acc, i32 %w, i32 %x) {{").ok();
            writeln!(self.out, "  %prod = mul i32 %w, %x").ok();
            writeln!(self.out, "  %next = add i32 %acc, %prod").ok();
            writeln!(self.out, "  ret i32 %next").ok();
            writeln!(self.out, "}}").ok();
        }
        writeln!(self.out).ok();

        // Pass: collect string literals and emit globals
        {
            let mut counter = 0usize;
            let mut pool = HashMap::new();
            for item in &file.items {
                if let ItemKind::Fn(sig) = &item.kind {
                    for s in &sig.body.stmts {
                        Self::collect_strings_in_stmt(s, &mut pool, &mut counter);
                    }
                    if let Some(t) = &sig.body.tail {
                        Self::collect_strings_in_expr(t, &mut pool, &mut counter);
                    }
                }
            }
            self.string_pool = pool;
        }
        let mut sorted_strings: Vec<(&String, &usize)> = self.string_pool.iter().collect();
        sorted_strings.sort_by_key(|(_, idx)| **idx);
        for (s, idx) in &sorted_strings {
            let len = s.len() + 1;
            let escaped = Self::escape_llvm_string(s);
            writeln!(
                self.out,
                "@.str.{} = private constant [{} x i8] c\"{}\\00\"",
                idx, len, escaped
            )
            .ok();
        }
        if !self.string_pool.is_empty() {
            writeln!(self.out).ok();
        }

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
        writeln!(self.out, "declare i64 @print_int(i64)").ok();
        writeln!(self.out, "declare i64 @print_str(i64)").ok();
        writeln!(self.out, "declare i64 @print(i64)").ok();
        writeln!(self.out, "declare i64 @print_float(double)").ok();
        writeln!(self.out, "declare i64 @print_bool(i64)").ok();
        writeln!(self.out, "declare i64 @strlen(i64)").ok();
        writeln!(self.out, "declare i64 @aster_str_trim(i64)").ok();
        writeln!(self.out, "declare i64 @aster_str_trim_start(i64)").ok();
        writeln!(self.out, "declare i64 @aster_str_trim_end(i64)").ok();
        writeln!(self.out, "declare i64 @aster_str_split(i64, i64)").ok();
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
        writeln!(self.out, "declare double @llvm.sqrt.f64(double)").ok();
        writeln!(self.out, "declare double @llvm.pow.f64(double, double)").ok();
        writeln!(self.out, "declare double @llvm.sin.f64(double)").ok();
        writeln!(self.out, "declare double @llvm.cos.f64(double)").ok();
        writeln!(self.out, "declare double @tan(double)").ok();
        writeln!(self.out, "declare double @llvm.floor.f64(double)").ok();
        writeln!(self.out, "declare double @llvm.ceil.f64(double)").ok();
        writeln!(self.out, "declare double @llvm.round.f64(double)").ok();
        writeln!(self.out, "declare double @llvm.fabs.f64(double)").ok();
        writeln!(self.out, "declare double @llvm.minnum.f64(double, double)").ok();
        writeln!(self.out, "declare double @llvm.maxnum.f64(double, double)").ok();

        self.fn_ret_floats.clear();
        for item in &file.items {
            if let ItemKind::Fn(sig) = &item.kind {
                if sig.ret.as_ref().map(Self::is_float_ty).unwrap_or(false) {
                    self.fn_ret_floats.insert(sig.name.clone());
                }
            }
        }

        for item in &file.items {
            if let ItemKind::Fn(sig) = &item.kind {
                self.emit_fn(sig);
            }
        }

        // Emit synthesized closure implementations + trampolines collected during function emission.
        let collected_closures = std::mem::take(&mut self.closures);
        for c in collected_closures {
            self.emit_closure_and_trampoline(&c);
        }
    }

    fn emit_closure_and_trampoline(&mut self, c: &ClosureInfo) {
        let ret_ty = if c.is_void { "void" } else { "i64" };
        let fn_name = format!("__closure_{}", c.id);
        let tramp_name = format!("__closure_{}_trampoline", c.id);

        // 1. Emit @__closure_N(i64 %p0, ..., i64 %__env)
        write!(self.out, "define internal {} @{}(", ret_ty, fn_name).ok();
        for (i, p) in c.params.iter().enumerate() {
            if i > 0 {
                self.out.push_str(", ");
            }
            write!(self.out, "i64 %{}", p).ok();
        }
        if !c.params.is_empty() {
            self.out.push_str(", ");
        }
        writeln!(self.out, "i64 %__env) {{").ok();
        writeln!(self.out, "entry:").ok();

        let mut locals: HashMap<String, VarStore> = HashMap::new();
        for p in &c.params {
            locals.insert(p.clone(), VarStore::Ssa(format!("%{}", p)));
        }

        if !c.captures.is_empty() {
            let k = c.captures.len();
            let env_ptr = self.tmp();
            writeln!(self.out, "  {} = inttoptr i64 %__env to [{} x i64]*", env_ptr, k).ok();
            for (idx, cap_name) in c.captures.iter().enumerate() {
                let gep = self.tmp();
                let val = self.tmp();
                writeln!(
                    self.out,
                    "  {} = getelementptr inbounds [{} x i64], [{} x i64]* {}, i64 0, i64 {}",
                    gep, k, k, env_ptr, idx
                )
                .ok();
                writeln!(self.out, "  {} = load i64, i64* {}", val, gep).ok();
                if c.by_ref_captures.contains(cap_name) {
                    let cap_ptr = self.tmp();
                    writeln!(self.out, "  {} = inttoptr i64 {} to i64*", cap_ptr, val).ok();
                    locals.insert(cap_name.clone(), VarStore::Ptr(cap_ptr));
                } else {
                    locals.insert(cap_name.clone(), VarStore::Ssa(val));
                }
            }
        }

        if let ExprKind::Block(b) = &c.body.kind {
            let mut body_locals = locals.clone();
            let mut returned = false;
            for stmt in &b.stmts {
                self.emit_stmt(stmt, &mut body_locals, false, ret_ty);
                if matches!(stmt.kind, StmtKind::Return(_)) {
                    returned = true;
                    break;
                }
            }
            if !returned {
                if let Some(tail) = &b.tail {
                    self.emit_return_expr(tail, &body_locals, false, ret_ty);
                } else {
                    self.emit_default_return(ret_ty);
                }
            }
        } else {
            self.emit_return_expr(&c.body, &locals, false, ret_ty);
        }
        writeln!(self.out, "}}").ok();
        writeln!(self.out).ok();

        // 2. Emit @__closure_N_trampoline(i64 %p0, ..., i64 %__raw_env)
        write!(self.out, "define internal {} @{}(", ret_ty, tramp_name).ok();
        for (i, p) in c.params.iter().enumerate() {
            if i > 0 {
                self.out.push_str(", ");
            }
            write!(self.out, "i64 %{}", p).ok();
        }
        if !c.params.is_empty() {
            self.out.push_str(", ");
        }
        writeln!(self.out, "i64 %__raw_env) {{").ok();
        writeln!(self.out, "entry:").ok();

        let mut call_args: Vec<String> = c.params.iter().map(|p| format!("i64 %{}", p)).collect();
        call_args.push("i64 %__raw_env".to_string());
        if c.is_void {
            writeln!(self.out, "  call void @{}({})", fn_name, call_args.join(", ")).ok();
            writeln!(self.out, "  ret void").ok();
        } else {
            let res = self.tmp();
            writeln!(self.out, "  {} = call i64 @{}({})", res, fn_name, call_args.join(", ")).ok();
            writeln!(self.out, "  ret i64 {}", res).ok();
        }
        writeln!(self.out, "}}").ok();
        writeln!(self.out).ok();
    }

    fn fn_ret(sig: &FnSig) -> &'static str {
        let is_main = sig.name == "main" && sig.params.is_empty();
        if is_main {
            "i32"
        } else if sig.ret.is_none() {
            "void"
        } else {
            "i64"
        }
    }

    fn emit_fn(&mut self, sig: &FnSig) {
        let is_main = sig.name == "main" && sig.params.is_empty();
        let ret_ty = Self::fn_ret(sig);

        write!(self.out, "define {} @{}(", ret_ty, sig.name).ok();
        if !sig.params.is_empty() {
            for (i, (pname, pty)) in sig.params.iter().enumerate() {
                if i > 0 {
                    self.out.push_str(", ");
                }
                let pt = self.param_ty(pty, sig.body.span);
                write!(self.out, "{} %{}", pt, pname).ok();
            }
        }
        writeln!(self.out, ") {{").ok();
        writeln!(self.out, "entry:").ok();

        // Special indirect call lowering for monomorphized capturing HRTB trampoline wrappers:
        // aster_call_capfn_<sig>(__cap_fn: aster_capfn_<sig>, __a0: ..., ...) -> ret
        if sig.name.starts_with("aster_call_capfn_") && !sig.params.is_empty() {
            let cap_param = &sig.params[0].0;
            let user_params = &sig.params[1..];
            let pair_ptr = self.tmp();
            writeln!(self.out, "  {} = inttoptr i64 %{} to [2 x i64]*", pair_ptr, cap_param).ok();

            let fn_slot = self.tmp();
            let fn_i64 = self.tmp();
            writeln!(
                self.out,
                "  {} = getelementptr inbounds [2 x i64], [2 x i64]* {}, i64 0, i64 0",
                fn_slot, pair_ptr
            )
            .ok();
            writeln!(self.out, "  {} = load i64, i64* {}", fn_i64, fn_slot).ok();

            let env_slot = self.tmp();
            let env_i64 = self.tmp();
            writeln!(
                self.out,
                "  {} = getelementptr inbounds [2 x i64], [2 x i64]* {}, i64 0, i64 1",
                env_slot, pair_ptr
            )
            .ok();
            writeln!(self.out, "  {} = load i64, i64* {}", env_slot, env_slot).ok();

            let fn_ptr_ty = Self::llvm_fn_ptr_ty(user_params.len() + 1, ret_ty == "void");
            let fn_ptr = self.tmp();
            writeln!(self.out, "  {} = inttoptr i64 {} to {}", fn_ptr, fn_i64, fn_ptr_ty).ok();

            let mut call_args: Vec<String> = user_params
                .iter()
                .map(|(pname, _)| format!("i64 %{}", pname))
                .collect();
            call_args.push(format!("i64 {}", env_i64));

            if ret_ty == "void" {
                writeln!(self.out, "  call void {}({})", fn_ptr, call_args.join(", ")).ok();
                writeln!(self.out, "  ret void").ok();
            } else {
                let res = self.tmp();
                writeln!(self.out, "  {} = call i64 {}({})", res, fn_ptr, call_args.join(", ")).ok();
                writeln!(self.out, "  ret i64 {}", res).ok();
            }
            writeln!(self.out, "}}").ok();
            writeln!(self.out).ok();
            return;
        }

        self.float_vars.clear();
        let mut locals: HashMap<String, VarStore> = HashMap::new();
        for (pname, pty) in &sig.params {
            if Self::is_float_ty(pty) {
                self.float_vars.insert(pname.clone());
            }
            let ptr = format!("%{}_ptr", pname);
            writeln!(self.out, "  {} = alloca i64", ptr).ok();
            writeln!(self.out, "  store i64 %{}, i64* {}", pname, ptr).ok();
            locals.insert(pname.clone(), VarStore::Ptr(ptr));
        }

        let mut returned = false;
        for stmt in &sig.body.stmts {
            self.emit_stmt(stmt, &mut locals, is_main, ret_ty);
            if matches!(stmt.kind, StmtKind::Return(_)) {
                returned = true;
                break;
            }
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

    fn bind_closure_expr(
        &mut self,
        params: &[(String, crate::ast::Ty)],
        ret: Option<&crate::ast::Ty>,
        body: &Expr,
        locals: &HashMap<String, VarStore>,
    ) -> (usize, String) {
        let id = self.next_closure;
        self.next_closure += 1;

        let mut bound = HashSet::new();
        for (p, _) in params {
            bound.insert(p.clone());
        }
        let mut free = BTreeSet::new();
        Self::collect_free_vars(body, &bound, &mut free);
        let captures: Vec<String> = free
            .into_iter()
            .filter(|name| locals.contains_key(name))
            .collect();

        let mut mutated = BTreeSet::new();
        Self::collect_mutated_vars_expr(body, &mut mutated);
        let mut by_ref_captures = HashSet::new();
        for cap_name in &captures {
            if mutated.contains(cap_name) {
                if let Some(VarStore::Ptr(_)) = locals.get(cap_name) {
                    by_ref_captures.insert(cap_name.clone());
                } else {
                    self.error(
                        format!("cannot mutate captured variable `{}` (not `let mut`)", cap_name),
                        body.span,
                    );
                }
            }
        }

        let env_i64 = if captures.is_empty() {
            "0".to_string()
        } else {
            let k = captures.len();
            let env_alloca = self.tmp();
            writeln!(self.out, "  {} = alloca [{} x i64]", env_alloca, k).ok();
            for (idx, cap_name) in captures.iter().enumerate() {
                let cap_val = if by_ref_captures.contains(cap_name) {
                    if let Some(VarStore::Ptr(p)) = locals.get(cap_name) {
                        let addr_i64 = self.tmp();
                        writeln!(self.out, "  {} = ptrtoint i64* {} to i64", addr_i64, p).ok();
                        addr_i64
                    } else {
                        "0".to_string()
                    }
                } else {
                    self.load_var_i64(cap_name, locals, body.span)
                };
                let slot = self.tmp();
                writeln!(
                    self.out,
                    "  {} = getelementptr inbounds [{} x i64], [{} x i64]* {}, i64 0, i64 {}",
                    slot, k, k, env_alloca, idx
                )
                .ok();
                writeln!(self.out, "  store i64 {}, i64* {}", cap_val, slot).ok();
            }
            let as_i64 = self.tmp();
            writeln!(self.out, "  {} = ptrtoint [{} x i64]* {} to i64", as_i64, k, env_alloca).ok();
            as_i64
        };

        self.closures.push(ClosureInfo {
            id,
            params: params.iter().map(|(p, _)| p.clone()).collect(),
            captures,
            by_ref_captures,
            body: body.clone(),
            is_void: ret.is_none() && false,
        });

        (id, env_i64)
    }

    fn load_var_i64(
        &mut self,
        name: &str,
        locals: &HashMap<String, VarStore>,
        span: Span,
    ) -> String {
        match locals.get(name) {
            Some(VarStore::Ssa(s)) => s.clone(),
            Some(VarStore::Ptr(p)) => {
                let t = self.tmp();
                writeln!(self.out, "  {} = load i64, i64* {}", t, p).ok();
                t
            }
            Some(VarStore::Closure { env_i64, .. }) => env_i64.clone(),
            None => {
                self.error(format!("undefined variable `{}`", name), span);
                "0".to_string()
            }
        }
    }

    fn emit_stmt(
        &mut self,
        stmt: &Stmt,
        locals: &mut HashMap<String, VarStore>,
        is_main: bool,
        ret_ty: &str,
    ) {
        match &stmt.kind {
            StmtKind::Let { mutable, name, ty, init, .. } => {
                if ty.as_ref().map(Self::is_float_ty).unwrap_or(false)
                    || init.as_ref().map(|e| self.is_float_expr(e)).unwrap_or(false)
                {
                    self.float_vars.insert(name.clone());
                } else {
                    self.float_vars.remove(name);
                }
                if let Some(init_expr) = init {
                    if let ExprKind::Closure { params, ret, body } = &init_expr.kind {
                        let (id, env_i64) =
                            self.bind_closure_expr(params, ret.as_ref(), body, locals);
                        locals.insert(name.clone(), VarStore::Closure { id, env_i64 });
                        return;
                    }
                }
                if *mutable {
                    let ptr = format!("%{}_ptr", name);
                    writeln!(self.out, "  {} = alloca i64", ptr).ok();
                    let val = init
                        .as_ref()
                        .map(|e| self.emit_expr(e, locals))
                        .unwrap_or_else(|| "0".to_string());
                    writeln!(self.out, "  store i64 {}, i64* {}", val, ptr).ok();
                    locals.insert(name.clone(), VarStore::Ptr(ptr));
                } else {
                    let val = match init {
                        Some(e) => self.emit_expr(e, locals),
                        None => "0".to_string(),
                    };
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
                            Some(VarStore::Ptr(ptr)) => {
                                writeln!(self.out, "  store i64 {}, i64* {}", val, ptr).ok();
                            }
                            _ => self.error(
                                format!("cannot assign to `{}` (not let mut)", name),
                                stmt.span,
                            ),
                        }
                    }
                }
            }
            StmtKind::Expr(e) => match &e.kind {
                ExprKind::If { cond, then_block, else_branch } => {
                    self.emit_if_stmt(
                        cond,
                        then_block,
                        else_branch.as_deref(),
                        locals,
                        is_main,
                        ret_ty,
                    );
                }
                ExprKind::Block(b) => {
                    for s in &b.stmts {
                        self.emit_stmt(s, locals, is_main, ret_ty);
                    }
                }
                _ => {
                    let _ = self.emit_expr(e, locals);
                }
            },
            StmtKind::While { cond, body } => self.emit_while(cond, body, locals, is_main, ret_ty),
            StmtKind::Return(Some(e)) => self.emit_return_expr(e, locals, is_main, ret_ty),
            StmtKind::Return(None) => self.emit_default_return(ret_ty),
            _ => self.error("step 5: unsupported statement", stmt.span),
        }
    }

    fn emit_if_stmt(
        &mut self,
        cond: &Expr,
        then_block: &Block,
        else_branch: Option<&Expr>,
        locals: &mut HashMap<String, VarStore>,
        is_main: bool,
        ret_ty: &str,
    ) {
        let then_lbl = self.label();
        let else_lbl = self.label();
        let end_lbl = self.label();
        let cmp = self.emit_cond_i1(cond, locals);
        let else_target = if else_branch.is_some() { &else_lbl } else { &end_lbl };
        writeln!(self.out, "  br i1 {}, label %{}, label %{}", cmp, then_lbl, else_target).ok();

        writeln!(self.out, "{}:", then_lbl).ok();
        for s in &then_block.stmts {
            self.emit_stmt(s, locals, is_main, ret_ty);
        }
        if let Some(tail) = &then_block.tail {
            let _ = self.emit_expr(tail, locals);
        }
        if !block_ends_with_return(then_block) {
            writeln!(self.out, "  br label %{}", end_lbl).ok();
        }

        if let Some(eb) = else_branch {
            writeln!(self.out, "{}:", else_lbl).ok();
            if let ExprKind::Block(b) = &eb.kind {
                for s in &b.stmts {
                    self.emit_stmt(s, locals, is_main, ret_ty);
                }
                if let Some(tail) = &b.tail {
                    let _ = self.emit_expr(tail, locals);
                }
                if !block_ends_with_return(b) {
                    writeln!(self.out, "  br label %{}", end_lbl).ok();
                }
            } else {
                writeln!(self.out, "  br label %{}", end_lbl).ok();
            }
        }

        writeln!(self.out, "{}:", end_lbl).ok();
    }

    fn emit_while(
        &mut self,
        cond: &Expr,
        body: &Block,
        locals: &mut HashMap<String, VarStore>,
        is_main: bool,
        ret_ty: &str,
    ) {
        let start = self.label();
        let body_lbl = self.label();
        let end = self.label();
        writeln!(self.out, "  br label %{}", start).ok();
        writeln!(self.out, "{}:", start).ok();
        let cmp = self.emit_cond_i1(cond, locals);
        writeln!(self.out, "  br i1 {}, label %{}, label %{}", cmp, body_lbl, end).ok();
        writeln!(self.out, "{}:", body_lbl).ok();
        for s in &body.stmts {
            self.emit_stmt(s, locals, is_main, ret_ty);
        }
        writeln!(self.out, "  br label %{}", start).ok();
        writeln!(self.out, "{}:", end).ok();
    }

    fn emit_return_expr(
        &mut self,
        e: &Expr,
        locals: &HashMap<String, VarStore>,
        is_main: bool,
        ret_ty: &str,
    ) {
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
                "i64" => {
                    let v = self.emit_expr(e, locals);
                    writeln!(self.out, "  ret i64 {}", v).ok();
                }
                _ => {
                    let _ = self.emit_expr(e, locals);
                    writeln!(self.out, "  ret void").ok();
                }
            }
        }
    }

    fn emit_default_return(&mut self, ret_ty: &str) {
        match ret_ty {
            "i32" => {
                writeln!(self.out, "  ret i32 0").ok();
            }
            "i64" => {
                writeln!(self.out, "  ret i64 0").ok();
            }
            _ => {
                writeln!(self.out, "  ret void").ok();
            }
        }
    }

    fn emit_cond_i1(&mut self, e: &Expr, locals: &HashMap<String, VarStore>) -> String {
        match &e.kind {
            ExprKind::Paren(inner) => self.emit_cond_i1(inner, locals),
            ExprKind::Lit(Lit::Bool(b)) => if *b { "1".to_string() } else { "0".to_string() },
            ExprKind::Binary { op, left, right } if matches!(op, BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge) => {
                let is_fp = self.is_float_expr(left) || self.is_float_expr(right);
                let l = self.emit_expr(left, locals);
                let r = self.emit_expr(right, locals);
                let cmp = self.tmp();
                if is_fp {
                    let lf = self.unbox_f64(&l);
                    let rf = self.unbox_f64(&r);
                    let opc = match op {
                        BinOp::Eq => "oeq",
                        BinOp::Ne => "one",
                        BinOp::Lt => "olt",
                        BinOp::Le => "ole",
                        BinOp::Gt => "ogt",
                        BinOp::Ge => "oge",
                        _ => unreachable!(),
                    };
                    writeln!(self.out, "  {} = fcmp {} double {}, {}", cmp, opc, lf, rf).ok();
                } else {
                    let opc = match op {
                        BinOp::Eq => "eq",
                        BinOp::Ne => "ne",
                        BinOp::Lt => "slt",
                        BinOp::Le => "sle",
                        BinOp::Gt => "sgt",
                        BinOp::Ge => "sge",
                        _ => unreachable!(),
                    };
                    writeln!(self.out, "  {} = icmp {} i64 {}, {}", cmp, opc, l, r).ok();
                }
                cmp
            }
            ExprKind::Binary { op: BinOp::And, left, right } => {
                let a = self.emit_cond_i1(left, locals);
                let b = self.emit_cond_i1(right, locals);
                let c = self.tmp();
                writeln!(self.out, "  {} = and i1 {}, {}", c, a, b).ok();
                c
            }
            ExprKind::Binary { op: BinOp::Or, left, right } => {
                let a = self.emit_cond_i1(left, locals);
                let b = self.emit_cond_i1(right, locals);
                let c = self.tmp();
                writeln!(self.out, "  {} = or i1 {}, {}", c, a, b).ok();
                c
            }
            _ => {
                let v = self.emit_expr(e, locals);
                let cmp = self.tmp();
                writeln!(self.out, "  {} = icmp ne i64 {}, 0", cmp, v).ok();
                cmp
            }
        }
    }
    fn try_emit_neuroform_call_llvm(&mut self, name: &str, args: &[Expr], locals: &HashMap<String, VarStore>) -> Option<String> {
        match name {
            "snn_step" if args.len() == 3 => {
                let v = self.emit_expr(&args[0], locals);
                let cur = self.emit_expr(&args[1], locals);
                let th = self.emit_expr(&args[2], locals);
                self.next_tmp += 1;
                let tmp = format!("%t{}", self.next_tmp);
                writeln!(self.out, "  {} = call i32 @aster_snn_lif_step(i32 {}, i32 {}, i32 {})", tmp, v, cur, th).ok();
                Some(tmp)
            }
            "nn_mac" if args.len() == 3 => {
                let acc = self.emit_expr(&args[0], locals);
                let w = self.emit_expr(&args[1], locals);
                let x = self.emit_expr(&args[2], locals);
                self.next_tmp += 1;
                let tmp = format!("%t{}", self.next_tmp);
                writeln!(self.out, "  {} = call i32 @aster_nn_mac(i32 {}, i32 {}, i32 {})", tmp, acc, w, x).ok();
                Some(tmp)
            }
            _ => None,
        }
    }
    fn emit_expr(&mut self, e: &Expr, locals: &HashMap<String, VarStore>) -> String {
        match &e.kind {
            ExprKind::Lit(Lit::Int(s)) => s.clone(),
            ExprKind::Lit(Lit::Float(s)) => {
                let lit = Self::normalize_f64_lit(s);
                let t = self.tmp();
                writeln!(self.out, "  {} = bitcast double {} to i64", t, lit).ok();
                t
            }
            ExprKind::Lit(Lit::Bool(b)) => {
                if *b {
                    "1".to_string()
                } else {
                    "0".to_string()
                }
            }
            ExprKind::Path(segs) if segs.len() == 1 => {
                if !locals.contains_key(&segs[0]) {
                    let const_lit = match segs[0].as_str() {
                        "PI" | "পাই" => Some("3.141592653589793"),
                        "E" => Some("2.718281828459045"),
                        "TAU" => Some("6.283185307179586"),
                        _ => None,
                    };
                    if let Some(lit) = const_lit {
                        let t = self.tmp();
                        writeln!(self.out, "  {} = bitcast double {} to i64", t, lit).ok();
                        return t;
                    }
                }
                self.load_var_i64(&segs[0], locals, e.span)
            }
            ExprKind::Paren(inner) => self.emit_expr(inner, locals),
            ExprKind::Cast { expr, ty } => {
                let val = self.emit_expr(expr, locals);
                let src_is_float = self.is_float_expr(expr);
                let dst_is_float = Self::is_float_ty(ty);
                let dst_is_int = Self::is_int_ty(ty);

                if !src_is_float && dst_is_float {
                    let fp = self.tmp();
                    writeln!(self.out, "  {} = sitofp i64 {} to double", fp, val).ok();
                    self.box_f64(&fp)
                } else if src_is_float && dst_is_int {
                    let fp = self.unbox_f64(&val);
                    let iv = self.tmp();
                    writeln!(self.out, "  {} = fptosi double {} to i64", iv, fp).ok();
                    iv
                } else {
                    val
                }
            }
            ExprKind::Unary { op, expr } => match op {
                UnOp::Neg => {
                    let is_fp = self.is_float_expr(expr);
                    let inner = self.emit_expr(expr, locals);
                    if is_fp {
                        let f = self.unbox_f64(&inner);
                        let neg = self.tmp();
                        writeln!(self.out, "  {} = fneg double {}", neg, f).ok();
                        self.box_f64(&neg)
                    } else {
                        let t = self.tmp();
                        writeln!(self.out, "  {} = sub i64 0, {}", t, inner).ok();
                        t
                    }
                }
                UnOp::Not => {
                    let inner = self.emit_expr(expr, locals);
                    let t = self.tmp();
                    writeln!(self.out, "  {} = xor i64 {}, -1", t, inner).ok();
                    t
                }
                UnOp::Ref | UnOp::RefMut => {
                    if let ExprKind::Path(segs) = &expr.kind {
                        if segs.len() == 1 {
                            match locals.get(&segs[0]) {
                                Some(VarStore::Ptr(p)) => {
                                    let t = self.tmp();
                                    writeln!(self.out, "  {} = ptrtoint i64* {} to i64", t, p).ok();
                                    return t;
                                }
                                Some(VarStore::Ssa(s)) => {
                                    let spill = self.tmp();
                                    writeln!(self.out, "  {} = alloca i64", spill).ok();
                                    writeln!(self.out, "  store i64 {}, i64* {}", s, spill).ok();
                                    let t = self.tmp();
                                    writeln!(self.out, "  {} = ptrtoint i64* {} to i64", t, spill)
                                        .ok();
                                    return t;
                                }
                                _ => {}
                            }
                        }
                    }
                    let val = self.emit_expr(expr, locals);
                    let spill = self.tmp();
                    writeln!(self.out, "  {} = alloca i64", spill).ok();
                    writeln!(self.out, "  store i64 {}, i64* {}", val, spill).ok();
                    let t = self.tmp();
                    writeln!(self.out, "  {} = ptrtoint i64* {} to i64", t, spill).ok();
                    t
                }
                UnOp::Deref => {
                    let addr = self.emit_expr(expr, locals);
                    let ptr = self.tmp();
                    let val = self.tmp();
                    writeln!(self.out, "  {} = inttoptr i64 {} to i64*", ptr, addr).ok();
                    writeln!(self.out, "  {} = load i64, i64* {}", val, ptr).ok();
                    val
                }
                _ => {
                    self.error("step 5: unsupported unary", e.span);
                    "0".to_string()
                }
            },
            ExprKind::Binary { op, left, right } => {
                let is_fp = self.is_float_expr(left) || self.is_float_expr(right);
                let l = self.emit_expr(left, locals);
                let r = self.emit_expr(right, locals);
                let t = self.tmp();
                if is_fp
                    && matches!(
                        op,
                        BinOp::Add
                            | BinOp::Sub
                            | BinOp::Mul
                            | BinOp::Div
                            | BinOp::Rem
                            | BinOp::Eq
                            | BinOp::Ne
                            | BinOp::Lt
                            | BinOp::Le
                            | BinOp::Gt
                            | BinOp::Ge
                    )
                {
                    let lf = self.unbox_f64(&l);
                    let rf = self.unbox_f64(&r);
                    match op {
                        BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem => {
                            let fop = match op {
                                BinOp::Add => "fadd",
                                BinOp::Sub => "fsub",
                                BinOp::Mul => "fmul",
                                BinOp::Div => "fdiv",
                                BinOp::Rem => "frem",
                                _ => unreachable!(),
                            };
                            writeln!(self.out, "  {} = {} double {}, {}", t, fop, lf, rf).ok();
                            return self.box_f64(&t);
                        }
                        BinOp::Eq
                        | BinOp::Ne
                        | BinOp::Lt
                        | BinOp::Le
                        | BinOp::Gt
                        | BinOp::Ge => {
                            let cmp = self.tmp();
                            let opc = match op {
                                BinOp::Eq => "oeq",
                                BinOp::Ne => "one",
                                BinOp::Lt => "olt",
                                BinOp::Le => "ole",
                                BinOp::Gt => "ogt",
                                BinOp::Ge => "oge",
                                _ => unreachable!(),
                            };
                            writeln!(self.out, "  {} = fcmp {} double {}, {}", cmp, opc, lf, rf).ok();
                            writeln!(self.out, "  {} = zext i1 {} to i64", t, cmp).ok();
                            return t;
                        }
                        _ => unreachable!(),
                    }
                }
                match op {
                    BinOp::Add => {
                        writeln!(self.out, "  {} = add i64 {}, {}", t, l, r).ok();
                        t
                    }
                    BinOp::Sub => {
                        writeln!(self.out, "  {} = sub i64 {}, {}", t, l, r).ok();
                        t
                    }
                    BinOp::Mul => {
                        writeln!(self.out, "  {} = mul i64 {}, {}", t, l, r).ok();
                        t
                    }
                    BinOp::Div => {
                        writeln!(self.out, "  {} = sdiv i64 {}, {}", t, l, r).ok();
                        t
                    }
                    BinOp::Rem => {
                        writeln!(self.out, "  {} = srem i64 {}, {}", t, l, r).ok();
                        t
                    }
                    BinOp::BitAnd => {
                        writeln!(self.out, "  {} = and i64 {}, {}", t, l, r).ok();
                        t
                    }
                    BinOp::BitOr => {
                        writeln!(self.out, "  {} = or i64 {}, {}", t, l, r).ok();
                        t
                    }
                    BinOp::BitXor => {
                        writeln!(self.out, "  {} = xor i64 {}, {}", t, l, r).ok();
                        t
                    }
                    BinOp::Shl => {
                        writeln!(self.out, "  {} = shl i64 {}, {}", t, l, r).ok();
                        t
                    }
                    BinOp::Shr => {
                        writeln!(self.out, "  {} = ashr i64 {}, {}", t, l, r).ok();
                        t
                    }
                    BinOp::Eq
                    | BinOp::Ne
                    | BinOp::Lt
                    | BinOp::Le
                    | BinOp::Gt
                    | BinOp::Ge => {
                        let cmp = self.tmp();
                        let opc = match op {
                            BinOp::Eq => "eq",
                            BinOp::Ne => "ne",
                            BinOp::Lt => "slt",
                            BinOp::Le => "sle",
                            BinOp::Gt => "sgt",
                            BinOp::Ge => "sge",
                            _ => unreachable!(),
                        };
                        writeln!(self.out, "  {} = icmp {} i64 {}, {}", cmp, opc, l, r).ok();
                        writeln!(self.out, "  {} = zext i1 {} to i64", t, cmp).ok();
                        t
                    }
                    BinOp::And | BinOp::Or => {
                        let a = self.tmp();
                        let b = self.tmp();
                        let c = self.tmp();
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
            ExprKind::StructLit { name, fields } if name.starts_with("aster_capfn_") => {
                let mut fn_ptr_val = "0".to_string();
                let mut env_val = "0".to_string();
                for (fname, fexpr) in fields {
                    let v = self.emit_expr(fexpr, locals);
                    if fname == "fn_ptr" {
                        fn_ptr_val = v;
                    } else if fname == "env" {
                        env_val = v;
                    }
                }
                let pair = self.tmp();
                writeln!(self.out, "  {} = alloca [2 x i64]", pair).ok();
                let s0 = self.tmp();
                writeln!(
                    self.out,
                    "  {} = getelementptr inbounds [2 x i64], [2 x i64]* {}, i64 0, i64 0",
                    s0, pair
                )
                .ok();
                writeln!(self.out, "  store i64 {}, i64* {}", fn_ptr_val, s0).ok();
                let s1 = self.tmp();
                writeln!(
                    self.out,
                    "  {} = getelementptr inbounds [2 x i64], [2 x i64]* {}, i64 0, i64 1",
                    s1, pair
                )
                .ok();
                writeln!(self.out, "  store i64 {}, i64* {}", env_val, s1).ok();
                let as_i64 = self.tmp();
                writeln!(self.out, "  {} = ptrtoint [2 x i64]* {} to i64", as_i64, pair).ok();
                as_i64
            }
            ExprKind::Call { callee, args } => {
                let name = match &callee.kind {
                    ExprKind::Path(segs) if segs.len() == 1 => segs[0].clone(),
                    _ => {
                        self.error("step 5: only direct calls", callee.span);
                        return "0".to_string();
                    }
                };
                if let Some(reg) = self.try_emit_neuroform_call_llvm(&name, args, locals) {
                    return reg;
                }
                if name == "__aster_trampoline_of" && args.len() == 1 {
                    if let ExprKind::Path(segs) = &args[0].kind {
                        if segs.len() == 1 {
                            if let Some(VarStore::Closure { id, .. }) = locals.get(&segs[0]) {
                                let id = *id;
                                let param_count = self
                                    .closures
                                    .iter()
                                    .find(|c| c.id == id)
                                    .map(|c| c.params.len() + 1)
                                    .unwrap_or(1);
                                let fn_ty = Self::llvm_fn_ptr_ty(param_count, false);
                                let t = self.tmp();
                                writeln!(
                                    self.out,
                                    "  {} = ptrtoint {} @__closure_{}_trampoline to i64",
                                    t, fn_ty, id
                                )
                                .ok();
                                return t;
                            }
                        }
                    }
                    self.error("__aster_trampoline_of expects a bound closure variable", e.span);
                    return "0".to_string();
                }
                if name == "__aster_env_of" && args.len() == 1 {
                    if let ExprKind::Path(segs) = &args[0].kind {
                        if segs.len() == 1 {
                            if let Some(VarStore::Closure { env_i64, .. }) = locals.get(&segs[0]) {
                                return env_i64.clone();
                            }
                        }
                    }
                    self.error("__aster_env_of expects a bound closure variable", e.span);
                    return "0".to_string();
                }

                let canonical = match name.as_str() {
                    "পরমমান" => "abs",
                    "বর্গমূল" => "sqrt",
                    "ঘাত" => "pow",
                    "সর্বনিম্ন" => "min",
                    "সর্বোচ্চ" => "max",
                    "সীমাবদ্ধ" => "clamp",
                    "সাইন" => "sin",
                    "কস" => "cos",
                    "ট্যান" => "tan",
                    "ফ্লোর" => "floor",
                    "সিল" => "ceil",
                    "রাউন্ড" => "round",
                    other => other,
                };

                // Unary f64 math intrinsics
                if matches!(canonical, "sqrt" | "sin" | "cos" | "tan" | "floor" | "ceil" | "round") && args.len() == 1 {
                    let raw = self.emit_expr(&args[0], locals);
                    let df = if self.is_float_expr(&args[0]) {
                        self.unbox_f64(&raw)
                    } else {
                        let c = self.tmp();
                        writeln!(self.out, "  {} = sitofp i64 {} to double", c, raw).ok();
                        c
                    };
                    let sym = match canonical {
                        "sqrt" => "@llvm.sqrt.f64",
                        "sin" => "@llvm.sin.f64",
                        "cos" => "@llvm.cos.f64",
                        "tan" => "@tan",
                        "floor" => "@llvm.floor.f64",
                        "ceil" => "@llvm.ceil.f64",
                        _ => "@llvm.round.f64",
                    };
                    let res_f = self.tmp();
                    writeln!(self.out, "  {} = call double {}(double {})", res_f, sym, df).ok();
                    let boxed = self.tmp();
                    writeln!(self.out, "  {} = bitcast double {} to i64", boxed, res_f).ok();
                    return boxed;
                }

                // Binary pow(base, exp)
                if canonical == "pow" && args.len() == 2 {
                    let b_raw = self.emit_expr(&args[0], locals);
                    let b_f = if self.is_float_expr(&args[0]) {
                        self.unbox_f64(&b_raw)
                    } else {
                        let c = self.tmp();
                        writeln!(self.out, "  {} = sitofp i64 {} to double", c, b_raw).ok();
                        c
                    };
                    let e_raw = self.emit_expr(&args[1], locals);
                    let e_f = if self.is_float_expr(&args[1]) {
                        self.unbox_f64(&e_raw)
                    } else {
                        let c = self.tmp();
                        writeln!(self.out, "  {} = sitofp i64 {} to double", c, e_raw).ok();
                        c
                    };
                    let res_f = self.tmp();
                    writeln!(self.out, "  {} = call double @llvm.pow.f64(double {}, double {})", res_f, b_f, e_f).ok();
                    let boxed = self.tmp();
                    writeln!(self.out, "  {} = bitcast double {} to i64", boxed, res_f).ok();
                    return boxed;
                }

                // abs(x): int or float
                if canonical == "abs" && args.len() == 1 {
                    let raw = self.emit_expr(&args[0], locals);
                    if self.is_float_expr(&args[0]) {
                        let df = self.unbox_f64(&raw);
                        let res_f = self.tmp();
                        writeln!(self.out, "  {} = call double @llvm.fabs.f64(double {})", res_f, df).ok();
                        let boxed = self.tmp();
                        writeln!(self.out, "  {} = bitcast double {} to i64", boxed, res_f).ok();
                        return boxed;
                    } else {
                        let is_neg = self.tmp();
                        let neg_val = self.tmp();
                        let res_i = self.tmp();
                        writeln!(self.out, "  {} = icmp slt i64 {}, 0", is_neg, raw).ok();
                        writeln!(self.out, "  {} = sub i64 0, {}", neg_val, raw).ok();
                        writeln!(self.out, "  {} = select i1 {}, i64 {}, i64 {}", res_i, is_neg, neg_val, raw).ok();
                        return res_i;
                    }
                }

                // min(a, b) / max(a, b): int or float
                if matches!(canonical, "min" | "max") && args.len() == 2 {
                    let a_raw = self.emit_expr(&args[0], locals);
                    let b_raw = self.emit_expr(&args[1], locals);
                    if self.is_float_expr(&args[0]) || self.is_float_expr(&args[1]) {
                        let af = if self.is_float_expr(&args[0]) { self.unbox_f64(&a_raw) } else {
                            let c = self.tmp(); writeln!(self.out, "  {} = sitofp i64 {} to double", c, a_raw).ok(); c
                        };
                        let bf = if self.is_float_expr(&args[1]) { self.unbox_f64(&b_raw) } else {
                            let c = self.tmp(); writeln!(self.out, "  {} = sitofp i64 {} to double", c, b_raw).ok(); c
                        };
                        let sym = if canonical == "min" { "@llvm.minnum.f64" } else { "@llvm.maxnum.f64" };
                        let res_f = self.tmp();
                        writeln!(self.out, "  {} = call double {}(double {}, double {})", res_f, sym, af, bf).ok();
                        let boxed = self.tmp();
                        writeln!(self.out, "  {} = bitcast double {} to i64", boxed, res_f).ok();
                        return boxed;
                    } else {
                        let pred = if canonical == "min" { "slt" } else { "sgt" };
                        let cmp = self.tmp();
                        let res_i = self.tmp();
                        writeln!(self.out, "  {} = icmp {} i64 {}, {}", cmp, pred, a_raw, b_raw).ok();
                        writeln!(self.out, "  {} = select i1 {}, i64 {}, i64 {}", res_i, cmp, a_raw, b_raw).ok();
                        return res_i;
                    }
                }

                // clamp(x, lo, hi): int or float
                if canonical == "clamp" && args.len() == 3 {
                    let x_raw = self.emit_expr(&args[0], locals);
                    let lo_raw = self.emit_expr(&args[1], locals);
                    let hi_raw = self.emit_expr(&args[2], locals);
                    if self.is_float_expr(&args[0]) || self.is_float_expr(&args[1]) || self.is_float_expr(&args[2]) {
                        let xf = if self.is_float_expr(&args[0]) { self.unbox_f64(&x_raw) } else {
                            let c = self.tmp(); writeln!(self.out, "  {} = sitofp i64 {} to double", c, x_raw).ok(); c
                        };
                        let lof = if self.is_float_expr(&args[1]) { self.unbox_f64(&lo_raw) } else {
                            let c = self.tmp(); writeln!(self.out, "  {} = sitofp i64 {} to double", c, lo_raw).ok(); c
                        };
                        let hif = if self.is_float_expr(&args[2]) { self.unbox_f64(&hi_raw) } else {
                            let c = self.tmp(); writeln!(self.out, "  {} = sitofp i64 {} to double", c, hi_raw).ok(); c
                        };
                        let t1 = self.tmp();
                        let t2 = self.tmp();
                        let boxed = self.tmp();
                        writeln!(self.out, "  {} = call double @llvm.minnum.f64(double {}, double {})", t1, xf, hif).ok();
                        writeln!(self.out, "  {} = call double @llvm.maxnum.f64(double {}, double {})", t2, t1, lof).ok();
                        writeln!(self.out, "  {} = bitcast double {} to i64", boxed, t2).ok();
                        return boxed;
                    } else {
                        let c1 = self.tmp();
                        let t1 = self.tmp();
                        let c2 = self.tmp();
                        let t2 = self.tmp();
                        writeln!(self.out, "  {} = icmp slt i64 {}, {}", c1, x_raw, hi_raw).ok();
                        writeln!(self.out, "  {} = select i1 {}, i64 {}, i64 {}", t1, c1, x_raw, hi_raw).ok();
                        writeln!(self.out, "  {} = icmp sgt i64 {}, {}", c2, t1, lo_raw).ok();
                        writeln!(self.out, "  {} = select i1 {}, i64 {}, i64 {}", t2, c2, t1, lo_raw).ok();
                        return t2;
                    }
                }

                let mut arg_strs = Vec::new();
                for arg in args {
                    arg_strs.push(self.emit_expr(arg, locals));
                }
                if name == "print_float" && arg_strs.len() == 1 {
                    let df = self.unbox_f64(&arg_strs[0]);
                    let t = self.tmp();
                    writeln!(self.out, "  {} = call i64 @print_float(double {})", t, df).ok();
                    return t;
                }
                let t = self.tmp();
                write!(self.out, "  {} = call i64 @{}(", t, name).ok();
                for (i, a) in arg_strs.iter().enumerate() {
                    if i > 0 {
                        self.out.push_str(", ");
                    }
                    write!(self.out, "i64 {}", a).ok();
                }
                writeln!(self.out, ")").ok();
                t
            }
            ExprKind::Lit(Lit::Str(s)) => {
                let idx = self.string_pool.get(s).copied().unwrap_or(0);
                let len = s.len() + 1;
                let gep = self.tmp();
                writeln!(
                    self.out,
                    "  {} = getelementptr inbounds [{} x i8], [{} x i8]* @.str.{}, i32 0, i32 0",
                    gep, len, len, idx
                )
                .ok();
                let as_i64 = self.tmp();
                writeln!(self.out, "  {} = ptrtoint i8* {} to i64", as_i64, gep).ok();
                as_i64
            }
            ExprKind::If { cond, then_block, else_branch } => {
                let res_ptr = self.tmp();
                writeln!(self.out, "  {} = alloca i64", res_ptr).ok();
                writeln!(self.out, "  store i64 0, i64* {}", res_ptr).ok();
                let then_lbl = self.label();
                let else_lbl = self.label();
                let end_lbl = self.label();
                let cmp = self.emit_cond_i1(cond, locals);
                let else_target = if else_branch.is_some() { &else_lbl } else { &end_lbl };
                writeln!(self.out, "  br i1 {}, label %{}, label %{}", cmp, then_lbl, else_target).ok();

                let mut local_scope = locals.clone();
                writeln!(self.out, "{}:", then_lbl).ok();
                for s in &then_block.stmts {
                    self.emit_stmt(s, &mut local_scope, false, "i64");
                }
                if let Some(tail) = &then_block.tail {
                    let v = self.emit_expr(tail, &local_scope);
                    writeln!(self.out, "  store i64 {}, i64* {}", v, res_ptr).ok();
                }
                if !block_ends_with_return(then_block) {
                    writeln!(self.out, "  br label %{}", end_lbl).ok();
                }

                if let Some(eb) = else_branch {
                    writeln!(self.out, "{}:", else_lbl).ok();
                    if let ExprKind::Block(b) = &eb.kind {
                        let mut else_scope = locals.clone();
                        for s in &b.stmts {
                            self.emit_stmt(s, &mut else_scope, false, "i64");
                        }
                        if let Some(tail) = &b.tail {
                            let v = self.emit_expr(tail, &else_scope);
                            writeln!(self.out, "  store i64 {}, i64* {}", v, res_ptr).ok();
                        }
                        if !block_ends_with_return(b) {
                            writeln!(self.out, "  br label %{}", end_lbl).ok();
                        }
                    } else {
                        let v = self.emit_expr(eb, locals);
                        writeln!(self.out, "  store i64 {}, i64* {}", v, res_ptr).ok();
                        writeln!(self.out, "  br label %{}", end_lbl).ok();
                    }
                }

                writeln!(self.out, "{}:", end_lbl).ok();
                let out = self.tmp();
                writeln!(self.out, "  {} = load i64, i64* {}", out, res_ptr).ok();
                out
            }
            ExprKind::Array(items) => {
                // Stack-allocate [N x i64], store each element, return i64 pointer.
                let n = items.len();
                let arr_ptr = self.tmp();
                writeln!(self.out, "  {} = alloca [{} x i64]", arr_ptr, n).ok();
                for (i, item) in items.iter().enumerate() {
                    let val = self.emit_expr(item, locals);
                    let slot = self.tmp();
                    writeln!(
                        self.out,
                        "  {} = getelementptr inbounds [{} x i64], [{} x i64]* {}, i64 0, i64 {}",
                        slot, n, n, arr_ptr, i
                    ).ok();
                    writeln!(self.out, "  store i64 {}, i64* {}", val, slot).ok();
                }
                let out = self.tmp();
                writeln!(self.out, "  {} = ptrtoint [{} x i64]* {} to i64", out, n, arr_ptr).ok();
                out
            }
            ExprKind::Index { object, index } => {
                // Read element from array pointer (i64). Decay to i64*, gep, load.
                let arr_val = self.emit_expr(object, locals);
                let idx = self.emit_expr(index, locals);
                let base = self.tmp();
                writeln!(self.out, "  {} = inttoptr i64 {} to i64*", base, arr_val).ok();
                let slot = self.tmp();
                writeln!(self.out, "  {} = getelementptr inbounds i64, i64* {}, i64 {}", slot, base, idx).ok();
                let out = self.tmp();
                writeln!(self.out, "  {} = load i64, i64* {}", out, slot).ok();
                out
            }
            _ => {
                self.error("step 5: unsupported expression", e.span);
                "0".to_string()
            }
        }
    }

    fn param_ty(&mut self, _ty: &crate::ast::Ty, _span: Span) -> &'static str {
        "i64"
    }

    fn is_int_ty(ty: &crate::ast::Ty) -> bool {
        matches!(&ty.kind, crate::ast::TyKind::Path(segs) if segs.last().map(|s| matches!(s.as_str(), "int" | "i64" | "i32" | "i16" | "i8" | "isize" | "usize")).unwrap_or(false))
    }

    fn is_float_ty(ty: &crate::ast::Ty) -> bool {
        matches!(&ty.kind, crate::ast::TyKind::Path(segs) if segs.last().map(|s| s == "f64" || s == "f32" || s == "float").unwrap_or(false))
    }

    fn is_float_expr(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Lit(Lit::Float(_)) => true,
            ExprKind::Path(segs) if segs.len() == 1 => {
                self.float_vars.contains(&segs[0])
                    || matches!(segs[0].as_str(), "PI" | "E" | "TAU" | "পাই")
            }
            ExprKind::Paren(inner) => self.is_float_expr(inner),
            ExprKind::Cast { ty, .. } => Self::is_float_ty(ty),
            ExprKind::Unary { op: UnOp::Neg, expr } => self.is_float_expr(expr),
            ExprKind::Binary { op, left, right } => {
                matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem)
                    && (self.is_float_expr(left) || self.is_float_expr(right))
            }
            ExprKind::Call { callee, args } => {
                if let ExprKind::Path(segs) = &callee.kind {
                    if segs.len() == 1 {
                        let cname = match segs[0].as_str() {
                            "পরমমান" => "abs",
                            "বর্গমূল" => "sqrt",
                            "ঘাত" => "pow",
                            "সর্বনিম্ন" => "min",
                            "সর্বোচ্চ" => "max",
                            "সীমাবদ্ধ" => "clamp",
                            "সাইন" => "sin",
                            "কস" => "cos",
                            "ট্যান" => "tan",
                            "ফ্লোর" => "floor",
                            "সিল" => "ceil",
                            "রাউন্ড" => "round",
                            other => other,
                        };
                        if matches!(cname, "sqrt" | "pow" | "sin" | "cos" | "tan" | "floor" | "ceil" | "round") {
                            return true;
                        }
                        if matches!(cname, "abs" | "min" | "max" | "clamp") {
                            return args.iter().any(|a| self.is_float_expr(a));
                        }
                        return self.fn_ret_floats.contains(&segs[0]);
                    }
                }
                false
            }
            _ => false,
        }
    }

    fn normalize_f64_lit(raw: &str) -> String {
        let cleaned = raw.trim_end_matches("f64").trim_end_matches("f32").replace('_', "");
        if cleaned.ends_with('.') {
            format!("{}0", cleaned)
        } else if !cleaned.contains('.') && !cleaned.contains('e') && !cleaned.contains('E') {
            format!("{}.0", cleaned)
        } else {
            cleaned
        }
    }

    fn unbox_f64(&mut self, reg: &str) -> String {
        let t = self.tmp();
        writeln!(self.out, "  {} = bitcast i64 {} to double", t, reg).ok();
        t
    }

    fn box_f64(&mut self, f_reg: &str) -> String {
        let t = self.tmp();
        writeln!(self.out, "  {} = bitcast double {} to i64", t, f_reg).ok();
        t
    }
}

fn block_ends_with_return(block: &Block) -> bool {
    matches!(block.stmts.last().map(|s| &s.kind), Some(StmtKind::Return(_)))
}
#[cfg(test)]
mod real_verify_llvm_text {
    use super::*;
    #[test]
    fn llvm_emitter_initializes_clean_state() {
        let emitter = LlvmEmitter::new();
        assert!(emitter.errors.is_empty());
    }
}






