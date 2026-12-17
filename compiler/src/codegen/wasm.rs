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

#[derive(Clone)]
struct WasmClosureInfo {
    id: usize,
    params: Vec<(String, WasmTy)>,
    ret: WasmTy,
    captures: Vec<(String, WasmTy, bool)>, // (name, ty, by_ref)
    body: Expr,
}
struct WasmEmitter {
    out: String,
    errors: Vec<Diagnostic>,
    indent: usize,
    locals: Vec<HashMap<String, WasmTy>>,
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
    addr_taken: std::collections::HashSet<String>,
    addr_taken_tys: HashMap<String, WasmTy>,
    closures: std::collections::HashMap<String, (Vec<(String, WasmTy)>, Box<Expr>)>,
    cap_closures: std::collections::HashMap<String, (usize, bool)>,
    wasm_closures: Vec<WasmClosureInfo>,
}

impl WasmEmitter {
    fn new() -> Self {
        Self {
            out: String::new(),
            errors: Vec::new(),
            indent: 0,
            locals: Vec::new(),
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
            addr_taken: std::collections::HashSet::new(),
            addr_taken_tys: HashMap::new(),
            closures: std::collections::HashMap::new(),
            cap_closures: std::collections::HashMap::new(),
            wasm_closures: Vec::new(),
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
            } else if let ItemKind::Impl(ib) = &item.kind { for m in &ib.methods { self.collect_strings_in_block(&m.body); } }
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
                if let ExprKind::Path(segs) = &callee.kind {
                    if segs.len() == 1 && self.try_emit_neuroform_call(&segs[0], args) {
                        return;
                    }
                }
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
            StmtKind::Let { init: Some(e), .. } => Self::collect_bind_names_in_expr(e, out),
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
            ExprKind::Try { inner } => 1 + Self::count_struct_lits_in_expr(inner),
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
            writeln!(self.out, "  ;; NeuroAster Neuromorphic SNN LIF & Neural MAC Core (WASM)").ok();
            writeln!(self.out, "  (func $aster_snn_lif_step (param $v i32) (param $cur i32) (param $th i32) (result i32)").ok();
            writeln!(self.out, "    (if (result i32) (i32.ge_s (i32.add (i32.shr_s (local.get $v) (i32.const 1)) (local.get $cur)) (local.get $th))").ok();
            writeln!(self.out, "      (then (i32.const 1)) (else (i32.const 0))))").ok();
            writeln!(self.out, "  (func $aster_nn_mac (param $acc i32) (param $w i32) (param $x i32) (result i32)").ok();
            writeln!(self.out, "    (i32.add (local.get $acc) (i32.mul (local.get $w) (local.get $x))))").ok();
        }
        self.indent = 1;
        self.ind();
        writeln!(self.out, "(import \"env\" \"print_str\" (func $print_str (param i32)))").ok();
        self.ind();
        writeln!(self.out, "(import \"env\" \"print_int\" (func $print_int (param i64)))").ok();
self.ind();
        writeln!(self.out, "(import \"env\" \"print_float\" (func $print_float (param f64)))").ok();
        self.ind();
        writeln!(self.out, "(import \"env\" \"sin\" (func $sin (param f64) (result f64)))").ok();
        self.ind();
        writeln!(self.out, "(import \"env\" \"cos\" (func $cos (param f64) (result f64)))").ok();
        self.ind();
        writeln!(self.out, "(import \"env\" \"tan\" (func $tan (param f64) (result f64)))").ok();
        self.ind();
        writeln!(self.out, "(import \"env\" \"strlen\" (func $strlen (param i32) (result i64)))").ok();
        self.ind();
        writeln!(self.out, "(import \"env\" \"aster_str_trim\" (func $aster_str_trim (param i32) (result i32)))").ok();
        self.ind();
        writeln!(self.out, "(import \"env\" \"aster_str_to_uppercase\" (func $aster_str_to_uppercase (param i32) (result i32)))").ok();
        self.ind();
        writeln!(self.out, "(import \"env\" \"aster_str_to_lowercase\" (func $aster_str_to_lowercase (param i32) (result i32)))").ok();
        self.ind();
        writeln!(self.out, "(import \"env\" \"aster_str_replace\" (func $aster_str_replace (param i32 i32 i32) (result i32)))").ok();
        self.ind();
        writeln!(self.out, "(import \"env\" \"aster_str_repeat\" (func $aster_str_repeat (param i32 i64) (result i32)))").ok();
        self.ind();
        writeln!(self.out, "(import \"env\" \"aster_str_trim_start\" (func $aster_str_trim_start (param i32) (result i32)))").ok();
        self.ind();
        writeln!(self.out, "(import \"env\" \"aster_str_trim_end\" (func $aster_str_trim_end (param i32) (result i32)))").ok();
        writeln!(self.out, "(import \"env\" \"aster_str_split\" (func $aster_str_split (param i32 i32) (result i32)))").ok();
        self.ind();
        writeln!(self.out, "(import \"env\" \"aster_str_pad_left\" (func $aster_str_pad_left (param i32 i64 i32) (result i32)))").ok();
        self.ind();
        writeln!(self.out, "(import \"env\" \"aster_str_pad_right\" (func $aster_str_pad_right (param i32 i64 i32) (result i32)))").ok();
        self.ind();
        writeln!(self.out, "(import \"env\" \"aster_str_index_of\" (func $aster_str_index_of (param i32 i32) (result i64)))").ok();
        self.ind();
        writeln!(self.out, "(import \"env\" \"aster_str_is_empty\" (func $aster_str_is_empty (param i32) (result i32)))").ok();
        self.ind();
        writeln!(self.out, "(import \"env\" \"aster_str_contains\" (func $aster_str_contains (param i32 i32) (result i32)))").ok();
        self.ind();
        writeln!(self.out, "(import \"env\" \"aster_str_starts_with\" (func $aster_str_starts_with (param i32 i32) (result i32)))").ok();
        self.ind();
        writeln!(self.out, "(import \"env\" \"aster_str_ends_with\" (func $aster_str_ends_with (param i32 i32) (result i32)))").ok();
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
                if Self::has_ref_in_block(&f.body) { has_alloc_use = true; break; }
                for stmt in &f.body.stmts {
                    if Self::count_struct_lits_in_stmt(stmt) > 0 { has_alloc_use = true; break; }
                }
                if has_alloc_use { break; }
                if let Some(t) = &f.body.tail {
                    if Self::count_struct_lits_in_expr(t) > 0 { has_alloc_use = true; break; }
                }
            }
        }
        let needs_bump_malloc = !self.structs.is_empty()
            || !self.enum_payloads.is_empty()
            || has_alloc_use;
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
            } else if let ItemKind::Impl(ib) = &item.kind {
                for m in &ib.methods {
                    let mut renamed = m.clone();
                    renamed.name = format!("{}_{}", ib.type_name, m.name);
                    let ret_ty = match &m.ret { Some(t) => self.ty_to_wasm(t), None => WasmTy::Void };
                    self.extern_rets.insert(renamed.name.clone(), ret_ty);
                    self.emit_fn(&renamed);
                }
            }
        }
        // Export `main` so host (Node.js, wasmtime) can call it as entry point.
        // Without this, `instance.exports.main` is undefined and node fails with
        // "exports.main is not a function".
        let collected_wasm_closures = std::mem::take(&mut self.wasm_closures);
        if !collected_wasm_closures.is_empty() {
            for wc in &collected_wasm_closures {
                self.emit_wasm_closure_fn(wc);
            }
            self.ind();
            writeln!(self.out, "(table {} funcref)", collected_wasm_closures.len()).ok();
            let names: Vec<String> = collected_wasm_closures
                .iter()
                .map(|wc| format!("$__closure_{}", wc.id))
                .collect();
            self.ind();
            writeln!(self.out, "(elem (i32.const 0) {})", names.join(" ")).ok();
        }
        let has_main = file.items.iter().any(|it| matches!(&it.kind, ItemKind::Fn(sig) if sig.name == "main"));
        if has_main {
            self.ind();
            writeln!(self.out, "(export \"main\" (func $main))").ok();
        }
        // Export bump_malloc so host can allocate its own dynamic blocks.
        // Not required for Aster programs (they call it internally), but
        // enables host-side allocation for FFI patterns (e.g., passing
        // buffers to C via WASM memory).
        if !self.structs.is_empty() || !self.enum_payloads.is_empty() {
            self.ind();
            writeln!(self.out, "(export \"bump_malloc\" (func $bump_malloc))").ok();
        }
        self.indent = 0;
        writeln!(self.out, ")").ok();
    }

    fn collect_free_vars_wasm(
        e: &Expr,
        bound: &std::collections::HashSet<String>,
        out: &mut std::collections::BTreeSet<String>,
    ) {
        match &e.kind {
            ExprKind::Path(segs) if segs.len() == 1 => {
                if !bound.contains(&segs[0]) {
                    out.insert(segs[0].clone());
                }
            }
            ExprKind::Unary { expr, .. } | ExprKind::Paren(expr) | ExprKind::Cast { expr, .. } => {
                Self::collect_free_vars_wasm(expr, bound, out);
            }
            ExprKind::Binary { left, right, .. } => {
                Self::collect_free_vars_wasm(left, bound, out);
                Self::collect_free_vars_wasm(right, bound, out);
            }
            ExprKind::Call { callee, args } => {
                if !matches!(&callee.kind, ExprKind::Path(segs) if segs.len() == 1) {
                    Self::collect_free_vars_wasm(callee, bound, out);
                }
                for a in args {
                    Self::collect_free_vars_wasm(a, bound, out);
                }
            }
            ExprKind::Field { object, .. } => Self::collect_free_vars_wasm(object, bound, out),
            ExprKind::Index { object, index } => {
                Self::collect_free_vars_wasm(object, bound, out);
                Self::collect_free_vars_wasm(index, bound, out);
            }
            ExprKind::Block(b) => {
                let mut inner = bound.clone();
                for st in &b.stmts {
                    Self::collect_free_vars_stmt_wasm(st, &mut inner, out);
                }
                if let Some(t) = &b.tail {
                    Self::collect_free_vars_wasm(t, &inner, out);
                }
            }
            ExprKind::If { cond, then_block, else_branch } => {
                Self::collect_free_vars_wasm(cond, bound, out);
                let mut tb = bound.clone();
                for st in &then_block.stmts {
                    Self::collect_free_vars_stmt_wasm(st, &mut tb, out);
                }
                if let Some(t) = &then_block.tail {
                    Self::collect_free_vars_wasm(t, &tb, out);
                }
                if let Some(eb) = else_branch {
                    Self::collect_free_vars_wasm(eb, bound, out);
                }
            }
            _ => {}
        }
    }

    fn collect_free_vars_stmt_wasm(
        s: &Stmt,
        bound: &mut std::collections::HashSet<String>,
        out: &mut std::collections::BTreeSet<String>,
    ) {
        match &s.kind {
            StmtKind::Let { name, init, .. } => {
                if let Some(e) = init {
                    Self::collect_free_vars_wasm(e, bound, out);
                }
                bound.insert(name.clone());
            }
            StmtKind::Assign { target, value } => {
                Self::collect_free_vars_wasm(target, bound, out);
                Self::collect_free_vars_wasm(value, bound, out);
            }
            StmtKind::Expr(e) | StmtKind::Return(Some(e)) => {
                Self::collect_free_vars_wasm(e, bound, out);
            }
            StmtKind::While { cond, body } => {
                Self::collect_free_vars_wasm(cond, bound, out);
                let mut wb = bound.clone();
                for st in &body.stmts {
                    Self::collect_free_vars_stmt_wasm(st, &mut wb, out);
                }
                if let Some(t) = &body.tail {
                    Self::collect_free_vars_wasm(t, &wb, out);
                }
            }
            _ => {}
        }
    }

    fn collect_mutated_vars_wasm(e: &Expr, out: &mut std::collections::BTreeSet<String>) {
        match &e.kind {
            ExprKind::Block(b) => {
                for st in &b.stmts {
                    Self::collect_mutated_vars_stmt_wasm(st, out);
                }
                if let Some(t) = &b.tail {
                    Self::collect_mutated_vars_wasm(t, out);
                }
            }
            ExprKind::If { cond, then_block, else_branch } => {
                Self::collect_mutated_vars_wasm(cond, out);
                for st in &then_block.stmts {
                    Self::collect_mutated_vars_stmt_wasm(st, out);
                }
                if let Some(t) = &then_block.tail {
                    Self::collect_mutated_vars_wasm(t, out);
                }
                if let Some(eb) = else_branch {
                    Self::collect_mutated_vars_wasm(eb, out);
                }
            }
            ExprKind::Paren(inner) | ExprKind::Unary { expr: inner, .. } | ExprKind::Cast { expr: inner, .. } => {
                Self::collect_mutated_vars_wasm(inner, out);
            }
            ExprKind::Binary { left, right, .. } => {
                Self::collect_mutated_vars_wasm(left, out);
                Self::collect_mutated_vars_wasm(right, out);
            }
            _ => {}
        }
    }

    fn collect_mutated_vars_stmt_wasm(s: &Stmt, out: &mut std::collections::BTreeSet<String>) {
        match &s.kind {
            StmtKind::Assign { target, value } => {
                if let ExprKind::Path(segs) = &target.kind {
                    if segs.len() == 1 {
                        out.insert(segs[0].clone());
                    }
                }
                Self::collect_mutated_vars_wasm(value, out);
            }
            StmtKind::Let { init: Some(e), .. } | StmtKind::Expr(e) | StmtKind::Return(Some(e)) => {
                Self::collect_mutated_vars_wasm(e, out);
            }
            StmtKind::While { cond, body } => {
                Self::collect_mutated_vars_wasm(cond, out);
                for st in &body.stmts {
                    Self::collect_mutated_vars_stmt_wasm(st, out);
                }
                if let Some(t) = &body.tail {
                    Self::collect_mutated_vars_wasm(t, out);
                }
            }
            _ => {}
        }
    }

    fn emit_wasm_closure_fn(&mut self, c: &WasmClosureInfo) {
        self.ind();
        write!(self.out, "(func $__closure_{}", c.id).ok();
        for (pname, pty) in &c.params {
            write!(self.out, " (param ${} {})", pname, pty.wat()).ok();
        }
        write!(self.out, " (param $__env i32)").ok();
        if c.ret != WasmTy::Void {
            write!(self.out, " (result {})", c.ret.wat()).ok();
        }
        writeln!(self.out).ok();
        self.indent += 1;

        let mut scope: HashMap<String, WasmTy> = HashMap::new();
        for (pname, pty) in &c.params {
            scope.insert(pname.clone(), *pty);
        }

        let saved_addr_taken = std::mem::take(&mut self.addr_taken);
        let saved_addr_taken_tys = std::mem::take(&mut self.addr_taken_tys);

        for (cname, cty, by_ref) in &c.captures {
            self.ind();
            if *by_ref {
                writeln!(self.out, "(local ${} i32)", cname).ok();
                scope.insert(cname.clone(), WasmTy::I32);
                self.addr_taken.insert(cname.clone());
                self.addr_taken_tys.insert(cname.clone(), *cty);
            } else {
                writeln!(self.out, "(local ${} {})", cname, cty.wat()).ok();
                scope.insert(cname.clone(), *cty);
            }
        }

        // Unpack captures from $__env in linear memory
        for (idx, (cname, cty, by_ref)) in c.captures.iter().enumerate() {
            let off = idx * 8;
            self.ind();
            writeln!(self.out, "local.get $__env").ok();
            self.ind();
            if *by_ref {
                writeln!(self.out, "i64.load offset={}", off).ok();
                self.ind();
                writeln!(self.out, "i32.wrap_i64").ok();
            } else {
                writeln!(self.out, "{} offset={}", cty.load_op(), off).ok();
            }
            self.ind();
            writeln!(self.out, "local.set ${}", cname).ok();
        }

        self.locals.push(scope);
        self.struct_vars.push(HashMap::new());
        if let ExprKind::Block(b) = &c.body.kind {
            for stmt in &b.stmts {
                self.emit_stmt(stmt);
            }
            if let Some(tail) = &b.tail {
                self.emit_expr(tail);
            }
        } else {
            self.emit_expr(&c.body);
        }
        self.struct_vars.pop();
        self.locals.pop();

        self.addr_taken = saved_addr_taken;
        self.addr_taken_tys = saved_addr_taken_tys;

        self.indent -= 1;
        self.ind();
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
            // Without this they fall through to I64 ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â wrong for strlen/malloc.
            TyKind::Ptr(_) | TyKind::ConstPtr(_) | TyKind::Ref { .. } => WasmTy::I32,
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
            self.locals.last_mut().expect("locals stack non-empty after push").insert(pname.clone(), pt);
            let inner_ty = match &pty.kind { TyKind::Ref { inner, .. } => inner.as_ref(), _ => pty };
            if let TyKind::Path(segs) = &inner_ty.kind {
                if segs.len() == 1 && self.structs.contains_key(&segs[0]) {
                    self.struct_vars
                        .last_mut().expect("locals stack non-empty after push")
                        .insert(pname.clone(), segs[0].clone());
                }
            }
        }
        self.indent += 1;

        self.addr_taken.clear();
        self.addr_taken_tys.clear();
        Self::collect_addr_taken_in_block(&sig.body, &mut self.addr_taken);
        self.declare_locals_recursive(&sig.body);

        // Temp locals for struct literal construction
        let num_tmps: usize = sig.body.stmts.iter().map(Self::count_struct_lits_in_stmt).sum::<usize>()
            + sig.body.tail.as_ref().map_or(0, |t| Self::count_struct_lits_in_expr(t));
        for i in 0..num_tmps {
            self.ind();
            writeln!(self.out, "(local $tmp_struct_{} i32)", i).ok();
        }
        self.next_struct_tmp = 0;

        // Bind locals (from match patterns)
        let mut bind_names: Vec<String> = Vec::new();
        for stmt in &sig.body.stmts { Self::collect_bind_names_in_stmt(stmt, &mut bind_names); }
        if let Some(t) = &sig.body.tail { Self::collect_bind_names_in_expr(t, &mut bind_names); }
        for name in &bind_names {
            if self.locals.last().expect("last() guard: caller verified non-empty").contains_key(name) { continue; }
            let wty = self.find_bind_type(name, &sig.body).unwrap_or(WasmTy::I64);
            self.ind();
            writeln!(self.out, "(local ${} {})", name, wty.wat()).ok();
            self.locals.last_mut().expect("locals stack non-empty after push").insert(name.clone(), wty);
        }

        if sig.name.starts_with("aster_call_capfn_") && !sig.params.is_empty() {
            let cap_param = &sig.params[0].0;
            let user_params = &sig.params[1..];
            self.ind();
            writeln!(self.out, "(local $__fn_idx i32)").ok();
            self.ind();
            writeln!(self.out, "local.get ${}", cap_param).ok();
            self.ind();
            writeln!(self.out, "i64.load offset=0").ok();
            self.ind();
            writeln!(self.out, "i32.wrap_i64").ok();
            self.ind();
            writeln!(self.out, "local.set $__fn_idx").ok();

            for (pname, _) in user_params {
                self.ind();
                writeln!(self.out, "local.get ${}", pname).ok();
            }
            self.ind();
            writeln!(self.out, "local.get ${}", cap_param).ok();
            self.ind();
            writeln!(self.out, "i64.load offset=8").ok();
            self.ind();
            writeln!(self.out, "i32.wrap_i64").ok();

            self.ind();
            writeln!(self.out, "local.get $__fn_idx").ok();

            let mut type_sig = String::from("(type");
            for (_, pty) in user_params {
                let pt = self.ty_to_wasm(pty);
                write!(type_sig, " (param {})", pt.wat()).ok();
            }
            type_sig.push_str(" (param i32)");
            if ret != WasmTy::Void {
                write!(type_sig, " (result {})", ret.wat()).ok();
            }
            type_sig.push(')');
            self.ind();
            writeln!(self.out, "(call_indirect {})", type_sig).ok();

            self.locals.pop();
            self.struct_vars.pop();
            self.indent -= 1;
            self.ind();
            writeln!(self.out, ")").ok();
            return;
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

        self.locals.pop();
        self.struct_vars.pop();
        self.indent -= 1;
        self.ind();
        writeln!(self.out, ")").ok();
    }

        fn substitute_binding_wasm(&self, e: &Expr, name: &str, sub: &Expr) -> Expr {
        match &e.kind {
            ExprKind::Path(segs) if segs.len() == 1 && segs[0] == name => sub.clone(),
            ExprKind::Paren(inner) => Expr::new(ExprKind::Paren(Box::new(self.substitute_binding_wasm(inner, name, sub))), e.span),
            ExprKind::Unary { op, expr } => Expr::new(ExprKind::Unary { op: *op, expr: Box::new(self.substitute_binding_wasm(expr, name, sub)) }, e.span),
            ExprKind::Binary { op, left, right } => Expr::new(ExprKind::Binary { op: *op, left: Box::new(self.substitute_binding_wasm(left, name, sub)), right: Box::new(self.substitute_binding_wasm(right, name, sub)) }, e.span),
            ExprKind::Call { callee, args } => Expr::new(ExprKind::Call { callee: Box::new(self.substitute_binding_wasm(callee, name, sub)), args: args.iter().map(|a| self.substitute_binding_wasm(a, name, sub)).collect() }, e.span),
            _ => e.clone(),
        }
    }

    fn emit_stmt(&mut self, stmt: &Stmt) {
        match &stmt.kind {
            StmtKind::Let { name, init: Some(e), .. } if matches!(&e.kind, ExprKind::Closure { .. }) => {
                if let ExprKind::Closure { params, ret, body } = &e.kind {
                    let mapped: Vec<(String, WasmTy)> = params.iter()
                        .map(|(p, t)| (p.clone(), self.ty_to_wasm(t)))
                        .collect();
                    let ret_wty = ret.as_ref().map(|t| self.ty_to_wasm(t)).unwrap_or(WasmTy::I64);
                    let mut bound = std::collections::HashSet::new();
                    for (p, _) in params {
                        bound.insert(p.clone());
                    }
                    let mut free = std::collections::BTreeSet::new();
                    Self::collect_free_vars_wasm(body, &bound, &mut free);
                    let mut mutated = std::collections::BTreeSet::new();
                    Self::collect_mutated_vars_wasm(body, &mut mutated);

                    let mut captures: Vec<(String, WasmTy, bool)> = Vec::new();
                    for fname in free {
                        let outer_ty = self.locals.iter().rev().find_map(|m| m.get(&fname).copied());
                        if let Some(lty) = outer_ty {
                            let is_addr = self.addr_taken.contains(&fname);
                            let val_ty = if is_addr {
                                self.addr_taken_tys.get(&fname).copied().unwrap_or(WasmTy::I64)
                            } else {
                                lty
                            };
                            let by_ref = mutated.contains(&fname) && is_addr;
                            captures.push((fname, val_ty, by_ref));
                        }
                    }

                    let id = self.wasm_closures.len();
                    let has_env = !captures.is_empty();
                    if has_env {
                        let env_bytes = captures.len() * 8;
                        self.ind();
                        writeln!(self.out, "(local $__closure_env_{} i32)", id).ok();
                        self.ind();
                        writeln!(self.out, "i32.const {}", env_bytes).ok();
                        self.ind();
                        writeln!(self.out, "call $bump_malloc").ok();
                        self.ind();
                        writeln!(self.out, "local.set $__closure_env_{}", id).ok();

                        for (idx, (cname, cty, by_ref)) in captures.iter().enumerate() {
                            let off = idx * 8;
                            self.ind();
                            writeln!(self.out, "local.get $__closure_env_{}", id).ok();
                            if *by_ref {
                                self.ind();
                                writeln!(self.out, "local.get ${}", cname).ok();
                                self.ind();
                                writeln!(self.out, "i64.extend_i32_u").ok();
                                self.ind();
                                writeln!(self.out, "i64.store offset={}", off).ok();
                            } else if self.addr_taken.contains(cname) {
                                self.ind();
                                writeln!(self.out, "local.get ${}", cname).ok();
                                self.ind();
                                writeln!(self.out, "{}", cty.load_op()).ok();
                                self.ind();
                                writeln!(self.out, "{} offset={}", cty.store_op(), off).ok();
                            } else {
                                self.ind();
                                writeln!(self.out, "local.get ${}", cname).ok();
                                self.ind();
                                writeln!(self.out, "{} offset={}", cty.store_op(), off).ok();
                            }
                        }
                    }

                    self.wasm_closures.push(WasmClosureInfo {
                        id,
                        params: mapped.clone(),
                        ret: ret_wty,
                        captures,
                        body: (**body).clone(),
                    });
                    self.cap_closures.insert(name.clone(), (id, has_env));
                    self.closures.insert(name.clone(), (mapped, body.clone()));
                }
                return;
            }
            StmtKind::Return(Some(e)) if matches!(&e.kind, ExprKind::Call { callee, .. } if matches!(&callee.kind, ExprKind::Path(segs) if segs.len() == 1 && self.closures.contains_key(&segs[0]))) => {
                self.emit_expr(e);
                self.ind();
                writeln!(self.out, "return").ok();
                return;
            }
            StmtKind::Let { name, init, .. } => {
                match init {
                    Some(e) => {
                        if let ExprKind::Try { inner } = &e.kind {
                            let tmp = format!("$tmp_struct_{}", self.next_struct_tmp);
                            self.next_struct_tmp += 1;
                            let ok_ty = self.infer_ty(e).unwrap_or(WasmTy::I64);
                            self.emit_expr(inner);
                            self.ind(); writeln!(self.out, "local.set {}", tmp).ok();
                            self.ind(); writeln!(self.out, "local.get {}", tmp).ok();
                            self.ind(); writeln!(self.out, "i32.load offset=0").ok();
                            self.ind(); writeln!(self.out, "i32.const 1").ok();
                            self.ind(); writeln!(self.out, "i32.eq").ok();
                            self.ind(); writeln!(self.out, "if").ok();
                            self.indent += 1;
                            self.ind(); writeln!(self.out, "local.get {}", tmp).ok();
                            self.ind(); writeln!(self.out, "return").ok();
                            self.indent -= 1;
                            self.ind(); writeln!(self.out, "end").ok();
                            self.ind(); writeln!(self.out, "local.get {}", tmp).ok();
                            self.ind(); writeln!(self.out, "{} offset=8", ok_ty.load_op()).ok();
                            self.ind(); writeln!(self.out, "local.set ${}", name).ok();
                            return;
                        }
                        if let Some(&val_ty) = self.addr_taken_tys.get(name) {
                            self.ind(); writeln!(self.out, "i32.const 8").ok();
                            self.ind(); writeln!(self.out, "call $bump_malloc").ok();
                            self.ind(); writeln!(self.out, "local.set ${}", name).ok();
                            self.ind(); writeln!(self.out, "local.get ${}", name).ok();
                            self.emit_expr(e);
                            self.ind(); writeln!(self.out, "{}", val_ty.store_op()).ok();
                        } else {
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
                    }
                    None => self.error("`let` without init not supported in WASM MVP", stmt.span),
                }
            }
            StmtKind::Assign { target, value } => {
                match &target.kind {
                    ExprKind::Path(segs) if segs.len() == 1 => {
                        if let Some(&val_ty) = self.addr_taken_tys.get(&segs[0]) {
                            self.ind(); writeln!(self.out, "local.get ${}", segs[0]).ok();
                            self.emit_expr(value);
                            self.ind(); writeln!(self.out, "{}", val_ty.store_op()).ok();
                        } else {
                            self.emit_expr(value);
                            self.ind();
                            writeln!(self.out, "local.set ${}", segs[0]).ok();
                        }
                    }
                    ExprKind::Unary { op: UnOp::Deref, expr: ptr_expr } => {
                        let store_ty = self.infer_ty(value).unwrap_or(WasmTy::I64);
                        self.emit_expr(ptr_expr);
                        self.emit_expr(value);
                        self.ind();
                        writeln!(self.out, "{}", store_ty.store_op()).ok();
                    }
                    ExprKind::Index { object, index } => {
                        let store_ty = self.infer_ty(value).unwrap_or(WasmTy::I64);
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
                        self.emit_expr(value);
                        self.ind();
                        writeln!(self.out, "{}", store_ty.store_op()).ok();
                    }
                    _ => self.error("complex assignment target not supported in WASM", target.span),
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

    fn declare_locals_recursive(&mut self, block: &crate::ast::Block) {
        for stmt in &block.stmts {
            match &stmt.kind {
                StmtKind::Let { name, ty, init, .. } => {
                    if self.locals.last().map_or(true, |l| l.contains_key(name)) { continue; }
                    let val_ty = match ty {
                        Some(t) => self.ty_to_wasm(t),
                        None => init.as_ref().and_then(|e| self.infer_ty(e)).unwrap_or(WasmTy::I64),
                    };
                    let is_struct = matches!(ty, Some(t) if matches!(&t.kind, TyKind::Path(segs) if segs.len() == 1 && self.structs.contains_key(&segs[0]))) || matches!(init, Some(e) if matches!(&e.kind, ExprKind::StructLit { name: sn, .. } if self.structs.contains_key(sn)));
                    let lty = if self.addr_taken.contains(name) && !is_struct {
                        self.addr_taken_tys.insert(name.clone(), val_ty);
                        WasmTy::I32
                    } else {
                        val_ty
                    };
                    self.ind();
                    write!(self.out, "(local ${} {})", name, lty.wat()).ok();
                    self.out.push('\n');
                    if let Some(l) = self.locals.last_mut() { l.insert(name.clone(), lty); }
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
                        if let Some(sv) = self.struct_vars.last_mut() { sv.insert(name.clone(), sn); }
                    }
                }
                StmtKind::While { body, .. } => self.declare_locals_recursive(body),
                StmtKind::ForRange { body, .. } => self.declare_locals_recursive(body),
                StmtKind::Expr(e) => match &e.kind {
                    ExprKind::Block(b) => self.declare_locals_recursive(b),
                    ExprKind::If { then_block, else_branch, .. } => {
                        self.declare_locals_recursive(then_block);
                        if let Some(eb) = else_branch {
                            if let ExprKind::Block(b) = &eb.kind {
                                self.declare_locals_recursive(b);
                            }
                        }
                    }
                    _ => {}
                },
                _ => {}
            }
        }
    }
fn try_emit_neuroform_call(&mut self, name: &str, args: &[Expr]) -> bool {
    match name {
        "snn_step" if args.len() == 3 => {
            self.emit_expr(&args[0]);
            self.emit_expr(&args[1]);
            self.emit_expr(&args[2]);
            self.ind();
            writeln!(self.out, "call $aster_snn_lif_step").ok();
            true
        }
        "nn_mac" if args.len() == 3 => {
            self.emit_expr(&args[0]);
            self.emit_expr(&args[1]);
            self.emit_expr(&args[2]);
            self.ind();
            writeln!(self.out, "call $aster_nn_mac").ok();
            true
        }
        _ => false,
    }
}
    fn emit_expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Await { inner } => self.emit_expr(inner),
            ExprKind::Call { callee, args } if matches!(&callee.kind, ExprKind::Path(segs) if segs.len() == 1 && self.closures.contains_key(&segs[0])) => {
                if let ExprKind::Path(segs) = &callee.kind {
                    if let Some((c_params, c_body)) = self.closures.get(&segs[0]).cloned() {
                        let mut subst = (*c_body).clone();
                        for ((pname, _), arg) in c_params.iter().zip(args.iter()) {
                            subst = self.substitute_binding_wasm(&subst, pname, arg);
                        }
                        self.emit_expr(&subst);
                    }
                }
                return;
            }
            ExprKind::Lit(l) => self.emit_lit(l),
            ExprKind::Path(segs) if segs.len() == 1 => {
                let is_local = self.locals.iter().rev().any(|m| m.contains_key(&segs[0]));
                if !is_local {
                    let const_val = match segs[0].as_str() {
                        "PI" | "à¦ªà¦¾à¦‡" => Some("3.141592653589793"),
                        "E" => Some("2.718281828459045"),
                        "TAU" => Some("6.283185307179586"),
                        _ => None,
                    };
                    if let Some(val) = const_val {
                        self.ind();
                        writeln!(self.out, "f64.const {}", val).ok();
                        return;
                    }
                }
                self.ind();
                writeln!(self.out, "local.get ${}", segs[0]).ok();
                if let Some(&val_ty) = self.addr_taken_tys.get(&segs[0]) {
                    self.ind();
                    writeln!(self.out, "{}", val_ty.load_op()).ok();
                }
            }
            ExprKind::Paren(inner) => self.emit_expr(inner),
            ExprKind::Unary { op, expr } => match op {
                UnOp::Neg => {
                    let neg_ty = self.infer_ty(expr);
                    let neg_float = matches!(neg_ty, Some(WasmTy::F64));
                    self.ind();
                    if neg_float { writeln!(self.out, "f64.const 0.0").ok(); } else { writeln!(self.out, "i64.const 0").ok(); }
                    self.emit_expr(expr);
                    self.ind();
                    if neg_float { writeln!(self.out, "f64.sub").ok(); } else { writeln!(self.out, "i64.sub").ok(); }
                }
                UnOp::Not => {
                    self.emit_expr(expr);
                    self.ind();
                    writeln!(self.out, "i32.eqz").ok();
                }
                UnOp::BitNot => {
                    let bt_ty = self.infer_ty(expr);
                    if matches!(bt_ty, Some(WasmTy::F64)) {
                        self.error("float bitwise not supported in WASM", e.span);
                    }
                    self.emit_expr(expr);
                    self.ind();
                    writeln!(self.out, "i64.const -1").ok();
                    self.ind();
                    writeln!(self.out, "i64.xor").ok();
                }
                // &var / &mut var: struct locals already hold the heap pointer
                // (i32 offset), so `&p` = `local.get $p` at WASM level - no
                // instruction needed. Primitives needing real address-of would
                // require alloca + store; deferred until there is a real case.
                UnOp::Ref | UnOp::RefMut => {
                    if let ExprKind::Path(segs) = &expr.kind {
                        if segs.len() == 1 && self.addr_taken_tys.contains_key(&segs[0]) {
                            self.ind();
                            writeln!(self.out, "local.get ${}", segs[0]).ok();
                        } else {
                            self.emit_expr(expr);
                        }
                    } else {
                        self.emit_expr(expr);
                    }
                }
                UnOp::Deref => {
                    let load_ty = self.infer_ty(e).unwrap_or(WasmTy::I64);
                    self.emit_expr(expr);
                    self.ind();
                    writeln!(self.out, "{}", load_ty.load_op()).ok();
                }
            },
            ExprKind::Binary { op, left, right } => {
                self.emit_expr(left);
                self.emit_expr(right);
            let left_ty = self.infer_ty(left);
            let is_float = matches!(left_ty, Some(WasmTy::F64));
                let op_str = match op {
                    BinOp::Add => if is_float { "f64.add" } else { "i64.add" },
                    BinOp::Sub => if is_float { "f64.sub" } else { "i64.sub" },
                    BinOp::Mul => if is_float { "f64.mul" } else { "i64.mul" },
                    BinOp::Div => if is_float { "f64.div" } else { "i64.div_s" },
                    BinOp::Rem => if is_float { self.error("float % not supported in WASM", e.span); "i64.const 0" } else { "i64.rem_s" },
                    BinOp::Eq => if is_float { "f64.eq" } else { "i64.eq" },
                    BinOp::Ne => if is_float { "f64.ne" } else { "i64.ne" },
                    BinOp::Lt => if is_float { "f64.lt" } else { "i64.lt_s" },
                    BinOp::Le => if is_float { "f64.le" } else { "i64.le_s" },
                    BinOp::Gt => if is_float { "f64.gt" } else { "i64.gt_s" },
                    BinOp::Ge => if is_float { "f64.ge" } else { "i64.ge_s" },
                    BinOp::And => "i32.and",
                    BinOp::Or => "i32.or",
                    BinOp::BitAnd => if is_float { self.error("float bitwise not supported in WASM", e.span); "i64.const 0" } else { "i64.and" },
                    BinOp::BitOr => if is_float { self.error("float bitwise not supported in WASM", e.span); "i64.const 0" } else { "i64.or" },
                    BinOp::BitXor => if is_float { self.error("float bitwise not supported in WASM", e.span); "i64.const 0" } else { "i64.xor" },
                    BinOp::Shl => if is_float { self.error("float shift not supported in WASM", e.span); "i64.const 0" } else { "i64.shl" },
                    BinOp::Shr => if is_float { self.error("float shift not supported in WASM", e.span); "i64.const 0" } else { "i64.shr_s" },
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
                if let ExprKind::Field { object, name } = &callee.kind {
                    let recv_type = match &object.kind {
                        ExprKind::Path(segs) if segs.len() == 1 => {
                            self.struct_vars.iter().rev()
                                .find_map(|m| m.get(&segs[0]).cloned())
                                .unwrap_or_else(|| match self.infer_ty(object) {
                                    Some(WasmTy::F64) => "f64".to_string(),
                                    Some(WasmTy::I32) => "bool".to_string(),
                                    _ => "int".to_string(),
                                })
                        }
                        ExprKind::StructLit { name: sname, .. } => sname.clone(),
                        _ => match self.infer_ty(object) {
                            Some(WasmTy::F64) => "f64".to_string(),
                            Some(WasmTy::I32) => "bool".to_string(),
                            _ => "int".to_string(),
                        },
                    };
                    let mangled = format!("{}_{}", recv_type, name);
                    self.emit_expr(object);
                    for arg in args {
                        self.emit_expr(arg);
                    }
                    self.ind();
                    writeln!(self.out, "call ${}", mangled).ok();
                    return;
                }
                let name = match &callee.kind {
                    ExprKind::Path(segs) if segs.len() == 1 => match segs[0].as_str() {
                        "পরমমান" => "abs".to_string(),
                        "বর্গমূল" => "sqrt".to_string(),
                        "ঘাত" => "pow".to_string(),
                        "সর্বনিম্ন" => "min".to_string(),
                        "সর্বোচ্চ" => "max".to_string(),
                        "সীমাবদ্ধ" => "clamp".to_string(),
                        "সাইন" => "sin".to_string(),
                        "কস" => "cos".to_string(),
                        "ট্যান" => "tan".to_string(),
                        "ফ্লোর" => "floor".to_string(),
                        "সিল" => "ceil".to_string(),
                        "রাউন্ড" => "round".to_string(),
                        _ => segs[0].clone(),
                    },
                    _ => { self.error("only direct calls supported in WASM", callee.span); return; }
                };
                match name.as_str() {
                    "abs" if args.len() == 1 => {
                        let is_f64 = matches!(self.infer_ty(&args[0]), Some(WasmTy::F64));
                        self.emit_expr(&args[0]);
                        self.ind();
                        if is_f64 {
                            writeln!(self.out, "f64.abs").ok();
                        } else {
                            // i64 abs: (x ^ (x >> 63)) - (x >> 63)
                            writeln!(self.out, "i64.const 63").ok();
                            self.ind();
                            writeln!(self.out, "i64.shr_s").ok();
                        }
                        return;
                    }
                    "floor" | "ceil" | "round" if args.len() == 1 => {
                        self.emit_expr(&args[0]);
                        if !matches!(self.infer_ty(&args[0]), Some(WasmTy::F64)) {
                            self.ind();
                            writeln!(self.out, "f64.convert_i64_s").ok();
                        }
                        let op = match name.as_str() {
                            "floor" => "f64.floor",
                            "ceil" => "f64.ceil",
                            _ => "f64.nearest",
                        };
                        self.ind();
                        writeln!(self.out, "{}", op).ok();
                        return;
                    }
                    "sin" | "cos" | "tan" if args.len() == 1 => {
                        self.emit_expr(&args[0]);
                        if !matches!(self.infer_ty(&args[0]), Some(WasmTy::F64)) {
                            self.ind();
                            writeln!(self.out, "f64.convert_i64_s").ok();
                        }
                        self.ind();
                        writeln!(self.out, "call ${}", name).ok();
                        return;
                    }
                    "sqrt" if args.len() == 1 => {
                        self.emit_expr(&args[0]);
                        if !matches!(self.infer_ty(&args[0]), Some(WasmTy::F64)) {
                            self.ind();
                            writeln!(self.out, "f64.convert_i64_s").ok();
                        }
                        self.ind();
                        writeln!(self.out, "f64.sqrt").ok();
                        return;
                    }
                    "min" if args.len() == 2 => {
                        let is_f64 = matches!(self.infer_ty(&args[0]), Some(WasmTy::F64))
                            || matches!(self.infer_ty(&args[1]), Some(WasmTy::F64));
                        if is_f64 {
                            self.emit_expr(&args[0]);
                            if !matches!(self.infer_ty(&args[0]), Some(WasmTy::F64)) {
                                self.ind();
                                writeln!(self.out, "f64.convert_i64_s").ok();
                            }
                            self.emit_expr(&args[1]);
                            if !matches!(self.infer_ty(&args[1]), Some(WasmTy::F64)) {
                                self.ind();
                                writeln!(self.out, "f64.convert_i64_s").ok();
                            }
                            self.ind();
                            writeln!(self.out, "f64.min").ok();
                        } else {
                            self.emit_expr(&args[0]);
                            self.emit_expr(&args[1]);
                            self.emit_expr(&args[0]);
                            self.emit_expr(&args[1]);
                            self.ind();
                            writeln!(self.out, "i64.lt_s").ok();
                            self.ind();
                            writeln!(self.out, "select").ok();
                        }
                        return;
                    }
                    "max" if args.len() == 2 => {
                        let is_f64 = matches!(self.infer_ty(&args[0]), Some(WasmTy::F64))
                            || matches!(self.infer_ty(&args[1]), Some(WasmTy::F64));
                        if is_f64 {
                            self.emit_expr(&args[0]);
                            if !matches!(self.infer_ty(&args[0]), Some(WasmTy::F64)) {
                                self.ind();
                                writeln!(self.out, "f64.convert_i64_s").ok();
                            }
                            self.emit_expr(&args[1]);
                            if !matches!(self.infer_ty(&args[1]), Some(WasmTy::F64)) {
                                self.ind();
                                writeln!(self.out, "f64.convert_i64_s").ok();
                            }
                            self.ind();
                            writeln!(self.out, "f64.max").ok();
                        } else {
                            self.emit_expr(&args[0]);
                            self.emit_expr(&args[1]);
                            self.emit_expr(&args[0]);
                            self.emit_expr(&args[1]);
                            self.ind();
                            writeln!(self.out, "i64.gt_s").ok();
                            self.ind();
                            writeln!(self.out, "select").ok();
                        }
                        return;
                    }
                    "clamp" if args.len() == 3 => {
                        let is_f64 = matches!(self.infer_ty(&args[0]), Some(WasmTy::F64))
                            || matches!(self.infer_ty(&args[1]), Some(WasmTy::F64))
                            || matches!(self.infer_ty(&args[2]), Some(WasmTy::F64));
                        if is_f64 {
                            // f64.min(f64.max(val, lo), hi)
                            self.emit_expr(&args[0]);
                            if !matches!(self.infer_ty(&args[0]), Some(WasmTy::F64)) {
                                self.ind();
                                writeln!(self.out, "f64.convert_i64_s").ok();
                            }
                            self.emit_expr(&args[1]);
                            if !matches!(self.infer_ty(&args[1]), Some(WasmTy::F64)) {
                                self.ind();
                                writeln!(self.out, "f64.convert_i64_s").ok();
                            }
                            self.ind();
                            writeln!(self.out, "f64.max").ok();
                            self.emit_expr(&args[2]);
                            if !matches!(self.infer_ty(&args[2]), Some(WasmTy::F64)) {
                                self.ind();
                                writeln!(self.out, "f64.convert_i64_s").ok();
                            }
                            self.ind();
                            writeln!(self.out, "f64.min").ok();
                        } else {
                            // max(val, lo)
                            self.emit_expr(&args[0]);
                            self.emit_expr(&args[1]);
                            self.emit_expr(&args[0]);
                            self.emit_expr(&args[1]);
                            self.ind();
                            writeln!(self.out, "i64.gt_s").ok();
                            self.ind();
                            writeln!(self.out, "select").ok();
                            // min(above, hi) -> stack has [max_val]; push hi, compare, select
                            self.emit_expr(&args[2]);
                            self.emit_expr(&args[0]);
                            self.emit_expr(&args[1]);
                            self.emit_expr(&args[0]);
                            self.emit_expr(&args[1]);
                            self.ind();
                            writeln!(self.out, "i64.gt_s").ok();
                            self.ind();
                            writeln!(self.out, "select").ok();
                            self.emit_expr(&args[2]);
                            self.ind();
                            writeln!(self.out, "i64.lt_s").ok();
                            self.ind();
                            writeln!(self.out, "select").ok();
                        }
                        return;
                    }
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
                    }                    "__aster_trampoline_of" => {
                        if args.len() == 1 {
                            if let ExprKind::Path(asegs) = &args[0].kind {
                                if asegs.len() == 1 {
                                    if let Some(&(cid, _)) = self.cap_closures.get(&asegs[0]) {
                                        self.ind();
                                        writeln!(self.out, "i64.const {}", cid).ok();
                                        return;
                                    }
                                }
                            }
                        }
                        self.ind();
                        writeln!(self.out, "i64.const 0").ok();
                        return;
                    }
                    "__aster_env_of" => {
                        if args.len() == 1 {
                            if let ExprKind::Path(asegs) = &args[0].kind {
                                if asegs.len() == 1 {
                                    if let Some(&(cid, has_env)) = self.cap_closures.get(&asegs[0]) {
                                        if has_env {
                                            self.ind();
                                            writeln!(self.out, "local.get $__closure_env_{}", cid).ok();
                                            self.ind();
                                            writeln!(self.out, "i64.extend_i32_u").ok();
                                        } else {
                                            self.ind();
                                            writeln!(self.out, "i64.const 0").ok();
                                        }
                                        return;
                                    }
                                }
                            }
                        }
                        self.ind();
                        writeln!(self.out, "i64.const 0").ok();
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
                // Detect fully-diverging match (all arm bodies end in
                // return/break/continue). Such a match produces Void and must
                // be followed by `unreachable` so the enclosing function's
                // result type is satisfied.
                let all_diverge = !arms.is_empty()
                    && arms.iter().all(|a| Self::wasm_body_diverges(&a.body));
                let result_ty = if all_diverge {
                    WasmTy::Void
                } else {
                    arms.first()
                        .and_then(|a| self.infer_ty(&a.body))
                        .unwrap_or(WasmTy::Void)
                };
                self.emit_match_chain(scrutinee, arms, result_ty);
                if all_diverge {
                    self.ind();
                    writeln!(self.out, "unreachable").ok();
                }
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
            ExprKind::Block(b) => {
                // Block in expression position (e.g. match-arm `return e`
                // wrapped by parser into Block{stmts:[Return(e)],tail:None})
                for st in &b.stmts {
                    self.emit_stmt(st);
                }
                if let Some(tail) = &b.tail {
                    self.emit_expr(tail);
                }
            }
            ExprKind::Try { inner } => {
                let ok_ty = self.infer_ty(e).unwrap_or(WasmTy::I64);
                self.emit_expr(inner);
                self.ind(); writeln!(self.out, "{} offset=8", ok_ty.load_op()).ok();
            }
            ExprKind::Cast { expr, ty } => {
                let src_ty = self.infer_ty(expr).unwrap_or(WasmTy::I64);
                let dst_ty = self.ty_to_wasm(ty);
                self.emit_expr(expr);
                self.ind();
                match (src_ty, dst_ty) {
                    (WasmTy::I64, WasmTy::F64) => { writeln!(self.out, "f64.convert_i64_s").ok(); }
                    (WasmTy::I32, WasmTy::F64) => { writeln!(self.out, "f64.convert_i32_s").ok(); }
                    (WasmTy::F64, WasmTy::I64) => { writeln!(self.out, "i64.trunc_f64_s").ok(); }
                    (WasmTy::F64, WasmTy::I32) => { writeln!(self.out, "i32.trunc_f64_s").ok(); }
                    (WasmTy::I64, WasmTy::I32) => { writeln!(self.out, "i32.wrap_i64").ok(); }
                    (WasmTy::I32, WasmTy::I64) => { writeln!(self.out, "i64.extend_i32_s").ok(); }
                    _ => {}
                }
            }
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
                                            self.struct_vars.last_mut().expect("last_mut() guard: caller verified non-empty").insert(bind.clone(), tname);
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

    fn wasm_body_diverges(e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Block(b) => {
                if b.tail.is_some() { return false; }
                b.stmts.iter().any(|s| matches!(s.kind,
                    StmtKind::Return(_) | StmtKind::Break(_) | StmtKind::Continue))
            }
            _ => false,
        }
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
            ExprKind::Cast { ty, .. } => Some(self.ty_to_wasm(ty)),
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
                    if segs.len() == 2 && self.enum_payloads.contains_key(&segs[0]) {
                        return Some(WasmTy::I32);
                    }
                }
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
                        let mname = match segs[0].as_str() {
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
                        match mname {
                            "print" | "print_int" => return Some(WasmTy::Void),
                            "sqrt" | "pow" | "sin" | "cos" | "tan" | "floor" | "ceil" | "round" => return Some(WasmTy::F64),
                            "abs" => {
                                return if matches!(args.first().and_then(|a| self.infer_ty(a)), Some(WasmTy::F64)) {
                                    Some(WasmTy::F64)
                                } else {
                                    Some(WasmTy::I64)
                                };
                            }
                            "min" | "max" | "clamp" => {
                                let any_f64 = args.iter().any(|a| matches!(self.infer_ty(a), Some(WasmTy::F64)));
                                return Some(if any_f64 { WasmTy::F64 } else { WasmTy::I64 });
                            }
                            "strlen" | "aster_str_index_of" => return Some(WasmTy::I64),
                            "aster_str_trim"
                            | "aster_str_to_uppercase"
                            | "aster_str_to_lowercase"
                            | "aster_str_char_at"
                            | "aster_str_is_empty"
                            | "aster_str_contains"
                            | "aster_str_starts_with"
                            | "aster_str_ends_with" => return Some(WasmTy::I32),
                            _ => {}
                        }
                        // FFI extern functions: look up declared return type.
                        if let ExprKind::Field { object, name } = &callee.kind {
                        let recv_type = match &object.kind {
                            ExprKind::Path(segs) if segs.len() == 1 => {
                                self.struct_vars.iter().rev()
                                    .find_map(|m| m.get(&segs[0]).cloned())
                                    .unwrap_or_else(|| "int".to_string())
                            }
                            ExprKind::StructLit { name: sname, .. } => sname.clone(),
                            _ => "int".to_string(),
                        };
                        let mangled = format!("{}_{}", recv_type, name);
                        if let Some(ret) = self.extern_rets.get(&mangled) {
                            return Some(*ret);
                        }
                    }
                    if let Some(ret) = self.extern_rets.get(&segs[0]) {
                            return Some(*ret);
                        }
                    }
                }
                None
            }
            ExprKind::Path(segs) if segs.len() == 1 => {
                self.locals.iter().rev().find_map(|m| m.get(&segs[0]).cloned()).or_else(|| {
                    if matches!(segs[0].as_str(), "PI" | "E" | "TAU" | "à¦ªà¦¾à¦‡") {
                        Some(WasmTy::F64)
                    } else {
                        None
                    }
                })
            }
            ExprKind::Paren(inner) => self.infer_ty(inner),
            ExprKind::Unary { op, expr } => match op {
                UnOp::Ref | UnOp::RefMut => Some(WasmTy::I32),
                UnOp::Deref => Some(WasmTy::I64),
                UnOp::Not => Some(WasmTy::I32),
                UnOp::Neg => self.infer_ty(expr).or(Some(WasmTy::I64)),
                _ => None,
            },
            ExprKind::Binary { op, left, right } => match op {
                BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => Some(WasmTy::I32),
            _ => self.infer_ty(left).or_else(|| self.infer_ty(right)).or(Some(WasmTy::I64)),
            },
            ExprKind::Try { inner } => {
                if let ExprKind::Call { callee, .. } = &inner.kind {
                    if let ExprKind::Path(segs) = &callee.kind {
                        if segs.len() == 2 {
                            if let Some(wty) = self.enum_payloads.get(&segs[0])
                                .and_then(|m| m.get(&segs[1]).or_else(|| m.get("Ok")).or_else(|| m.get("Some")))
                                .and_then(|v| v.first().copied())
                            {
                                return Some(wty);
                            }
                        }
                    }
                }
                Some(WasmTy::I64)
            }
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

    fn has_ref_in_block(block: &crate::ast::Block) -> bool {
        let mut set = std::collections::HashSet::new();
        Self::collect_addr_taken_in_block(block, &mut set);
        !set.is_empty()
    }

    fn collect_addr_taken_in_block(block: &crate::ast::Block, out: &mut std::collections::HashSet<String>) {
        for stmt in &block.stmts { Self::collect_addr_taken_in_stmt(stmt, out); }
        if let Some(t) = &block.tail { Self::collect_addr_taken_in_expr(t, out); }
    }

    fn collect_addr_taken_in_stmt(stmt: &Stmt, out: &mut std::collections::HashSet<String>) {
        match &stmt.kind {
            StmtKind::Let { init: Some(e), .. } | StmtKind::Expr(e) | StmtKind::Return(Some(e)) => {
                Self::collect_addr_taken_in_expr(e, out);
            }
            StmtKind::Assign { target, value } => {
                Self::collect_addr_taken_in_expr(target, out);
                Self::collect_addr_taken_in_expr(value, out);
            }
            StmtKind::While { cond, body } => {
                Self::collect_addr_taken_in_expr(cond, out);
                Self::collect_addr_taken_in_block(body, out);
            }
            StmtKind::ForRange { start, end, body, .. } => {
                Self::collect_addr_taken_in_expr(start, out);
                Self::collect_addr_taken_in_expr(end, out);
                Self::collect_addr_taken_in_block(body, out);
            }
            _ => {}
        }
    }

    fn collect_addr_taken_in_expr(expr: &Expr, out: &mut std::collections::HashSet<String>) {
        match &expr.kind {
            ExprKind::Unary { op: UnOp::Ref | UnOp::RefMut, expr: inner } => {
                if let ExprKind::Path(segs) = &inner.kind {
                    if segs.len() == 1 { out.insert(segs[0].clone()); }
                }
                Self::collect_addr_taken_in_expr(inner, out);
            }
            ExprKind::Unary { expr: inner, .. } | ExprKind::Paren(inner) => {
                Self::collect_addr_taken_in_expr(inner, out);
            }
            ExprKind::Binary { left, right, .. } => {
                Self::collect_addr_taken_in_expr(left, out);
                Self::collect_addr_taken_in_expr(right, out);
            }
            ExprKind::Block(b) => Self::collect_addr_taken_in_block(b, out),
            ExprKind::If { cond, then_block, else_branch } => {
                Self::collect_addr_taken_in_expr(cond, out);
                Self::collect_addr_taken_in_block(then_block, out);
                if let Some(eb) = else_branch { Self::collect_addr_taken_in_expr(eb, out); }
            }
            ExprKind::Call { callee, args } => {
                Self::collect_addr_taken_in_expr(callee, out);
                for a in args { Self::collect_addr_taken_in_expr(a, out); }
            }
            _ => {}
        }
    }
}
#[cfg(test)]
mod real_verify_wasm {
    use super::*;
    #[test]
    fn wasm_emitter_initializes_clean_state() {
        let emitter = WasmEmitter::new();
        assert!(emitter.errors.is_empty());
        assert!(emitter.out.is_empty());
    }
}


