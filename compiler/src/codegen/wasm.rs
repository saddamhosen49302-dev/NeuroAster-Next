//! WebAssembly Text (WAT) code generation (MVP: int + bool + float).
#![allow(missing_docs)]

use crate::ast::{BinOp, Expr, ExprKind, File, FnSig, ItemKind, Lit, MatchArm, Pattern, Stmt, StmtKind, Ty, TyKind, UnOp};
use crate::diagnostics::Diagnostic;
use crate::lexer::Span;
use std::collections::HashMap;
use std::fmt::Write;

pub fn emit_wasm(file: &File) -> Result<String, Vec<Diagnostic>> {
    let mut e = WasmEmitter::new();
    e.emit_file(file);
    if e.errors.is_empty() { Ok(e.out) } else { Err(e.errors) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WasmTy { I32, I64, F64, Void }

impl WasmTy {
    fn wat(self) -> &'static str {
        match self {
            WasmTy::I32 => "i32",
            WasmTy::I64 => "i64",
            WasmTy::F64 => "f64",
            WasmTy::Void => "void",
        }
    }
    fn size(self) -> u32 {
        match self {
            WasmTy::I32 => 4,
            WasmTy::I64 => 8,
            WasmTy::F64 => 8,
            WasmTy::Void => 0,
        }
    }
    fn load_op(self) -> &'static str {
        match self {
            WasmTy::I32 => "i32.load",
            WasmTy::I64 => "i64.load",
            WasmTy::F64 => "f64.load",
            WasmTy::Void => "i32.load",
        }
    }
    fn store_op(self) -> &'static str {
        match self {
            WasmTy::I32 => "i32.store",
            WasmTy::I64 => "i64.store",
            WasmTy::F64 => "f64.store",
            WasmTy::Void => "i32.store",
        }
    }
    fn zero_const(self) -> &'static str {
        match self {
            WasmTy::I32 => "i32.const 0",
            WasmTy::I64 => "i64.const 0",
            WasmTy::F64 => "f64.const 0",
            WasmTy::Void => "i32.const 0",
        }
    }
}

#[derive(Debug, Clone)]
struct EnumInfo {
    variants: Vec<String>,
}

#[derive(Debug, Clone)]
struct StructInfo {
    fields: Vec<(String, WasmTy, u32)>,
    size: u32,
}

struct WasmEmitter {
    out: String,
    errors: Vec<Diagnostic>,
    indent: usize,
    locals: Vec<HashMap<String, WasmTy>>,
    heap_locals: Vec<std::collections::HashSet<String>>,
    label_counter: usize,
    string_offsets: HashMap<String, u32>,
    next_offset: u32,
    structs: HashMap<String, StructInfo>,
    struct_vars: Vec<HashMap<String, String>>,
    next_struct_tmp: usize,
    enums: HashMap<String, EnumInfo>,
    enum_payloads: HashMap<String, HashMap<String, Vec<WasmTy>>>,
    enum_payload_types: HashMap<String, HashMap<String, Vec<String>>>,
    enum_sizes: HashMap<String, u32>,
    pending_pre_body: String,
    extern_rets: HashMap<String, WasmTy>,
}

impl WasmEmitter {
    fn new() -> Self {
        Self {
            out: String::new(),
            errors: Vec::new(),
            indent: 0,
            locals: Vec::new(),
            heap_locals: Vec::new(),
            label_counter: 0,
            string_offsets: HashMap::new(),
            next_offset: 0,
            structs: HashMap::new(),
            struct_vars: Vec::new(),
            next_struct_tmp: 0,
            enums: HashMap::new(),
            enum_payloads: HashMap::new(),
            enum_payload_types: HashMap::new(),
            enum_sizes: HashMap::new(),
            pending_pre_body: String::new(),
            extern_rets: HashMap::new(),
        }
    }

    fn error(&mut self, msg: impl Into<String>, span: Span) {
        self.errors.push(Diagnostic::error(msg, span));
    }

    fn ind(&mut self) {
        for _ in 0..self.indent { self.out.push_str("  "); }
    }

    fn collect_strings(&mut self, file: &File) {
        for item in &file.items {
            if let ItemKind::Fn(sig) = &item.kind {
                self.collect_strings_in_block(&sig.body);
            }
        }
    }

    fn collect_strings_in_block(&mut self, block: &crate::ast::Block) {
        for stmt in &block.stmts {
            self.collect_strings_in_stmt(stmt);
        }
        if let Some(tail) = &block.tail {
            self.collect_strings_in_expr(tail);
        }
    }

    fn collect_strings_in_stmt(&mut self, stmt: &Stmt) {
        match &stmt.kind {
            StmtKind::Let { init: Some(e), .. } => self.collect_strings_in_expr(e),
            StmtKind::Assign { target, value } => {
                self.collect_strings_in_expr(target);
                self.collect_strings_in_expr(value);
            }
            StmtKind::Expr(e) => self.collect_strings_in_expr(e),
            StmtKind::Return(Some(e)) => self.collect_strings_in_expr(e),
            StmtKind::While { cond, body } => {
                self.collect_strings_in_expr(cond);
                self.collect_strings_in_block(body);
            }
            _ => {}
        }
    }

    fn collect_strings_in_expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Lit(Lit::Str(s)) => {
                if !self.string_offsets.contains_key(s) {
                    let bytes = s.len() + 1;
                    self.string_offsets.insert(s.clone(), self.next_offset);
                    self.next_offset += bytes as u32;
                }
            }
            ExprKind::Unary { expr, .. } => self.collect_strings_in_expr(expr),
            ExprKind::Binary { left, right, .. } => {
                self.collect_strings_in_expr(left);
                self.collect_strings_in_expr(right);
            }
            ExprKind::Call { callee, args } => {
                self.collect_strings_in_expr(callee);
                for a in args { self.collect_strings_in_expr(a); }
            }
            ExprKind::Paren(inner) => self.collect_strings_in_expr(inner),
            ExprKind::If { cond, then_block, else_branch } => {
                self.collect_strings_in_expr(cond);
                self.collect_strings_in_block(then_block);
                if let Some(eb) = else_branch { self.collect_strings_in_expr(eb); }
            }
            ExprKind::Block(b) => self.collect_strings_in_block(b),
            _ => {}
        }
    }

    fn escape_wat_string(s: &str) -> String {
        let mut out = String::new();
        for &b in s.as_bytes() {
            match b {
                b'"' => out.push_str("\\\""),
                b'\\' => out.push_str("\\\\"),
                b'\n' => out.push_str("\\n"),
                b'\t' => out.push_str("\\t"),
                b'\r' => out.push_str("\\r"),
                0x20..=0x7E => out.push(b as char),
                _ => { let _ = write!(out, "\\{:02x}", b); }
            }
        }
        out
    }

    fn register_enums(&mut self, file: &File) {
        for item in &file.items {
            if let ItemKind::Enum(ed) = &item.kind {
                let variants: Vec<String> = ed.variants.iter().map(|v| v.name.clone()).collect();
                let has_payload = ed.variants.iter().any(|v| !v.payload.is_empty());
                if has_payload {
                    let mut payload_map: HashMap<String, Vec<WasmTy>> = HashMap::new();
                    let mut max_payloads: u32 = 0;
                    for v in &ed.variants {
                        let tys: Vec<WasmTy> = v.payload.iter().map(|t| self.ty_to_wasm(t)).collect();
                        if (tys.len() as u32) > max_payloads { max_payloads = tys.len() as u32; }
                        payload_map.insert(v.name.clone(), tys);
                    }
                    let size = 8 + 8 * max_payloads.max(1);
                    self.enum_payloads.insert(ed.name.clone(), payload_map);
                    self.enum_sizes.insert(ed.name.clone(), size);
                    let mut payload_types_map: HashMap<String, Vec<String>> = HashMap::new();
                    for v in &ed.variants {
                        let type_names: Vec<String> = v.payload.iter().map(|t| match &t.kind {
                            TyKind::Path(segs) if segs.len() == 1 => segs[0].clone(),
                            _ => "int".to_string(),
                        }).collect();
                        payload_types_map.insert(v.name.clone(), type_names);
                    }
                    self.enum_payload_types.insert(ed.name.clone(), payload_types_map);
                }
                self.enums.insert(ed.name.clone(), EnumInfo { variants });
            }
        }
    }

    fn register_structs(&mut self, file: &File) {
        for item in &file.items {
            if let ItemKind::Struct(sd) = &item.kind {
                let mut fields = Vec::new();
                let mut offset: u32 = 0;
                let mut has_string = false;
                for f in &sd.fields {
                    let fty = match &f.ty.kind {
                        TyKind::Path(segs) if segs.len() == 1 => match segs[0].as_str() {
                            "int" => WasmTy::I64,
                            "bool" => WasmTy::I32,
                            "float" => WasmTy::F64,
                            "string" | "char" => { has_string = true; WasmTy::I32 }
                            _ => WasmTy::I64,
                        },
                        _ => WasmTy::I64,
                    };
                    let align = fty.size().max(1);
                    offset = (offset + align - 1) & !(align - 1);
                    fields.push((f.name.clone(), fty, offset));
                    offset += fty.size();
                }
                if has_string {
                    self.error(
                        format!("struct `{}` has String fields (not yet supported in WASM backend)", sd.name),
                        item.span,
                    );
                    continue;
                }
                let size = (offset + 7) & !7;
                self.structs.insert(sd.name.clone(), StructInfo { fields, size });
            }
        }
    }


    fn collect_bind_names_in_block(b: &crate::ast::Block, out: &mut Vec<String>) {
        for s in &b.stmts { Self::collect_bind_names_in_stmt(s, out); }
        if let Some(t) = &b.tail { Self::collect_bind_names_in_expr(t, out); }
    }

    fn collect_bind_names_in_stmt(s: &Stmt, out: &mut Vec<String>) {
        match &s.kind {
            StmtKind::Let { init, .. } => if let Some(e) = init { Self::collect_bind_names_in_expr(e, out); },
            StmtKind::Expr(e) => Self::collect_bind_names_in_expr(e, out),
            StmtKind::Return(Some(e)) => Self::collect_bind_names_in_expr(e, out),
            _ => {}
        }
    }

    fn collect_bind_names_in_expr(e: &Expr, out: &mut Vec<String>) {
        match &e.kind {
            ExprKind::Match { arms, .. } => for a in arms {
                match &a.pattern {
                    Pattern::Bind(name) => out.push(name.clone()),
                    Pattern::EnumVariant { payload_binds, .. } => {
                        for b in payload_binds { out.push(b.clone()); }
                    }
                    _ => {}
                }
                Self::collect_bind_names_in_expr(&a.body, out);
            },
            ExprKind::Block(b) => Self::collect_bind_names_in_block(b, out),
            _ => {}
        }
    }

    fn find_bind_type(&self, name: &str, body: &crate::ast::Block) -> Option<WasmTy> {
        for stmt in &body.stmts {
            if let Some(t) = self.find_bind_type_in_stmt(name, stmt) { return Some(t); }
        }
        if let Some(t) = &body.tail {
            if let Some(wt) = self.find_bind_type_in_expr(name, t) { return Some(wt); }
        }
        None
    }

    fn find_bind_type_in_stmt(&self, name: &str, s: &Stmt) -> Option<WasmTy> {
        match &s.kind {
            StmtKind::Let { init: Some(e), .. } => self.find_bind_type_in_expr(name, e),
            StmtKind::Expr(e) => self.find_bind_type_in_expr(name, e),
            StmtKind::Return(Some(e)) => self.find_bind_type_in_expr(name, e),
            _ => None,
        }
    }

    fn find_bind_type_in_expr(&self, name: &str, e: &Expr) -> Option<WasmTy> {
        match &e.kind {
            ExprKind::Match { arms, .. } => {
                for arm in arms {
                    if let Pattern::EnumVariant { enum_name, variant_name, payload_binds } = &arm.pattern {
                        if let Some(i) = payload_binds.iter().position(|b| b == name) {
                            if let Some(wty) = self.enum_payloads.get(enum_name)
                                .and_then(|m| m.get(variant_name))
                                .and_then(|v| v.get(i))
                            {
                                return Some(*wty);
                            }
                        }
                    }
                    if let Some(t) = self.find_bind_type_in_expr(name, &arm.body) { return Some(t); }
                }
                None
            }
            ExprKind::Block(b) => {
                for stmt in &b.stmts {
                    if let Some(t) = self.find_bind_type_in_stmt(name, stmt) { return Some(t); }
                }
                if let Some(t) = &b.tail { return self.find_bind_type_in_expr(name, t); }
                None
            }
            _ => None,
        }
    }

    fn count_struct_lits_in_block(b: &crate::ast::Block) -> usize {
        let mut n = 0;
        for s in &b.stmts { n += Self::count_struct_lits_in_stmt(s); }
        if let Some(t) = &b.tail { n += Self::count_struct_lits_in_expr(t); }
        n
    }

    fn count_struct_lits_in_stmt(s: &Stmt) -> usize {
        match &s.kind {
            StmtKind::Let { init, .. } => init.as_ref().map_or(0, Self::count_struct_lits_in_expr),
            StmtKind::Assign { target, value } => {
                Self::count_struct_lits_in_expr(target) + Self::count_struct_lits_in_expr(value)
            }
            StmtKind::Expr(e) => Self::count_struct_lits_in_expr(e),
            StmtKind::Return(Some(e)) => Self::count_struct_lits_in_expr(e),
            StmtKind::While { cond, body } => {
                Self::count_struct_lits_in_expr(cond) + Self::count_struct_lits_in_block(body)
            }
            _ => 0,
        }
    }

    fn count_struct_lits_in_expr(e: &Expr) -> usize {
        match &e.kind {
            ExprKind::StructLit { fields, .. } => {
                1 + fields.iter().map(|(_, v)| Self::count_struct_lits_in_expr(v)).sum::<usize>()
            }
            ExprKind::Array(items) => {
                1 + items.iter().map(Self::count_struct_lits_in_expr).sum::<usize>()
            }
            ExprKind::Unary { expr, .. } => Self::count_struct_lits_in_expr(expr),
            ExprKind::Binary { left, right, .. } => {
                Self::count_struct_lits_in_expr(left) + Self::count_struct_lits_in_expr(right)
            }
            ExprKind::Call { callee, args } => {
                let payload_self = if let ExprKind::Path(segs) = &callee.kind {
                    if segs.len() == 2 && !args.is_empty() { 1 } else { 0 }
                } else { 0 };
                payload_self
                    + Self::count_struct_lits_in_expr(callee)
                    + args.iter().map(Self::count_struct_lits_in_expr).sum::<usize>()
            }
            ExprKind::Paren(inner) => Self::count_struct_lits_in_expr(inner),
            ExprKind::Field { object, .. } => Self::count_struct_lits_in_expr(object),
            ExprKind::If { cond, then_block, else_branch } => {
                Self::count_struct_lits_in_expr(cond)
                    + Self::count_struct_lits_in_block(then_block)
                    + else_branch.as_ref().map_or(0, |e| Self::count_struct_lits_in_expr(e))
            }
            ExprKind::Block(b) => Self::count_struct_lits_in_block(b),
            _ => 0,
        }
    }

    fn lookup_struct_var(&self, name: &str) -> Option<String> {
        for scope in self.struct_vars.iter().rev() {
            if let Some(s) = scope.get(name) {
                return Some(s.clone());
            }
        }
        None
    }

    fn emit_file(&mut self, file: &File) {
        self.register_structs(file);
        self.register_enums(file);
        self.collect_strings(file);
        writeln!(self.out, "(module").ok();
        self.indent = 1;
        self.ind();
        writeln!(self.out, "(import \"env\" \"print_str\" (func $print_str (param i32)))").ok();
        self.ind();
        writeln!(self.out, "(import \"env\" \"print_int\" (func $print_int (param i64)))").ok();
        // FFI: emit imports for extern "C" fns so `call $NAME` resolves.
        // W-1: signatures only; string/heap interactions handled later.
        for item in &file.items {
            if let ItemKind::ExternBlock(eb) = &item.kind {
                for f in &eb.fns {
                    // Record return type so infer_ty(Call) can resolve `let v = extern_fn()`.
                    let ret_ty = match &f.ret {
                        Some(t) => self.ty_to_wasm(t),
                        None => WasmTy::Void,
                    };
                    self.extern_rets.insert(f.name.clone(), ret_ty);
                    let params: Vec<String> = f.params.iter().enumerate()
                        .map(|(i, (_, t))| format!("(param $p{} {})", i, Self::wat_ty_str(&self.ty_to_wasm(t))))
                        .collect();
                    let ret = match &f.ret {
                        Some(t) => {
                            let wt = self.ty_to_wasm(t);
                            if matches!(wt, WasmTy::Void) { String::new() }
                            else { format!(" (result {})", Self::wat_ty_str(&wt)) }
                        }
                        None => String::new(),
                    };
                    self.ind();
                    if params.is_empty() {
                        writeln!(self.out, "(import \"env\" \"{n}\" (func ${n}{r}))", n = f.name, r = ret).ok();
                    } else {
                        writeln!(self.out, "(import \"env\" \"{n}\" (func ${n} {p}{r}))", n = f.name, p = params.join(" "), r = ret).ok();
                    }
                }
            }
        }
        self.ind();
        writeln!(self.out, "(memory 1)").ok();
        self.ind();
        writeln!(self.out, "(export \"memory\" (memory 0))").ok();
        let mut has_alloc_use = false;
        for item in &file.items {
            if let ItemKind::Fn(f) = &item.kind {
                for stmt in &f.body.stmts {
                    if Self::count_struct_lits_in_stmt(stmt) > 0 { has_alloc_use = true; break; }
                }
                if has_alloc_use { break; }
                if let Some(t) = &f.body.tail {
                    if Self::count_struct_lits_in_expr(t) > 0 { has_alloc_use = true; break; }
                }
            }
        }
        // **T out-params: heap promotion uses bump_malloc. Detect &var uses
        // across all functions so the function is emitted when needed.
        let mut has_addr_taken = false;
        for item in &file.items {
            if let ItemKind::Fn(f) = &item.kind {
                let mut s = std::collections::HashSet::new();
                for stmt in &f.body.stmts { Self::scan_addr_taken_in_stmt(stmt, &mut s); }
                if let Some(t) = &f.body.tail { Self::scan_addr_taken_in_expr(t, &mut s); }
                if !s.is_empty() { has_addr_taken = true; break; }
            }
        }
        let needs_bump_malloc = !self.structs.is_empty()
            || !self.enum_payloads.is_empty()
            || has_alloc_use
            || has_addr_taken;
        if needs_bump_malloc {
            let heap_start = (self.next_offset + 7) & !7;
            self.ind();
            writeln!(self.out, "(global $heap_top (mut i32) (i32.const {}))", heap_start).ok();
            self.ind();
            writeln!(self.out, "(func $bump_malloc (param $size i32) (result i32)").ok();
            self.ind();
            writeln!(self.out, "  (local $ptr i32)").ok();
            self.ind();
            writeln!(self.out, "  global.get $heap_top").ok();
            self.ind();
            writeln!(self.out, "  local.set $ptr").ok();
            self.ind();
            writeln!(self.out, "  global.get $heap_top").ok();
            self.ind();
            writeln!(self.out, "  local.get $size").ok();
            self.ind();
            writeln!(self.out, "  i32.add").ok();
            self.ind();
            writeln!(self.out, "  global.set $heap_top").ok();
            self.ind();
            writeln!(self.out, "  local.get $ptr").ok();
            self.ind();
            writeln!(self.out, ")").ok();
        }
        let mut strings: Vec<(String, u32)> = self.string_offsets.iter().map(|(k, v)| (k.clone(), *v)).collect();
        strings.sort_by_key(|(_, off)| *off);
        for (content, offset) in &strings {
            self.ind();
            let escaped = Self::escape_wat_string(content);
            writeln!(self.out, "(data (i32.const {}) \"{}\")", offset, escaped).ok();
        }
        for item in &file.items {
            if let ItemKind::Fn(sig) = &item.kind {
                self.emit_fn(sig);
            }
        }
        // Export `main` so host (Node.js, wasmtime) can call it as entry point.
        // Without this, `instance.exports.main` is undefined and node fails with
        // "exports.main is not a function".
        let has_main = file.items.iter().any(|it| matches!(&it.kind, ItemKind::Fn(sig) if sig.name == "main"));
        if has_main {
            self.ind();
            writeln!(self.out, "(export \"main\" (func $main))").ok();
        }
        // Export bump_malloc so host can allocate its own dynamic blocks.
        // Not required for Aster programs (they call it internally), but
        // enables host-side allocation for FFI patterns (e.g., passing
        // buffers to C via WASM memory).
        if self.structs.len() > 0 || self.enum_payloads.len() > 0 {
            self.ind();
            writeln!(self.out, "(export \"bump_malloc\" (func $bump_malloc))").ok();
        }
        self.indent = 0;
        writeln!(self.out, ")").ok();
    }

    fn ty_to_wasm(&self, ty: &Ty) -> WasmTy {
        match &ty.kind {
            TyKind::Unit => WasmTy::Void,
            TyKind::Path(segs) if segs.len() == 1 => match segs[0].as_str() {
                "int" => WasmTy::I64,
                "bool" => WasmTy::I32,
                "float" => WasmTy::F64,
                "unit" => WasmTy::Void,
                "string" => WasmTy::I32,
                other => {
                    if self.structs.contains_key(other) || self.enums.contains_key(other) {
                        WasmTy::I32
                    } else {
                        WasmTy::I64
                    }
                }
            },
            // FFI pointers: *T and &T both become i32 (WASM linear memory offset).
            // Without this they fall through to I64 — wrong for strlen/malloc.
            TyKind::Ptr(_) | TyKind::Ref { .. } => WasmTy::I32,
            _ => WasmTy::I64,
        }
    }

    fn wat_ty_str(t: &WasmTy) -> &'static str {
        match t {
            WasmTy::I32 => "i32",
            WasmTy::I64 => "i64",
            WasmTy::F64 => "f64",
            WasmTy::Void => "void",
        }
    }

    fn emit_fn(&mut self, sig: &FnSig) {
        let ret = match &sig.ret { Some(t) => self.ty_to_wasm(t), None => WasmTy::Void };
        self.ind();
        write!(self.out, "(func ${}", sig.name).ok();
        let params = sig.params.clone();
        for (pname, pty) in &params {
            let pt = self.ty_to_wasm(pty);
            write!(self.out, " (param ${} {})", pname, pt.wat()).ok();
        }
        if ret != WasmTy::Void {
            write!(self.out, " (result {})", ret.wat()).ok();
        }
        self.out.push('\n');

        self.locals.push(HashMap::new());
        self.struct_vars.push(HashMap::new());
        for (pname, pty) in &params {
            let pt = self.ty_to_wasm(pty);
            self.locals.last_mut().unwrap().insert(pname.clone(), pt);
            if let TyKind::Path(segs) = &pty.kind {
                if segs.len() == 1 && self.structs.contains_key(&segs[0]) {
                    self.struct_vars
                        .last_mut()
                        .unwrap()
                        .insert(pname.clone(), segs[0].clone());
                }
            }
        }
        self.indent += 1;

        for stmt in &sig.body.stmts {
            if let StmtKind::Let { name, ty, init, .. } = &stmt.kind {
                if self.locals.last().unwrap().contains_key(name) { continue; }
                let lty = match ty {
                    Some(t) => self.ty_to_wasm(t),
                    None => init.as_ref().and_then(|e| self.infer_ty(e)).unwrap_or(WasmTy::I64),
                };
                self.ind();
                write!(self.out, "(local ${} {})", name, lty.wat()).ok();
                self.out.push('\n');
                self.locals.last_mut().unwrap().insert(name.clone(), lty);
                // Track struct vars
                let struct_name_opt: Option<String> = match ty {
                    Some(t) => match &t.kind {
                        TyKind::Path(segs) if segs.len() == 1 && self.structs.contains_key(&segs[0]) => {
                            Some(segs[0].clone())
                        }
                        _ => None,
                    },
                    None => init.as_ref().and_then(|e| {
                        if let ExprKind::StructLit { name: sn, .. } = &e.kind {
                            if self.structs.contains_key(sn) { Some(sn.clone()) } else { None }
                        } else { None }
                    }),
                };
                if let Some(sn) = struct_name_opt {
                    self.struct_vars.last_mut().unwrap().insert(name.clone(), sn);
                }
            }
        }

        // Temp locals for struct literal construction
        let num_tmps: usize = sig.body.stmts.iter().map(Self::count_struct_lits_in_stmt).sum::<usize>()
            + sig.body.tail.as_ref().map_or(0, |t| Self::count_struct_lits_in_expr(t));
        for i in 0..num_tmps {
            self.ind();
            writeln!(self.out, "(local $tmp_struct_{} i32)", i).ok();
        }
        self.next_struct_tmp = 0;

        // **T out-params: promote addr-taken mutable pointer locals to heap.
        // Scan whole body for &var occurrences, promote matching `let mut x: *T`.
        {
            let mut addr_taken = std::collections::HashSet::new();
            for stmt in &sig.body.stmts { Self::scan_addr_taken_in_stmt(stmt, &mut addr_taken); }
            if let Some(t) = &sig.body.tail { Self::scan_addr_taken_in_expr(t, &mut addr_taken); }
            let mut promoted_set = std::collections::HashSet::new();
            for stmt in &sig.body.stmts {
                if let StmtKind::Let { mutable: true, name, ty: Some(t), .. } = &stmt.kind {
                    if addr_taken.contains(name) {
                        let lty = self.ty_to_wasm(t);
                        if matches!(lty, WasmTy::I32) {
                            promoted_set.insert(name.clone());
                        }
                    }
                }
            }
            self.heap_locals.push(promoted_set);
        }

        // Bind locals (from match patterns)
        let mut bind_names: Vec<String> = Vec::new();
        for stmt in &sig.body.stmts { Self::collect_bind_names_in_stmt(stmt, &mut bind_names); }
        if let Some(t) = &sig.body.tail { Self::collect_bind_names_in_expr(t, &mut bind_names); }
        for name in &bind_names {
            if self.locals.last().unwrap().contains_key(name) { continue; }
            let wty = self.find_bind_type(name, &sig.body).unwrap_or(WasmTy::I64);
            self.ind();
            writeln!(self.out, "(local ${} {})", name, wty.wat()).ok();
            self.locals.last_mut().unwrap().insert(name.clone(), wty);
        }

        for stmt in &sig.body.stmts { self.emit_stmt(stmt); }

        if let Some(tail) = &sig.body.tail {
            self.emit_expr(tail);
            if ret == WasmTy::Void {
                self.ind();
                writeln!(self.out, "drop").ok();
            }
        } else if ret != WasmTy::Void {
            let has_return = sig
                .body
                .stmts
                .iter()
                .any(|s| matches!(s.kind, StmtKind::Return(_)));
            if has_return {
                self.ind();
                writeln!(self.out, "unreachable").ok();
            } else {
                self.error("function has non-void return type but no tail expression", sig.body.span);
            }
        }

        if !self.heap_locals.is_empty() { self.heap_locals.pop(); }
        self.locals.pop();
        self.struct_vars.pop();
        self.indent -= 1;
        self.ind();
        writeln!(self.out, ")").ok();
    }

    fn is_promoted(&self, name: &str) -> bool {
        self.heap_locals.last().map(|s| s.contains(name)).unwrap_or(false)
    }

    fn scan_addr_taken_in_expr(e: &Expr, out: &mut std::collections::HashSet<String>) {
        match &e.kind {
            ExprKind::Unary { op: UnOp::Ref | UnOp::RefMut, expr } => {
                if let ExprKind::Path(segs) = &expr.kind {
                    if segs.len() == 1 { out.insert(segs[0].clone()); }
                }
            }
            ExprKind::Binary { left, right, .. } => {
                Self::scan_addr_taken_in_expr(left, out);
                Self::scan_addr_taken_in_expr(right, out);
            }
            ExprKind::Call { callee, args } => {
                Self::scan_addr_taken_in_expr(callee, out);
                for a in args { Self::scan_addr_taken_in_expr(a, out); }
            }
            ExprKind::Paren(inner) => Self::scan_addr_taken_in_expr(inner, out),
            ExprKind::If { cond, then_block, else_branch } => {
                Self::scan_addr_taken_in_expr(cond, out);
                for s in &then_block.stmts { Self::scan_addr_taken_in_stmt(s, out); }
                if let Some(eb) = else_branch { Self::scan_addr_taken_in_expr(eb, out); }
            }
            _ => {}
        }
    }

    fn scan_addr_taken_in_stmt(s: &Stmt, out: &mut std::collections::HashSet<String>) {
        match &s.kind {
            StmtKind::Let { init: Some(e), .. } => Self::scan_addr_taken_in_expr(e, out),
            StmtKind::Assign { value, .. } => Self::scan_addr_taken_in_expr(value, out),
            StmtKind::Expr(e) | StmtKind::Return(Some(e)) => Self::scan_addr_taken_in_expr(e, out),
            StmtKind::While { cond, body } => {
                Self::scan_addr_taken_in_expr(cond, out);
                for st in &body.stmts { Self::scan_addr_taken_in_stmt(st, out); }
                if let Some(t) = &body.tail { Self::scan_addr_taken_in_expr(t, out); }
            }
            _ => {}
        }
    }

    fn emit_stmt(&mut self, stmt: &Stmt) {
        match &stmt.kind {
            StmtKind::Let { name, init, .. } => {
                if self.is_promoted(name) {
                    // Heap-promoted: allocate 4-byte slot, store init value in it
                    self.ind();
                    writeln!(self.out, "i32.const 4").ok();
                    self.ind();
                    writeln!(self.out, "call $bump_malloc").ok();
                    self.ind();
                    writeln!(self.out, "local.set ${}", name).ok();
                    self.ind();
                    writeln!(self.out, "local.get ${}", name).ok();
                    if let Some(e) = init {
                        if matches!(self.heap_locals.last().and_then(|_| Some(e.kind.clone())), Some(ExprKind::Lit(Lit::Int(_)))) {
                            if let ExprKind::Lit(Lit::Int(s)) = &e.kind {
                                self.ind(); writeln!(self.out, "i32.const {}", s).ok();
                            }
                        } else {
                            self.emit_expr(e);
                        }
                    } else {
                        self.ind(); writeln!(self.out, "i32.const 0").ok();
                    }
                    self.ind(); writeln!(self.out, "i32.store").ok();
                    return;
                }
                match init {
                    Some(e) => {
                        // Coerce integer literal 0 to I32/F64 when target local
                        // type differs (e.g. `let mut db: *char = 0` — Lit::Int
                        // emits i64.const, but $db is i32 slot).
                        let target_ty = self.locals.iter().rev()
                            .find_map(|m| m.get(name).copied());
                        let coerce_ok = matches!(
                            (&target_ty, &e.kind),
                            (Some(WasmTy::I32), ExprKind::Lit(Lit::Int(_)))
                        );
                        if coerce_ok {
                            if let ExprKind::Lit(Lit::Int(s)) = &e.kind {
                                self.ind();
                                writeln!(self.out, "i32.const {}", s).ok();
                            }
                        } else {
                            self.emit_expr(e);
                        }
                        self.ind();
                        writeln!(self.out, "local.set ${}", name).ok();
                    }
                    None => self.error("`let` without init not supported in WASM MVP", stmt.span),
                }
            }
            StmtKind::Assign { target, value } => {
                if let ExprKind::Path(segs) = &target.kind {
                    if segs.len() == 1 {
                        if self.is_promoted(&segs[0]) {
                            self.ind();
                            writeln!(self.out, "local.get ${}", segs[0]).ok();
                            self.emit_expr(value);
                            self.ind();
                            writeln!(self.out, "i32.store").ok();
                        } else {
                            self.emit_expr(value);
                            self.ind();
                            writeln!(self.out, "local.set ${}", segs[0]).ok();
                        }
                    } else {
                        self.error("complex assignment target not supported in WASM", target.span);
                    }
                } else {
                    self.error("complex assignment target not supported in WASM", target.span);
                }
            }
            StmtKind::Expr(e) => {
                self.emit_expr(e);
                if self.infer_ty(e).is_some() && self.infer_ty(e) != Some(WasmTy::Void) {
                    self.ind();
                    writeln!(self.out, "drop").ok();
                }
            }
            StmtKind::Return(Some(e)) => {
                self.emit_expr(e);
                self.ind();
                writeln!(self.out, "return").ok();
            }
            StmtKind::Return(None) => {
                self.ind();
                writeln!(self.out, "return").ok();
            }
            StmtKind::While { cond, body } => {
                let n = self.label_counter;
                self.label_counter += 1;
                self.ind();
                writeln!(self.out, "block $break_{}", n).ok();
                self.indent += 1;
                self.ind();
                writeln!(self.out, "loop $continue_{}", n).ok();
                self.indent += 1;
                self.emit_expr(cond);
                self.ind();
                writeln!(self.out, "i32.eqz").ok();
                self.ind();
                writeln!(self.out, "br_if $break_{}", n).ok();
                for st in &body.stmts { self.emit_stmt(st); }
                if let Some(t) = &body.tail { self.emit_expr(t); }
                self.ind();
                writeln!(self.out, "br $continue_{}", n).ok();
                self.indent -= 1;
                self.ind();
                writeln!(self.out, "end").ok();
                self.indent -= 1;
                self.ind();
                writeln!(self.out, "end").ok();
            }
            _ => self.error("unsupported statement in WASM backend", stmt.span),
        }
    }

    fn emit_expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Lit(l) => self.emit_lit(l),
            ExprKind::Path(segs) if segs.len() == 1 => {
                self.ind();
                writeln!(self.out, "local.get ${}", segs[0]).ok();
                if self.is_promoted(&segs[0]) {
                    self.ind();
                    writeln!(self.out, "i32.load").ok();
                }
            }
            ExprKind::Paren(inner) => self.emit_expr(inner),
            ExprKind::Unary { op, expr } => match op {
                UnOp::Neg => {
                    self.ind();
                    writeln!(self.out, "i64.const 0").ok();
                    self.emit_expr(expr);
                    self.ind();
                    writeln!(self.out, "i64.sub").ok();
                }
                UnOp::Not => {
                    self.emit_expr(expr);
                    self.ind();
                    writeln!(self.out, "i32.eqz").ok();
                }
                // &var / &mut var: struct locals already hold the heap pointer
                // (i32 offset), so `&p` = `local.get $p` at WASM level - no
                // instruction needed. Primitives needing real address-of would
                // require alloca + store; deferred until there is a real case.
                UnOp::Ref | UnOp::RefMut => {
                    let promoted_name: Option<String> = if let ExprKind::Path(segs) = &expr.kind {
                        if segs.len() == 1 && self.is_promoted(&segs[0]) {
                            Some(segs[0].clone())
                        } else { None }
                    } else { None };
                    if let Some(name) = promoted_name {
                        self.ind();
                        writeln!(self.out, "local.get ${}", name).ok();
                    } else {
                        self.emit_expr(expr);
                    }
                }
                _ => self.error("unsupported unary op in WASM", e.span),
            },
            ExprKind::Binary { op, left, right } => {
                self.emit_expr(left);
                self.emit_expr(right);
                let op_str = match op {
                    BinOp::Add => "i64.add",
                    BinOp::Sub => "i64.sub",
                    BinOp::Mul => "i64.mul",
                    BinOp::Div => "i64.div_s",
                    BinOp::Eq => "i64.eq",
                    BinOp::Ne => "i64.ne",
                    BinOp::Lt => "i64.lt_s",
                    BinOp::Le => "i64.le_s",
                    BinOp::Gt => "i64.gt_s",
                    BinOp::Ge => "i64.ge_s",
                    _ => { self.error("unsupported binop in WASM", e.span); "i64.const 0" }
                };
                self.ind();
                writeln!(self.out, "{}", op_str).ok();
            }
            ExprKind::Call { callee, args } => {
                if let ExprKind::Path(segs) = &callee.kind {
                    if segs.len() == 2 {
                        if let Some(ptys) = self.enum_payloads.get(&segs[0])
                            .and_then(|m| m.get(&segs[1])).cloned()
                        {
                            if !ptys.is_empty() && ptys.len() == args.len() {
                                let size = *self.enum_sizes.get(&segs[0]).unwrap_or(&8);
                                let idx = self.enums.get(&segs[0])
                                    .and_then(|info| info.variants.iter().position(|v| v == &segs[1]))
                                    .unwrap_or(0);
                                let tmp = format!("$tmp_struct_{}", self.next_struct_tmp);
                                self.next_struct_tmp += 1;
                                self.ind(); writeln!(self.out, "i32.const {}", size).ok();
                                self.ind(); writeln!(self.out, "call $bump_malloc").ok();
                                self.ind(); writeln!(self.out, "local.set {}", tmp).ok();
                                self.ind(); writeln!(self.out, "local.get {}", tmp).ok();
                                self.ind(); writeln!(self.out, "i32.const {}", idx).ok();
                                self.ind(); writeln!(self.out, "i32.store offset=0").ok();
                                for (i, arg) in args.iter().enumerate() {
                                    let pty = ptys.get(i).copied().unwrap_or(WasmTy::I64);
                                    let offset = 8 + 8 * i as u32;
                                    self.ind(); writeln!(self.out, "local.get {}", tmp).ok();
                                    self.emit_expr(arg);
                                    self.ind(); writeln!(self.out, "{} offset={}", pty.store_op(), offset).ok();
                                }
                                self.ind(); writeln!(self.out, "local.get {}", tmp).ok();
                                return;
                            }
                        }
                    }
                }
                let name = match &callee.kind {
                    ExprKind::Path(segs) if segs.len() == 1 => segs[0].clone(),
                    _ => { self.error("only direct calls supported in WASM", callee.span); return; }
                };
                match name.as_str() {
                    "print" => {
                        if args.len() == 1 {
                            self.emit_expr(&args[0]);
                            self.ind();
                            writeln!(self.out, "call $print_str").ok();
                        } else {
                            self.error("print expects 1 arg", callee.span);
                        }
                        return;
                    }
                    "print_int" => {
                        if args.len() == 1 {
                            self.emit_expr(&args[0]);
                            self.ind();
                            writeln!(self.out, "call $print_int").ok();
                        } else {
                            self.error("print_int expects 1 arg", callee.span);
                        }
                        return;
                    }
                    _ => {}
                }
                for a in args { self.emit_expr(a); }
                self.ind();
                writeln!(self.out, "call ${}", name).ok();
            }
            ExprKind::If { cond, then_block, else_branch } => {
                let result_ty = then_block.tail.as_ref().and_then(|t| self.infer_ty(t)).unwrap_or(WasmTy::Void);
                self.emit_expr(cond);
                self.ind();
                if result_ty != WasmTy::Void {
                    writeln!(self.out, "if (result {})", result_ty.wat()).ok();
                } else {
                    writeln!(self.out, "if").ok();
                }
                self.indent += 1;
                for st in &then_block.stmts { self.emit_stmt(st); }
                if let Some(t) = &then_block.tail { self.emit_expr(t); }
                self.indent -= 1;
                if let Some(eb) = else_branch {
                    self.ind();
                    writeln!(self.out, "else").ok();
                    self.indent += 1;
                    if let ExprKind::Block(b) = &eb.kind {
                        for st in &b.stmts { self.emit_stmt(st); }
                        if let Some(t) = &b.tail { self.emit_expr(t); }
                    } else {
                        self.emit_expr(eb);
                    }
                    self.indent -= 1;
                }
                self.ind();
                writeln!(self.out, "end").ok();
            }
            ExprKind::StructLit { name, fields } => {
                let info = match self.structs.get(name) {
                    Some(i) => i.clone(),
                    None => {
                        self.error(format!("unknown struct `{}`", name), e.span);
                        return;
                    }
                };
                let tmp = format!("$tmp_struct_{}", self.next_struct_tmp);
                self.next_struct_tmp += 1;

                self.ind();
                writeln!(self.out, "i32.const {}", info.size).ok();
                self.ind();
                writeln!(self.out, "call $bump_malloc").ok();
                self.ind();
                writeln!(self.out, "local.set {}", tmp).ok();

                for (fname, fty, offset) in &info.fields {
                    let val_opt = fields.iter().find(|(n, _)| n == fname).map(|(_, v)| v);
                    self.ind();
                    writeln!(self.out, "local.get {}", tmp).ok();
                    match val_opt {
                        Some(v) => self.emit_expr(v),
                        None => {
                            self.ind();
                            writeln!(self.out, "{}", fty.zero_const()).ok();
                        }
                    }
                    self.ind();
                    writeln!(self.out, "{} offset={}", fty.store_op(), offset).ok();
                }
                self.ind();
                writeln!(self.out, "local.get {}", tmp).ok();
            }
            ExprKind::Field { object, name } => {
                let sname_opt: Option<String> = if let ExprKind::Path(segs) = &object.kind {
                    if segs.len() == 1 {
                        self.lookup_struct_var(&segs[0])
                    } else { None }
                } else { None };
                match sname_opt {
                    Some(sname) => {
                        let info_opt = self.structs.get(&sname).cloned();
                        match info_opt {
                            Some(info) => match info.fields.iter().find(|(n, _, _)| n == name) {
                                Some((_, fty, offset)) => {
                                    self.emit_expr(object);
                                    self.ind();
                                    writeln!(self.out, "{} offset={}", fty.load_op(), offset).ok();
                                }
                                None => self.error(
                                    format!("struct `{}` has no field `{}`", sname, name),
                                    e.span,
                                ),
                            },
                            None => self.error(format!("unknown struct `{}`", sname), e.span),
                        }
                    }
                    None => self.error("cannot access field on non-struct value", e.span),
                }
            }
            ExprKind::Path(segs) if segs.len() == 2 => {
                if let Some(info) = self.enums.get(&segs[0]) {
                    if let Some(idx) = info.variants.iter().position(|v| v == &segs[1]) {
                        self.ind();
                        writeln!(self.out, "i32.const {}", idx).ok();
                    } else {
                        self.error(
                            format!("unknown variant `{}::{}`", segs[0], segs[1]),
                            e.span,
                        );
                    }
                } else {
                    self.error(format!("unknown enum `{}`", segs[0]), e.span);
                }
            }
            ExprKind::Match { scrutinee, arms } => {
                let result_ty = arms
                    .first()
                    .and_then(|a| self.infer_ty(&a.body))
                    .unwrap_or(WasmTy::Void);
                self.emit_match_chain(scrutinee, arms, result_ty);
            }
            ExprKind::Array(items) => {
                let elem_size = 8u32;
                let size = items.len() as u32 * elem_size;
                let tmp = format!("$tmp_struct_{}", self.next_struct_tmp);
                self.next_struct_tmp += 1;
                self.ind();
                writeln!(self.out, "i32.const {}", size).ok();
                self.ind();
                writeln!(self.out, "call $bump_malloc").ok();
                self.ind();
                writeln!(self.out, "local.set {}", tmp).ok();
                for (i, item) in items.iter().enumerate() {
                    let offset = i as u32 * elem_size;
                    self.ind();
                    writeln!(self.out, "local.get {}", tmp).ok();
                    self.emit_expr(item);
                    self.ind();
                    writeln!(self.out, "i64.store offset={}", offset).ok();
                }
                self.ind();
                writeln!(self.out, "local.get {}", tmp).ok();
            }
            ExprKind::Index { object, index } => {
                self.emit_expr(object);
                self.emit_expr(index);
                self.ind();
                writeln!(self.out, "i64.const 8").ok();
                self.ind();
                writeln!(self.out, "i64.mul").ok();
                self.ind();
                writeln!(self.out, "i32.wrap_i64").ok();
                self.ind();
                writeln!(self.out, "i32.add").ok();
                self.ind();
                writeln!(self.out, "i64.load").ok();
            }
            ExprKind::Closure { .. } => self.error("closures not yet supported in WASM backend (planned Phase 5)", e.span),
            _ => self.error("unsupported expression in WASM backend", e.span),
        }
    }

    fn emit_match_chain(&mut self, scrutinee: &Expr, arms: &[MatchArm], result_ty: WasmTy) {
        if arms.is_empty() {
            return;
        }
        // Last arm is the default -- emit body unconditionally (sema validates exhaustiveness)
        if arms.len() == 1 {
            if let Pattern::Bind(name) = &arms[0].pattern {
                self.ind();
                self.emit_expr(scrutinee);
                self.ind();
                writeln!(self.out, "local.set ${}", name).ok();
            }
            self.emit_expr(&arms[0].body);
            return;
        }
        let arm = &arms[0];
        // Guards not yet supported in WASM
        if arm.guard.is_some() {
            self.error("match guards not yet supported in WASM backend", arm.span);
            return;
        }
        // Emit pattern condition
        let has_condition = match &arm.pattern {
            Pattern::Lit(lit) => {
                self.ind();
                self.emit_expr(scrutinee);
                self.emit_lit(lit);
                self.ind();
                let op = match self.infer_ty(scrutinee) {
                    Some(WasmTy::I32) => "i32.eq",
                    Some(WasmTy::F64) => "f64.eq",
                    _ => "i64.eq",
                };
                writeln!(self.out, "{}", op).ok();
                true
            }
            Pattern::EnumVariant {
                enum_name,
                variant_name,
                payload_binds,
            } => {
                let idx_opt = self
                    .enums
                    .get(enum_name)
                    .and_then(|info| info.variants.iter().position(|v| v == variant_name));
                let has_payload_map = self.enum_payloads.contains_key(enum_name);
                match idx_opt {
                    Some(idx) => {
                        self.ind();
                        self.emit_expr(scrutinee);
                        if has_payload_map {
                            self.ind();
                            writeln!(self.out, "i32.load offset=0").ok();
                        }
                        self.ind();
                        writeln!(self.out, "i32.const {}", idx).ok();
                        self.ind();
                        writeln!(self.out, "i32.eq").ok();
                        if has_payload_map && !payload_binds.is_empty() {
                            if let Some(ptys) = self.enum_payloads.get(enum_name)
                                .and_then(|m| m.get(variant_name)).cloned()
                            {
                                let saved_out = std::mem::take(&mut self.out);
                                let saved_indent = self.indent;
                                self.indent = saved_indent + 1;
                                for (bi, bind) in payload_binds.iter().enumerate() {
                                    let pty = ptys.get(bi).copied().unwrap_or(WasmTy::I64);
                                    let offset = 8 + 8 * bi as u32;
                                    self.ind();
                                    self.emit_expr(scrutinee);
                                    self.ind();
                                    writeln!(self.out, "{} offset={}", pty.load_op(), offset).ok();
                                    self.ind();
                                    writeln!(self.out, "local.set ${}", bind).ok();
                                    if let Some(tname) = self.enum_payload_types.get(enum_name).and_then(|m| m.get(variant_name)).and_then(|v| v.get(bi)).cloned() {
                                        if self.structs.contains_key(&tname) {
                                            self.struct_vars.last_mut().unwrap().insert(bind.clone(), tname);
                                        }
                                    }
                                }
                                self.pending_pre_body = std::mem::replace(&mut self.out, saved_out);
                                self.indent = saved_indent;
                            }
                        }
                        true
                    }
                    None => {
                        self.error(
                            format!("unknown variant `{}::{}`", enum_name, variant_name),
                            arm.span,
                        );
                        false
                    }
                }
            }
            Pattern::Bind(name) => {
                self.ind();
                self.emit_expr(scrutinee);
                self.ind();
                writeln!(self.out, "local.set ${}", name).ok();
                false
            }
            Pattern::Wildcard => false,
        };
        if !has_condition {
            // Wildcard without guard -- matches unconditionally; emit body and stop
            self.emit_expr(&arm.body);
            return;
        }
        // Emit: if (result T) <arm-body> else <rest> end
        self.ind();
        if result_ty != WasmTy::Void {
            writeln!(self.out, "if (result {})", result_ty.wat()).ok();
        } else {
            writeln!(self.out, "if").ok();
        }
        self.indent += 1;
        let pre = std::mem::take(&mut self.pending_pre_body);
        self.out.push_str(&pre);
        self.emit_expr(&arm.body);
        self.indent -= 1;
        self.ind();
        writeln!(self.out, "else").ok();
        self.indent += 1;
        self.emit_match_chain(scrutinee, &arms[1..], result_ty);
        self.indent -= 1;
        self.ind();
        writeln!(self.out, "end").ok();
    }

    fn emit_lit(&mut self, l: &Lit) {
        match l {
            Lit::Int(s) => {
                self.ind();
                writeln!(self.out, "i64.const {}", s).ok();
            }
            Lit::Bool(b) => {
                self.ind();
                writeln!(self.out, "i32.const {}", if *b { 1 } else { 0 }).ok();
            }
            Lit::Float(s) => {
                self.ind();
                writeln!(self.out, "f64.const {}", s).ok();
            }
            Lit::Str(s) => {
                let offset_opt: Option<u32> = self.string_offsets.get(s).copied();
                if let Some(offset) = offset_opt {
                    self.ind();
                    writeln!(self.out, "i32.const {}", offset).ok();
                } else {
                    self.error("string literal not collected (internal error)", Span::dummy());
                }
            }
            Lit::Char(_) => self.error("char literals not yet supported in WASM backend", Span::dummy()),
            Lit::Unit => self.error("unit literals not supported in WASM MVP", Span::dummy()),
        }
    }

    fn infer_ty(&self, e: &Expr) -> Option<WasmTy> {
        match &e.kind {
            ExprKind::Lit(Lit::Int(_)) => Some(WasmTy::I64),
            ExprKind::Lit(Lit::Bool(_)) => Some(WasmTy::I32),
            ExprKind::Lit(Lit::Float(_)) => Some(WasmTy::F64),
            ExprKind::Lit(Lit::Str(_)) => Some(WasmTy::I32),
            ExprKind::Lit(_) => Some(WasmTy::Void),
            ExprKind::Path(segs) if segs.len() == 2 => {
                if self.enums.contains_key(&segs[0]) {
                    Some(WasmTy::I32)
                } else {
                    None
                }
            }
            ExprKind::Call { callee, args } => {
                if let ExprKind::Path(segs) = &callee.kind {
                    if segs.len() == 2 && !args.is_empty()
                        && self.enum_payloads.get(&segs[0])
                            .and_then(|m| m.get(&segs[1]))
                            .map(|tys| !tys.is_empty())
                            .unwrap_or(false)
                    {
                        return Some(WasmTy::I32);
                    }
                    if segs.len() == 1 {
                        match segs[0].as_str() {
                            "print" | "print_int" => return Some(WasmTy::Void),
                            _ => {}
                        }
                        // FFI extern functions: look up declared return type.
                        if let Some(ret) = self.extern_rets.get(&segs[0]) {
                            return Some(ret.clone());
                        }
                    }
                }
                None
            }
            ExprKind::Path(segs) if segs.len() == 1 => {
                self.locals.iter().rev().find_map(|m| m.get(&segs[0]).cloned())
            }
            ExprKind::Paren(inner) => self.infer_ty(inner),
            ExprKind::Unary { op, .. } => match op {
                UnOp::Not => Some(WasmTy::I32),
                UnOp::Neg => Some(WasmTy::I64),
                _ => None,
            },
            ExprKind::Binary { op, .. } => match op {
                BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => Some(WasmTy::I32),
                _ => Some(WasmTy::I64),
            },
            ExprKind::Array(_) => Some(WasmTy::I32),
            ExprKind::Index { .. } => Some(WasmTy::I64),
            ExprKind::If { then_block, .. } => then_block.tail.as_ref().and_then(|t| self.infer_ty(t)),

            ExprKind::StructLit { name, .. } => {
                if self.structs.contains_key(name) { Some(WasmTy::I32) } else { None }
            }
            ExprKind::Field { object, name } => {
                if let ExprKind::Path(segs) = &object.kind {
                    if segs.len() == 1 {
                        if let Some(sname) = self.lookup_struct_var(&segs[0]) {
                            if let Some(info) = self.structs.get(&sname) {
                                if let Some((_, fty, _)) = info.fields.iter().find(|(n, _, _)| n == name) {
                                    return Some(*fty);
                                }
                            }
                        }
                    }
                }
                None
            }
            _ => None,
        }
    }
}
