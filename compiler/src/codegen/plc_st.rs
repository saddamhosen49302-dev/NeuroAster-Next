//! IEC 61131-3 Structured Text generation for PLCs.
#![allow(missing_docs)]

use crate::ast::{Pattern, BinOp, Block, Expr, ExprKind, File, FnSig, HwCounterKind, HwEdgeTrigKind, HwLatchKind, HwModule, HwPortDir, HwStmt, HwTimerKind, ItemKind, Lit, Stmt, StmtKind, Ty, TyKind, UnOp};
use crate::diagnostics::Diagnostic;
use crate::lexer::Span;
use std::fmt::Write;

pub fn emit_plc_st(file: &File) -> Result<String, Vec<Diagnostic>> {
    let mut e = PlcEmitter::new();
    e.emit_file(file);
    if e.errors.is_empty() { Ok(e.out) } else { Err(e.errors) }
}

#[derive(Clone, Copy)]
enum PouKind { Program, Function, FunctionBlock }

struct PlcEmitter { out: String, errors: Vec<Diagnostic>, emitted: usize, result_target: String, fn_returns: std::collections::HashMap<String, Ty>, var_types: std::collections::HashMap<String, String>, fb_names: std::collections::HashSet<String>, fb_params: std::collections::HashMap<String, Vec<String>>, payload_enums: std::collections::HashMap<String, Vec<String>>, closures: std::collections::HashMap<String, (Vec<(String, Ty)>, Box<Expr>)> }

impl PlcEmitter {
fn new() -> Self {
Self { out: String::new(), errors: Vec::new(), emitted: 0, result_target: String::from("_result"), fn_returns: std::collections::HashMap::new(), var_types: std::collections::HashMap::new(), fb_names: std::collections::HashSet::new(), fb_params: std::collections::HashMap::new(), payload_enums: std::collections::HashMap::new(), closures: std::collections::HashMap::new(), }
}

    // Recursively collect all Let bindings (top-level + nested in if/while/for)
    fn collect_lets(block: &Block) -> Vec<(String, Option<Ty>, Option<Expr>)> {
        let mut out = Vec::new();
        Self::collect_lets_into(block, &mut out);
        out
    }

    fn collect_lets_into(block: &Block, out: &mut Vec<(String, Option<Ty>, Option<Expr>)>) {
        for stmt in &block.stmts {
            match &stmt.kind {
                StmtKind::Let { name, ty, init, .. } => {
                    if let Some(init_e) = init {
                        if matches!(&init_e.kind, ExprKind::Closure { .. }) {
                            continue;
                        }
                    }
                    out.push((name.clone(), ty.clone(), init.clone()));
                }
                StmtKind::While { body, .. } => Self::collect_lets_into(body, out),
                StmtKind::ForRange { body, .. } => Self::collect_lets_into(body, out),
                StmtKind::Expr(e) => Self::collect_from_expr(e, out),
                _ => {}
            }
        }
    }

    fn collect_from_expr(e: &Expr, out: &mut Vec<(String, Option<Ty>, Option<Expr>)>) {
        match &e.kind {
            ExprKind::If { then_block, else_branch, .. } => {
                Self::collect_lets_into(then_block, out);
                if let Some(eb) = else_branch {
                    Self::collect_from_expr(eb, out);
                }
            }
            ExprKind::Block(b) => Self::collect_lets_into(b, out),
            _ => {}
        }
    }

    // C-ABI calls with no PLC equivalent (malloc, print_*) â€” skip emission
    fn is_st_skippable_call(e: &Expr) -> bool {
        if let ExprKind::Call { callee, .. } = &e.kind {
            if let ExprKind::Path(segs) = &callee.kind {
                if segs.len() == 1 {
                    let n = segs[0].as_str();
                    return matches!(n,
                        "malloc" | "calloc" | "realloc" | "free" |
                        "print_int" | "print_float" | "print_str" |
                        "print_bool" | "print_char" | "print" | "println" |
                        "strcmp" | "memcpy" | "memset"
                    );
                }
            }
        }
        false
    }

    // Emit assignment, expanding Array literal RHS to per-element assigns
    // (MATIEC rejects "[a, b, c]" as an expression; only in VAR init is it valid)
    fn emit_assign_value(&mut self, target: &str, value: &Expr, pad: &str) {
        let base = target.split('[').next().unwrap_or(target).trim();
        let tgt_ty = self.var_types.get(base).cloned().unwrap_or_default();
        let val_ty = self.elem_ty(&tgt_ty);
        if let ExprKind::Array(items) = &value.kind {
            for (idx, item) in items.iter().enumerate() {
                write!(self.out, "{}{}[{}] := ", pad, target, idx).ok();
                self.emit_expr_typed(item, &val_ty);
                writeln!(self.out, ";").ok();
            }
        } else {
            write!(self.out, "{}{} := ", pad, target).ok();
            self.emit_expr_typed(value, &val_ty);
            writeln!(self.out, ";").ok();
        }
    }

    fn classify(sig: &FnSig) -> PouKind {
        // 1. Explicit attribute wins
        if let Some(k) = &sig.pou_kind {
            return match k.as_str() {
                "function_block" => PouKind::FunctionBlock,
                "function" => PouKind::Function,
                _ => PouKind::Program,
            };
        }
        // 2. Legacy prefix (backward compat)
        if sig.name.starts_with("__fb_") { return PouKind::FunctionBlock; }
        if sig.name.starts_with("__fn_") { return PouKind::Function; }
        if sig.name.starts_with("__prog_") { return PouKind::Program; }
        // 3. Heuristic: main* â†’ PROGRAM; others with return â†’ FUNCTION
        if sig.name == "main" || sig.name.starts_with("main_") { return PouKind::Program; }
        if sig.ret.is_some() { return PouKind::Function; }
        PouKind::FunctionBlock
    }

    fn error(&mut self, msg: impl Into<String>, span: Span) {
        self.errors.push(Diagnostic::error(msg, span));
    }

    fn emit_file(&mut self, file: &File) {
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
            writeln!(self.out, "(* NeuroAster Neuromorphic SNN LIF & Neural MAC Core (IEC 61131-3) *)").ok();
            writeln!(self.out, "FUNCTION_BLOCK aster_snn_lif").ok();
            writeln!(self.out, "VAR_INPUT current_in : INT; thresh : INT := 256; END_VAR").ok();
            writeln!(self.out, "VAR_OUTPUT spike_out : BOOL; v_mem : INT; END_VAR").ok();
            writeln!(self.out, "IF (v_mem / 2) + current_in >= thresh THEN").ok();
            writeln!(self.out, "    spike_out := TRUE; v_mem := 0;").ok();
            writeln!(self.out, "ELSE").ok();
            writeln!(self.out, "    spike_out := FALSE; v_mem := (v_mem / 2) + current_in;").ok();
            writeln!(self.out, "END_IF;").ok();
            writeln!(self.out, "END_FUNCTION_BLOCK").ok();
            writeln!(self.out, "FUNCTION aster_nn_mac : DINT VAR_INPUT acc : DINT; w : INT; x : INT; END_VAR aster_nn_mac := acc + INT_TO_DINT(w) * INT_TO_DINT(x); END_FUNCTION").ok();
        }

        // Collect fn return types for inference (let x = f() without annotation)
        for item in &file.items {
            if let ItemKind::Fn(sig) = &item.kind {
                if let Some(ret) = &sig.ret {
                    self.fn_returns.insert(sig.name.clone(), ret.clone());
                }
            }
            if let ItemKind::Impl(ib) = &item.kind {
                for m in &ib.methods {
                    if let Some(ret) = &m.ret {
                        self.fn_returns.insert(format!("{}_{}", ib.type_name, m.name), ret.clone());
                    }
                }
            }
            if let ItemKind::ExternBlock(eb) = &item.kind {
                for f in &eb.fns {
                    if let Some(ret) = &f.ret {
                        self.fn_returns.insert(f.name.clone(), ret.clone());
                    }
                }

        // Collect FUNCTION_BLOCK names + their param names
        for item in &file.items {
            if let ItemKind::Fn(sig) = &item.kind {
                let is_fb = sig.pou_kind.as_deref() == Some("function_block")
                    || (!sig.name.starts_with("main") && sig.ret.is_none() && sig.pou_kind.is_none());
                if is_fb {
                    self.fb_names.insert(sig.name.clone());
                    let pnames: Vec<String> = sig.params.iter().map(|(n, _)| n.clone()).collect();
                    self.fb_params.insert(sig.name.clone(), pnames);
                }
            }
        }

            }
        }

        writeln!(self.out, "(* Generated by asterc (NeuroAster) *)").ok();
        writeln!(self.out).ok();

        // static mut -> VAR_GLOBAL
        let mut global_specs: Vec<(String, Ty, Option<Expr>, Option<String>)> = Vec::new();
        for item in &file.items {
            if let ItemKind::StaticMut { name, ty, init, reg_addr, plc_io } = &item.kind {
                if reg_addr.is_none() {
                    global_specs.push((name.clone(), ty.clone(), init.clone(), plc_io.clone()));
                }
            }
        }
        // Type declarations (unit enums) before modules
        for item in &file.items {
            if let ItemKind::Enum(ed) = &item.kind {
                let has_payload = ed.variants.iter().any(|v| !v.payload.is_empty());
                if has_payload {
                    let variants: Vec<String> = ed.variants.iter().map(|v| v.name.clone()).collect();
                    self.payload_enums.insert(ed.name.clone(), variants);
                    writeln!(self.out, "TYPE {} : STRUCT", ed.name).ok();
                    writeln!(self.out, "    tag : DINT;").ok();
                    writeln!(self.out, "    payload : DINT;").ok();
                    writeln!(self.out, "END_STRUCT; END_TYPE").ok();
                    writeln!(self.out).ok();
                    continue;
                }
                let variants: Vec<String> = ed.variants.iter().map(|v| v.name.clone()).collect();
                writeln!(self.out, "TYPE {} : ({}); END_TYPE", ed.name, variants.join(", ")).ok();
                writeln!(self.out).ok();
            }
        }
        // Type declarations: structs
        for item in &file.items {
            if let ItemKind::Struct(sd) = &item.kind {
                writeln!(self.out, "TYPE {} : STRUCT", sd.name).ok();
                for f in &sd.fields {
                    let st_ty = match &f.ty.kind {
                        TyKind::Path(segs) if segs.len() == 1 => match segs[0].as_str() {
                            "int" => "DWORD",
                            "bool" => "BOOL",
                            "char" => "BYTE",
                            "float" => "REAL",
                            "string" => "STRING",
                            _ => "DWORD",
                        },
                        _ => "DWORD",
                    };
                    writeln!(self.out, "    {} : {};", f.name, st_ty).ok();
                }
                writeln!(self.out, "END_STRUCT END_TYPE").ok();
                writeln!(self.out).ok();
            }
        }
        for item in &file.items {
            if let ItemKind::Hw(m) = &item.kind {
                self.emit_module(m);
                self.emitted += 1;
            }
        }
        // Two-pass: emit FUNCTION/FB first, then PROGRAM (IEC order)
        let mut fn_list: Vec<(FnSig, PouKind)> = Vec::new();
        for item in &file.items {
            if let ItemKind::Fn(sig) = &item.kind {
                let k = Self::classify(sig);
                fn_list.push((sig.clone(), k));
            } else if let ItemKind::Impl(ib) = &item.kind {
                for m in &ib.methods {
                    let mut renamed = m.clone();
                    renamed.name = format!("{}_{}", ib.type_name, m.name);
                    fn_list.push((renamed, PouKind::Function));
                }
            }
        }
        // Pass 1: FUNCTION / FUNCTION_BLOCK (no globals)
        for (sig, kind) in &fn_list {
            if !matches!(kind, PouKind::Program) {
                self.emit_pou(sig, &[], *kind);
                self.emitted += 1;
            }
        }
        // Pass 2: PROGRAM (first one gets globals)
        let mut globals_emitted = false;
        for (sig, kind) in &fn_list {
            if matches!(kind, PouKind::Program) {
                let g: &[(String, Ty, Option<Expr>, Option<String>)] = if !globals_emitted { globals_emitted = true; &global_specs } else { &[] };
                self.emit_pou(sig, g, *kind);
                self.emitted += 1;
            }
        }
        if self.emitted == 0 { writeln!(self.out, "(* no hardware modules found *)").ok(); }
    }

    fn ty_to_st(&self, bits: &Option<(u32, u32)>) -> &'static str {
        match bits {
            None => "BOOL",
            Some((31, 0)) => "DWORD",
            Some((15, 0)) => "WORD",
            Some((7, 0)) => "BYTE",
            _ => "BOOL",
        }
    }


    // ---- AST fn -> PROGRAM translation ----

    fn ast_ty_to_st(&self, ty: &Ty) -> String {
        match &ty.kind {
            TyKind::Path(segs) if segs.len() == 1 => match segs[0].as_str() {
                "int" => "DINT".to_string(),
                "bool" => "BOOL".to_string(),
                "char" => "BYTE".to_string(),
                "float" => "REAL".to_string(),
                "f32" => "REAL".to_string(),
                "f64" => "LREAL".to_string(),
                "string" => "STRING".to_string(),
                _ => "DINT".to_string(),
            },
            // Pointer types â€” PLC has no pointers; map to fixed ARRAY
            TyKind::Array(inner, Some(_)) => format!("ARRAY[0..1023] OF {}", self.ast_ty_to_st(inner)),
            TyKind::Array(inner, None) => format!("ARRAY[0..1023] OF {}", self.ast_ty_to_st(inner)),
            TyKind::Ptr(inner) => format!("ARRAY[0..1023] OF {}", self.ast_ty_to_st(inner)),
            TyKind::ConstPtr(inner) => format!("ARRAY[0..1023] OF {}", self.ast_ty_to_st(inner)),
            _ => "DINT".to_string(),
        }
    }

    fn is_real_ty(&self, ty: &str) -> bool {
        matches!(ty, "REAL" | "LREAL")
    }

    fn elem_ty(&self, ty: &str) -> String {
        if let Some(pos) = ty.find(" OF ") { ty[pos + 4..].to_string() } else { ty.to_string() }
    }

    fn emit_expr_typed(&mut self, e: &Expr, expected_ty: &str) {
        if self.is_real_ty(expected_ty) {
            match &e.kind {
                ExprKind::Lit(Lit::Int(s)) => {
                    self.out.push_str(s);
                    if !s.contains('.') { self.out.push_str(".0"); }
                    return;
                }
                ExprKind::Unary { op: UnOp::Neg, expr: inner } => {
                    if let ExprKind::Lit(Lit::Int(s)) = &inner.kind {
                        self.out.push('-');
                        self.out.push_str(s);
                        if !s.contains('.') { self.out.push_str(".0"); }
                        return;
                    }
                }
                _ => {}
            }
        }
        self.emit_expr(e);
    }

    fn expr_to_string_typed(&mut self, e: &Expr, expected_ty: &str) -> String {
        let saved = std::mem::take(&mut self.out);
        self.emit_expr_typed(e, expected_ty);
        std::mem::replace(&mut self.out, saved)
    }


    fn expr_to_string(&mut self, e: &Expr) -> String {
        let saved = std::mem::take(&mut self.out);
        self.emit_expr(e);
        std::mem::replace(&mut self.out, saved)
    }

    fn emit_pou(&mut self, sig: &FnSig, globals: &[(String, Ty, Option<Expr>, Option<String>)], kind: PouKind) {
        let clean_name: String = sig.name
            .trim_start_matches("__fn_")
            .trim_start_matches("__fb_")
            .trim_start_matches("__prog_")
            .to_string();
        self.result_target = match kind {
            PouKind::Function => clean_name.clone(),
            _ => "_result".to_string(),
        };
        let header = match kind {
            PouKind::Program => format!("PROGRAM {}", clean_name),
            PouKind::Function => {
                let rt = sig.ret.as_ref().map(|t| self.ast_ty_to_st(t)).unwrap_or_else(|| "DINT".to_string());
                format!("FUNCTION {} : {}", clean_name, rt)
            }
            PouKind::FunctionBlock => format!("FUNCTION_BLOCK {}", clean_name),
        };
        writeln!(self.out, "{}", header).ok();

        if !sig.params.is_empty() {
            writeln!(self.out, "VAR_INPUT").ok();
            for (pname, pty) in &sig.params {
                writeln!(self.out, "    {} : {};", pname, self.ast_ty_to_st(pty)).ok();
                let inner_ty = match &pty.kind { TyKind::Ref { inner, .. } => inner.as_ref(), _ => pty };
                if let TyKind::Path(segs) = &inner_ty.kind {
                    if segs.len() == 1 {
                        self.var_types.insert(pname.clone(), segs[0].clone());
                    }
                }
            }
            writeln!(self.out, "END_VAR").ok();
        }

        if !matches!(kind, PouKind::Function) {
            if let Some(ret_ty) = &sig.ret {
                writeln!(self.out, "VAR_OUTPUT").ok();
                writeln!(self.out, "    _result : {};", self.ast_ty_to_st(ret_ty)).ok();
                writeln!(self.out, "END_VAR").ok();
            }
        }

        let all_lets = Self::collect_lets(&sig.body);
        let mut hoisted: Vec<(String, String, Option<String>)> = Vec::new();
        let mut seen_names: std::collections::HashSet<String> = std::collections::HashSet::new();
        for (name, ty, init) in &all_lets {
            if !seen_names.insert(name.clone()) { continue; }
            if let Some(t) = ty {
                let inner_ty = match &t.kind { TyKind::Ref { inner, .. } => inner.as_ref(), _ => t };
                if let TyKind::Path(segs) = &inner_ty.kind {
                    if segs.len() == 1 {
                        self.var_types.insert(name.clone(), segs[0].clone());
                    }
                }
            } else if let Some(init_e) = init {
                if let ExprKind::StructLit { name: sname, .. } = &init_e.kind {
                    self.var_types.insert(name.clone(), sname.clone());
                }
            }
            let st_ty = match ty {
                Some(t) => self.ast_ty_to_st(t),
                None => {
                    // Infer from init expr: literal, call, or default
                    let mut inferred = "DINT".to_string();
                    if let Some(init_expr) = init {
                        match &init_expr.kind {
                            ExprKind::Lit(Lit::Float(_)) => { inferred = "REAL".to_string(); }
                            ExprKind::Lit(Lit::Str(_)) => { inferred = "STRING".to_string(); }
                            ExprKind::Lit(Lit::Bool(_)) => { inferred = "BOOL".to_string(); }
                            ExprKind::Lit(Lit::Char(_)) => { inferred = "BYTE".to_string(); }
                            ExprKind::Unary { op: UnOp::Neg, expr: inner } if matches!(inner.kind, ExprKind::Lit(Lit::Float(_))) => { inferred = "REAL".to_string(); }
                            ExprKind::Call { callee, .. } => {
                                if let ExprKind::Path(segs) = &callee.kind {
                                    if segs.len() == 1 {
                                        let ret_ty_clone = self.fn_returns.get(&segs[0]).cloned();
                                        if let Some(ret_ty) = ret_ty_clone {
                                            inferred = self.ast_ty_to_st(&ret_ty);
                                        }
                                    }
                                }
                            }
                            ExprKind::Index { object, .. } => {
                                // Infer from array/pointer base type
                                if let ExprKind::Path(segs) = &object.kind {
                                    if segs.len() == 1 {
                                        let base_name = segs[0].as_str();
                                        for (pname, pty) in &sig.params {
                                            if pname == base_name {
                                                let inner_ty = match &pty.kind {
                                                    TyKind::Ptr(inner) => Some(inner.as_ref().clone()),
                                                    TyKind::ConstPtr(inner) => Some(inner.as_ref().clone()),
                                                    TyKind::Array(inner, _) => Some(inner.as_ref().clone()),
                                                    _ => None,
                                                };
                                                if let Some(t) = inner_ty {
                                                    inferred = self.ast_ty_to_st(&t);
                                                }
                                                break;
                                            }
                                        }
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                    inferred
                }
            };
            let keep_init = match init {
                Some(e) if matches!(e.kind, ExprKind::Lit(_)) => Some(self.expr_to_string_typed(e, &st_ty)),
                _ => None,
            };
            hoisted.push((name.clone(), st_ty, keep_init));
        }
        // Populate var_types for downstream typed emission
        self.var_types.clear();
        for (pname, pty) in &sig.params {
            self.var_types.insert(pname.clone(), self.ast_ty_to_st(pty));
        }
        for (gname, gty, _, _) in globals {
            self.var_types.insert(gname.clone(), self.ast_ty_to_st(gty));
        }
        for (hname, hty, _) in &hoisted {
            self.var_types.insert(hname.clone(), hty.clone());
        }
        if !globals.is_empty() || !hoisted.is_empty() {
            writeln!(self.out, "VAR").ok();
            if matches!(kind, PouKind::Program) { writeln!(self.out, "    stmt_temp : DINT;").ok(); }
            for (name, ty, init, plc_io) in globals {
                let st_ty = self.ast_ty_to_st(ty);
                let at = match plc_io {
                    Some(io) => format!(" AT {}", self.io_addr_to_iec(io)),
                    None => String::new(),
                };
                match init {
                    Some(e) => {
                        let init_str = self.expr_to_string(e);
                        writeln!(self.out, "    {}{} : {} := {};", name, at, st_ty, init_str).ok();
                    }
                    None => {
                        writeln!(self.out, "    {}{} : {};", name, at, st_ty).ok();
                    }
                }
            }
            for (name, ty, init) in &hoisted {
                match init {
                    Some(v) => writeln!(self.out, "    {} : {} := {};", name, ty, v).ok(),
                    None => writeln!(self.out, "    {} : {};", name, ty).ok(),
                };
            }
            writeln!(self.out, "END_VAR").ok();
        }

        writeln!(self.out).ok();

        for stmt in &sig.body.stmts {
            if let StmtKind::Let { name, init: Some(e), .. } = &stmt.kind {
                if let ExprKind::Closure { params, body, .. } = &e.kind {
                    self.closures.insert(name.clone(), (params.clone(), body.clone()));
                    continue;
                }
                if Self::is_st_skippable_call(e) { continue; }
                if let ExprKind::Try { inner } = &e.kind {
                    let tmp = format!("__try_{}_{}", name, stmt.span.start);
                    let res_ty = self.payload_enums.keys().next().cloned().unwrap_or_else(|| "DINT".to_string());
                    writeln!(self.out, "    {} : {};", tmp, res_ty).ok();
                    self.var_types.insert(tmp.clone(), res_ty);
                    writeln!(self.out, "    {} := ", tmp).ok();
                    let last_nl = self.out.rfind('\n').unwrap_or(0);
                    self.out.truncate(last_nl + 5);
                    self.emit_expr(inner);
                    writeln!(self.out, ";").ok();
                    writeln!(self.out, "    IF {}.tag = 1 THEN", tmp).ok();
                    writeln!(self.out, "        {} := {};", self.result_target, tmp).ok();
                    writeln!(self.out, "        RETURN;").ok();
                    writeln!(self.out, "    END_IF;").ok();
                    writeln!(self.out, "    {} := {}.payload;", name, tmp).ok();
                    continue;
                }
                let is_literal = matches!(e.kind,
                    ExprKind::Lit(_) |
                    ExprKind::Unary { op: UnOp::Neg, .. } |
                    ExprKind::Unary { op: UnOp::Not, .. }
                );
                if !is_literal {
                    self.emit_assign_value(name, e, "    ");
                }
                continue;
            }
            if let StmtKind::Let { .. } = &stmt.kind { continue; }
            self.emit_ast_stmt(stmt, 1);
        }

        if let Some(tail) = &sig.body.tail {
            match &tail.kind {
                ExprKind::Match { scrutinee, arms } => {
                    let target = if sig.ret.is_some() { Some(self.result_target.clone()) } else { None };
                    self.emit_match_as_case(scrutinee.as_ref(), arms, "    ", target.as_deref());
                }
                ExprKind::If { cond, then_block, else_branch } => {
                    self.emit_if_as_stmt(cond.as_ref(), then_block, else_branch, 1);
                }
                _ => {
                    if sig.ret.is_some() {
                        write!(self.out, "    {} := ", self.result_target).ok();
                    } else {
                        write!(self.out, "    ").ok();
                    }
                    self.emit_expr(tail);
                    writeln!(self.out, ";").ok();
                }
            }
        }

        let footer = match kind {
            PouKind::Program => "END_PROGRAM",
            PouKind::Function => "END_FUNCTION",
            PouKind::FunctionBlock => "END_FUNCTION_BLOCK",
        };
        writeln!(self.out, "{}", footer).ok();
        writeln!(self.out).ok();
    }

    fn io_addr_to_iec(&self, io: &str) -> String {
    // Transform user-friendly PLC address to MATIEC-expected format:
    //   %I0.0  â†’ %IX0.0   (bit input, X for bit)
    //   %Q0.0  â†’ %QX0.0   (bit output)
    //   %MW0   â†’ %MD0     (double word for 32-bit int)
    //   %M0.0  â†’ %MX0.0   (bit memory)
    //   %MB0   â†’ %MB0     (byte, unchanged)
    //   %MD0   â†’ %MD0     (double word, unchanged)
    if !io.starts_with('%') { return io.to_string(); }
    let rest = &io[1..];
    let mut chars = rest.chars();
    match chars.next() {
        Some('I') | Some('Q') => {
            // Bit addressing: %I/Q + digit + '.' + digit â†’ %IX/QX...
            if io.contains('.') {
                format!("%{}X{}", rest.chars().next().unwrap(), &rest[1..])
            } else {
                io.to_string()
            }
        }
        Some('M') => {
            let after_m = &rest[1..];
            let mut mchars = after_m.chars();
            match mchars.next() {
                Some('W') => format!("%MD{}", &after_m[1..]),   // %MW â†’ %MD
                Some('D') | Some('B') => io.to_string(),        // keep as-is
                Some(c) if c.is_ascii_digit() => {
                    // %M0.0 â†’ %MX0.0 (bit memory)
                    if after_m.contains('.') {
                        format!("%MX{}", after_m)
                    } else {
                        io.to_string()
                    }
                }
                _ => io.to_string(),
            }
        }
        _ => io.to_string(),
    }
}
fn pattern_to_st(&mut self, pat: &Pattern) -> String {
        match pat {
            Pattern::Wildcard => "_".to_string(),
            Pattern::Lit(Lit::Int(s)) => s.clone(),
            Pattern::Lit(Lit::Bool(b)) => if *b { "TRUE".to_string() } else { "FALSE".to_string() },
            Pattern::Lit(Lit::Char(c)) => format!("{}", *c as u8),
            Pattern::Lit(Lit::Str(s)) => format!("'{}'", s),
            Pattern::Bind(name) => name.clone(),
            Pattern::EnumVariant { enum_name, variant_name, .. } => format!("{}#{}", enum_name, variant_name),
            _ => "_".to_string(),
        }
    }

    fn emit_if_as_stmt(&mut self, cond: &Expr, then_block: &Block, else_branch: &Option<Box<Expr>>, indent: usize) {
        let pad = "    ".repeat(indent);
        let inner_pad = "    ".repeat(indent + 1);
        write!(self.out, "{}IF ", pad).ok();
        self.emit_expr(cond);
        writeln!(self.out, " THEN").ok();
        for s in &then_block.stmts { self.emit_ast_stmt(s, indent + 1); }
        if let Some(tail) = &then_block.tail {
            write!(self.out, "{}", inner_pad).ok();
            self.emit_expr(tail);
            writeln!(self.out, ";").ok();
        }
        if let Some(eb) = else_branch {
            writeln!(self.out, "{}ELSE", pad).ok();
            match &eb.kind {
                ExprKind::Block(b) => {
                    for s in &b.stmts { self.emit_ast_stmt(s, indent + 1); }
                    if let Some(tail) = &b.tail {
                        write!(self.out, "{}", inner_pad).ok();
                        self.emit_expr(tail);
                        writeln!(self.out, ";").ok();
                    }
                }
                ExprKind::If { cond: c2, then_block: t2, else_branch: e2 } => {
                    self.emit_if_as_stmt(c2.as_ref(), t2, e2, indent + 1);
                }
                _ => {
                    write!(self.out, "{}", inner_pad).ok();
                    self.emit_expr(eb);
                    writeln!(self.out, ";").ok();
                }
            }
        }
        writeln!(self.out, "{}END_IF;", pad).ok();
    }

    fn emit_match_as_case(&mut self, scrutinee: &Expr, arms: &[crate::ast::MatchArm], pad: &str, target: Option<&str>) {
        write!(self.out, "{}CASE ", pad).ok();
        self.emit_expr(scrutinee);
        writeln!(self.out, " OF").ok();
        let mut wildcard: Option<&crate::ast::MatchArm> = None;
        for arm in arms {
            let pat_str = self.pattern_to_st(&arm.pattern);
            if pat_str.trim() == "_" {
                wildcard = Some(arm);
                continue;
            }
            write!(self.out, "{}    ", pad).ok();
            let pat_str2 = self.pattern_to_st(&arm.pattern);
            self.out.push_str(&pat_str2);
            writeln!(self.out, ":").ok();
            let inner_pad = format!("{}    ", pad);
            self.emit_arm_body(&arm.body, &inner_pad, target);
        }
        if let Some(arm) = wildcard {
            writeln!(self.out, "{}ELSE", pad).ok();
            let inner_pad = format!("{}    ", pad);
            self.emit_arm_body(&arm.body, &inner_pad, target);
        }
        writeln!(self.out, "{}END_CASE;", pad).ok();
    }

    fn emit_arm_body(&mut self, body: &Expr, pad: &str, target: Option<&str>) {
        match &body.kind {
            ExprKind::Block(b) => {
                let ind = pad.len() / 4;
                for s in &b.stmts { self.emit_ast_stmt(s, ind); }
                if let Some(tail) = &b.tail {
                    match target {
                        Some(t) => write!(self.out, "{}{} := ", pad, t).ok(),
                        None => write!(self.out, "{}", pad).ok(),
                    };
                    self.emit_expr(tail);
                    writeln!(self.out, ";").ok();
                }
            }
            _ => {
                match target {
                    Some(t) => write!(self.out, "{}{} := ", pad, t).ok(),
                    None => write!(self.out, "{}", pad).ok(),
                };
                self.emit_expr(body);
                writeln!(self.out, ";").ok();
            }
        }
    }
    fn emit_ast_stmt(&mut self, stmt: &Stmt, indent: usize) {
        let pad = "    ".repeat(indent);
        match &stmt.kind {
            StmtKind::Let { name, init: Some(e), .. } => {
                if let ExprKind::Closure { params, body, .. } = &e.kind {
                    self.closures.insert(name.clone(), (params.clone(), body.clone()));
                    return;
                }
                if Self::is_st_skippable_call(e) { return; }
                self.emit_assign_value(name, e, &pad);
            }
            StmtKind::Let { .. } => {}
            StmtKind::Assign { target, value } => {
                let tgt = self.expr_to_string(target);
                self.emit_assign_value(&tgt, value, &pad);
            }
            StmtKind::Expr(e) => {
                match &e.kind {
                    ExprKind::If { cond, then_block, else_branch } => {
                        self.emit_if_as_stmt(cond.as_ref(), then_block, else_branch, indent);
                    }
                    ExprKind::Match { scrutinee, arms } => {
                        self.emit_match_as_case(scrutinee.as_ref(), arms, &pad, None);
                    }
                    ExprKind::Block(b) => {
                        for s in &b.stmts { self.emit_ast_stmt(s, indent); }
                        if let Some(tail) = &b.tail {
                            write!(self.out, "{}", pad).ok();
                            self.emit_expr(tail);
                            writeln!(self.out, ";").ok();
                        }
                    }
                    _ => {
                        if Self::is_st_skippable_call(e) { return; }
                        if matches!(e.kind, ExprKind::Call { .. }) {
                            write!(self.out, "{}stmt_temp := ", pad).ok();
                        } else {
                            write!(self.out, "{}", pad).ok();
                        }
                        self.emit_expr(e);
                        writeln!(self.out, ";").ok();
                    }
                }
            }
            StmtKind::Return(Some(e)) => {
                write!(self.out, "{}{} := ", pad, self.result_target).ok();
                self.emit_expr(e);
                writeln!(self.out, ";").ok();
                writeln!(self.out, "{}RETURN;", pad).ok();
            }
            StmtKind::Return(None) => {}
            StmtKind::Break(_) => { writeln!(self.out, "{}EXIT;", pad).ok(); }
            StmtKind::Continue => {
                self.error("CONTINUE not expressible in IEC 61131-3 ST", stmt.span);
            }
            StmtKind::While { cond, body } => {
                write!(self.out, "{}WHILE ", pad).ok();
                self.emit_expr(cond);
                writeln!(self.out, " DO").ok();
                for s in &body.stmts { self.emit_ast_stmt(s, indent + 1); }
                writeln!(self.out, "{}END_WHILE;", pad).ok();
            }
            StmtKind::ForRange { name, start, end, body } => {
                write!(self.out, "{}FOR {} := ", pad, name).ok();
                self.emit_expr(start);
                self.out.push_str(" TO ");
                self.emit_expr(end);
                writeln!(self.out, " DO").ok();
                for s in &body.stmts { self.emit_ast_stmt(s, indent + 1); }
                writeln!(self.out, "{}END_FOR;", pad).ok();
            }
        }
    }

    fn emit_module(&mut self, m: &HwModule) {
        let kind = PouKind::Program;
        writeln!(self.out, "PROGRAM {}", m.name).ok();
        let inputs: Vec<_> = m.ports.iter().filter(|p| matches!(p.dir, HwPortDir::Input)).collect();
        if !inputs.is_empty() {
            writeln!(self.out, "VAR_INPUT").ok();
            for p in &inputs {
                writeln!(self.out, "    {} : {};", p.name, self.ty_to_st(&p.bits)).ok();
            }
            writeln!(self.out, "END_VAR").ok();
        }
        let outputs: Vec<_> = m.ports.iter().filter(|p| matches!(p.dir, HwPortDir::Output)).collect();
        if !outputs.is_empty() {
            writeln!(self.out, "VAR_OUTPUT").ok();
            for p in &outputs {
                writeln!(self.out, "    {} : {};", p.name, self.ty_to_st(&p.bits)).ok();
            }
            writeln!(self.out, "END_VAR").ok();
        }
        writeln!(self.out).ok();
        let block_decls: Vec<(String, &str)> = m.body.iter().filter_map(|s| match s {
            HwStmt::Timer { kind, name, .. } => {
                Some((name.clone(), match kind { HwTimerKind::Ton => "TON", HwTimerKind::Tof => "TOF" }))
            }
            HwStmt::Counter { kind, name, .. } => {
                Some((name.clone(), match kind { HwCounterKind::Ctu => "CTU", HwCounterKind::Ctd => "CTD" }))
            }
            HwStmt::EdgeTrig { kind, name, .. } => {
                Some((name.clone(), match kind { HwEdgeTrigKind::RTrig => "R_TRIG", HwEdgeTrigKind::FTrig => "F_TRIG" }))
            }
            HwStmt::Latch { kind, name, .. } => {
                Some((name.clone(), match kind { HwLatchKind::Sr => "SR", HwLatchKind::Rs => "RS" }))
            }
            HwStmt::Pid { name, .. } => Some((name.clone(), "PID")),
            _ => None,
        }).collect();
        if !block_decls.is_empty() {
            writeln!(self.out, "VAR").ok();
            for (name, ty) in &block_decls {
                writeln!(self.out, "    {} : {};", name, ty).ok();
            }
            writeln!(self.out, "END_VAR").ok();
            writeln!(self.out).ok();
        }
        for stmt in &m.body { self.emit_stmt(stmt, 0); }
        let footer = match kind {
            PouKind::Program => "END_PROGRAM",
            PouKind::Function => "END_FUNCTION",
            PouKind::FunctionBlock => "END_FUNCTION_BLOCK",
        };
        writeln!(self.out, "{}", footer).ok();
        writeln!(self.out).ok();
    }

    fn emit_stmt(&mut self, stmt: &HwStmt, indent: usize) {
        let pad = "    ".repeat(indent);
        match stmt {
            HwStmt::Assign { target, value, .. } => {
                write!(self.out, "{}{} := ", pad, target).ok();
                self.emit_expr(value);
                writeln!(self.out, ";").ok();
            }
            HwStmt::Timer { name, in_expr, pt_expr, .. } => {
                write!(self.out, "{}{}(IN := ", pad, name).ok();
                self.emit_expr(in_expr);
                self.out.push_str(", PT := T#");
                match &pt_expr.kind {
                    ExprKind::Lit(Lit::Int(s)) => self.out.push_str(s),
                    _ => {
                        self.error("timer PT must be integer literal (milliseconds)", pt_expr.span);
                        self.out.push('0');
                    }
                }
                writeln!(self.out, "ms);").ok();
            }
            HwStmt::Counter { kind, name, in_expr, reset_expr, pv_expr, .. } => {
                let (in_param, rst_param) = match kind {
                    HwCounterKind::Ctu => ("CU", "R"),
                    HwCounterKind::Ctd => ("CD", "LD"),
                };
                write!(self.out, "{}{}({} := ", pad, name, in_param).ok();
                self.emit_expr(in_expr);
                write!(self.out, ", {} := ", rst_param).ok();
                self.emit_expr(reset_expr);
                self.out.push_str(", PV := ");
                match &pv_expr.kind {
                    ExprKind::Lit(Lit::Int(s)) => self.out.push_str(s),
                    _ => {
                        self.error("counter PV must be integer literal", pv_expr.span);
                        self.out.push('0');
                    }
                }
                writeln!(self.out, ");").ok();
            }
            HwStmt::EdgeTrig { name, clk_expr, .. } => {
                write!(self.out, "{}{}(CLK := ", pad, name).ok();
                self.emit_expr(clk_expr);
                writeln!(self.out, ");").ok();
            }
            HwStmt::Latch { kind, name, set_expr, reset_expr, .. } => {
                let (set_param, rst_param) = match kind {
                    HwLatchKind::Sr => ("S1", "R"),
                    HwLatchKind::Rs => ("S", "R1"),
                };
                write!(self.out, "{}{}({} := ", pad, name, set_param).ok();
                self.emit_expr(set_expr);
                write!(self.out, ", {} := ", rst_param).ok();
                self.emit_expr(reset_expr);
                writeln!(self.out, ");").ok();
            }
            HwStmt::Pid { name, sp_expr, pv_expr, kp_expr, ki_expr, kd_expr, .. } => {
                write!(self.out, "{}{}(SP := ", pad, name).ok();
                self.emit_expr(sp_expr);
                self.out.push_str(", PV := ");
                self.emit_expr(pv_expr);
                self.out.push_str(", KP := ");
                self.emit_expr(kp_expr);
                self.out.push_str(", KI := ");
                self.emit_expr(ki_expr);
                self.out.push_str(", KD := ");
                self.emit_expr(kd_expr);
                writeln!(self.out, ");").ok();
            }
            HwStmt::Always { body, .. } => {
                for s in body { self.emit_stmt(s, indent); }
            }
            HwStmt::AlwaysReset { body, .. } => {
                for s in body { self.emit_stmt(s, indent); }
            }
            HwStmt::If { cond, then_body, else_body, .. } => {
                write!(self.out, "{}IF ", pad).ok();
                self.emit_expr(cond);
                writeln!(self.out, " THEN").ok();
                for s in then_body { self.emit_stmt(s, indent + 1); }
                if let Some(eb) = else_body {
                    writeln!(self.out, "{}ELSE", pad).ok();
                    for s in eb { self.emit_stmt(s, indent + 1); }
                }
                writeln!(self.out, "{}END_IF;", pad).ok();
            }
            HwStmt::Match { scrutinee, arms, default, .. } => {
                // P5-plcst-match-S2: IEC 61131-3 CASE / END_CASE emission.
                write!(self.out, "{}CASE ", pad).ok();
                self.emit_expr(scrutinee);
                writeln!(self.out, " OF").ok();
                for arm in arms {
                    write!(self.out, "{}", pad).ok();
                    self.emit_expr(&arm.pattern);
                    writeln!(self.out, ":").ok();
                    for s in &arm.body {
                        self.emit_stmt(s, indent + 1);
                    }
                }
                if let Some(db) = default {
                    writeln!(self.out, "{}ELSE", pad).ok();
                    for s in db {
                        self.emit_stmt(s, indent + 1);
                    }
                }
                writeln!(self.out, "{}END_CASE;", pad).ok();
            }
        }
    }

        fn substitute_binding_plc(&self, e: &Expr, name: &str, sub: &Expr) -> Expr {
        match &e.kind {
            ExprKind::Path(segs) if segs.len() == 1 && segs[0] == name => sub.clone(),
            ExprKind::Paren(inner) => Expr::new(ExprKind::Paren(Box::new(self.substitute_binding_plc(inner, name, sub))), e.span),
            ExprKind::Unary { op, expr } => Expr::new(ExprKind::Unary { op: *op, expr: Box::new(self.substitute_binding_plc(expr, name, sub)) }, e.span),
            ExprKind::Binary { op, left, right } => Expr::new(ExprKind::Binary { op: *op, left: Box::new(self.substitute_binding_plc(left, name, sub)), right: Box::new(self.substitute_binding_plc(right, name, sub)) }, e.span),
            ExprKind::Call { callee, args } => Expr::new(ExprKind::Call { callee: Box::new(self.substitute_binding_plc(callee, name, sub)), args: args.iter().map(|a| self.substitute_binding_plc(a, name, sub)).collect() }, e.span),
            _ => e.clone(),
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
                            subst = self.substitute_binding_plc(&subst, pname, arg);
                        }
                        self.out.push('(');
                        self.emit_expr(&subst);
                        self.out.push(')');
                    }
                }
                return;
            }
            ExprKind::Lit(Lit::Int(s)) => self.out.push_str(s),
            ExprKind::Lit(Lit::Bool(b)) => self.out.push_str(if *b { "TRUE" } else { "FALSE" }),
            ExprKind::Path(segs) if segs.len() == 1 => self.out.push_str(&segs[0]),
            ExprKind::Field { object, name } => {
                self.emit_expr(object);
                self.out.push('.');
                let up = match name.as_str() {
                    "q" | "et" | "pt" | "in" | "cv" | "clk" | "cu" | "cd" | "r" | "ld" | "pv" | "out" | "s" | "s1" | "r1" | "sp" | "kp" | "ki" | "kd" => name.to_uppercase(),
                    _ => name.clone(),
                };
                self.out.push_str(&up);
            }
            ExprKind::Paren(inner) => {
                self.out.push('(');
                self.emit_expr(inner);
                self.out.push(')');
            }

            ExprKind::Binary { op, left, right } => {
                let op_str = match op {
                    BinOp::BitAnd | BinOp::And => "AND",
                    BinOp::BitOr | BinOp::Or => "OR",
                    BinOp::BitXor => "XOR",
                    BinOp::Add => "+", BinOp::Sub => "-",
                    BinOp::Mul => "*", BinOp::Div => "/",
                    BinOp::Eq => "=", BinOp::Ne => "<>",
                    BinOp::Lt => "<", BinOp::Le => "<=",
                    BinOp::Gt => ">", BinOp::Ge => ">=",
                    BinOp::Shl => "SHL", BinOp::Shr => "SHR", BinOp::Rem => "MOD",
                };
                self.out.push('(');
                self.emit_expr(left);
                self.out.push(' ');
                self.out.push_str(op_str);
                self.out.push(' ');
                self.emit_expr(right);
                self.out.push(')');
            }
            ExprKind::Call { callee, args } => {
                if let ExprKind::Path(segs) = &callee.kind {
                    if segs.len() == 1 && segs[0] == "snn_step" && args.len() == 3 {
                        self.out.push_str("aster_snn_lif(");
                        self.emit_expr(&args[0]);
                        self.out.push_str(", ");
                        self.emit_expr(&args[1]);
                        self.out.push_str(", ");
                        self.emit_expr(&args[2]);
                        self.out.push(')');
                        return;
                    }
                    if segs.len() == 1 && segs[0] == "nn_mac" && args.len() == 3 {
                        self.out.push_str("aster_nn_mac(");
                        self.emit_expr(&args[0]);
                        self.out.push_str(", ");
                        self.emit_expr(&args[1]);
                        self.out.push_str(", ");
                        self.emit_expr(&args[2]);
                        self.out.push(')');
                        return;
                    }
                }
                // Track #4: PLC has no strlen() — use IEC 61131-3 LEN()
                if let ExprKind::Path(segs) = &callee.kind {
                    if segs.len() == 1 && segs[0] == "strlen" && args.len() == 1 {
                        self.out.push_str("LEN(");
                        self.emit_expr(&args[0]);
                        self.out.push(')');
                        return;
                    }
                    if segs.len() == 1 && segs[0] == "aster_str_trim" && args.len() == 1 {
                        self.out.push_str("TRIM(");
                        self.emit_expr(&args[0]);
                        self.out.push(')');
                        return;
                    }
                    if segs.len() == 1 && segs[0] == "aster_str_to_uppercase" && args.len() == 1 {
                        self.out.push_str("UPPER(");
                        self.emit_expr(&args[0]);
                        self.out.push(')');
                        return;
                    }
                    if segs.len() == 1 && segs[0] == "aster_str_to_lowercase" && args.len() == 1 {
                        self.out.push_str("LOWER(");
                        self.emit_expr(&args[0]);
                        self.out.push(')');
                        return;
                    }
                    if segs.len() == 1 && segs[0] == "aster_str_replace" && args.len() == 3 {
                        self.out.push_str("REPLACE_ALL(");
                        self.emit_expr(&args[0]);
                        self.out.push_str(", ");
                        self.emit_expr(&args[1]);
                        self.out.push_str(", ");
                        self.emit_expr(&args[2]);
                        self.out.push(')');
                        return;
                    }
                    if segs.len() == 1 && segs[0] == "aster_str_substring" && args.len() == 3 {
                        self.out.push_str("MID(");
                        self.emit_expr(&args[0]);
                        self.out.push_str(", (");
                        self.emit_expr(&args[1]);
                        self.out.push_str(") + 1, (");
                        self.emit_expr(&args[2]);
                        self.out.push_str(") - (");
                        self.emit_expr(&args[1]);
                        self.out.push_str("))");
                        return;
                    }
                    if segs.len() == 1 && segs[0] == "aster_str_char_at" && args.len() == 2 {
                        self.out.push_str("MID(");
                        self.emit_expr(&args[0]);
                        self.out.push_str(", (");
                        self.emit_expr(&args[1]);
                        self.out.push_str(") + 1, 1)");
                        return;
                    }
                    if segs.len() == 1 && segs[0] == "aster_str_repeat" && args.len() == 2 {
                        self.out.push_str("aster_str_repeat(");
                        self.emit_expr(&args[0]);
                        self.out.push_str(", ");
                        self.emit_expr(&args[1]);
                        self.out.push(')');
                        return;
                    }
                    if segs.len() == 1 && (segs[0] == "aster_str_trim_start" || segs[0] == "aster_str_trim_end") && args.len() == 1 {
                        self.out.push_str(&segs[0]);
                        self.out.push('(');
                        self.emit_expr(&args[0]);
                        self.out.push(')');
                        return;
                    }
                    if segs.len() == 1 && (segs[0] == "aster_str_pad_left" || segs[0] == "aster_str_pad_right") && args.len() == 3 {
                        self.out.push_str(&segs[0]);
                        self.out.push('(');
                        self.emit_expr(&args[0]);
                        self.out.push_str(", ");
                        self.emit_expr(&args[1]);
                        self.out.push_str(", ");
                        self.emit_expr(&args[2]);
                        self.out.push(')');
                        return;
                    }
                    if segs.len() == 1 && segs[0] == "aster_str_index_of" && args.len() == 2 {
                        self.out.push_str("(FIND(");
                        self.emit_expr(&args[0]);
                        self.out.push_str(", ");
                        self.emit_expr(&args[1]);
                        self.out.push_str(") - 1)");
                        return;
                    }
                    if segs.len() == 1 && segs[0] == "aster_str_is_empty" && args.len() == 1 {
                        self.out.push_str("(LEN(");
                        self.emit_expr(&args[0]);
                        self.out.push_str(") = 0)");
                        return;
                    }
                    if segs.len() == 1 && segs[0] == "aster_str_contains" && args.len() == 2 {
                        self.out.push_str("(FIND(");
                        self.emit_expr(&args[0]);
                        self.out.push_str(", ");
                        self.emit_expr(&args[1]);
                        self.out.push_str(") > 0)");
                        return;
                    }
                    if segs.len() == 1 && segs[0] == "aster_str_starts_with" && args.len() == 2 {
                        self.out.push_str("(LEFT(");
                        self.emit_expr(&args[0]);
                        self.out.push_str(", LEN(");
                        self.emit_expr(&args[1]);
                        self.out.push_str(")) = ");
                        self.emit_expr(&args[1]);
                        self.out.push(')');
                        return;
                    }
                    if segs.len() == 1 && segs[0] == "aster_str_ends_with" && args.len() == 2 {
                        self.out.push_str("(RIGHT(");
                        self.emit_expr(&args[0]);
                        self.out.push_str(", LEN(");
                        self.emit_expr(&args[1]);
                        self.out.push_str(")) = ");
                        self.emit_expr(&args[1]);
                        self.out.push(')');
                        return;
                    }
                }
                if let ExprKind::Path(segs) = &callee.kind {
                    if segs.len() == 1 && segs[0] == "strlen" && args.len() == 1 {
                        self.out.push_str("LEN(");
                        self.emit_expr(&args[0]);
                        self.out.push(')');
                        return;
                    }
                    if segs.len() == 1 && segs[0] == "aster_str_trim" && args.len() == 1 {
                        self.out.push_str("TRIM(");
                        self.emit_expr(&args[0]);
                        self.out.push(')');
                        return;
                    }
                    if segs.len() == 1 && segs[0] == "aster_str_to_uppercase" && args.len() == 1 {
                        self.out.push_str("UPPER(");
                        self.emit_expr(&args[0]);
                        self.out.push(')');
                        return;
                    }
                    if segs.len() == 1 && segs[0] == "aster_str_to_lowercase" && args.len() == 1 {
                        self.out.push_str("LOWER(");
                        self.emit_expr(&args[0]);
                        self.out.push(')');
                        return;
                    }
                    if segs.len() == 1 && segs[0] == "aster_str_replace" && args.len() == 3 {
                        self.out.push_str("REPLACE_ALL(");
                        self.emit_expr(&args[0]);
                        self.out.push_str(", ");
                        self.emit_expr(&args[1]);
                        self.out.push_str(", ");
                        self.emit_expr(&args[2]);
                        self.out.push(')');
                        return;
                    }
                    if segs.len() == 1 && segs[0] == "aster_str_substring" && args.len() == 3 {
                        self.out.push_str("MID(");
                        self.emit_expr(&args[0]);
                        self.out.push_str(", (");
                        self.emit_expr(&args[1]);
                        self.out.push_str(") + 1, (");
                        self.emit_expr(&args[2]);
                        self.out.push_str(") - (");
                        self.emit_expr(&args[1]);
                        self.out.push_str("))");
                        return;
                    }
                    if segs.len() == 1 && segs[0] == "aster_str_char_at" && args.len() == 2 {
                        self.out.push_str("MID(");
                        self.emit_expr(&args[0]);
                        self.out.push_str(", (");
                        self.emit_expr(&args[1]);
                        self.out.push_str(") + 1, 1)");
                        return;
                    }
                    if segs.len() == 1 && segs[0] == "aster_str_repeat" && args.len() == 2 {
                        self.out.push_str("aster_str_repeat(");
                        self.emit_expr(&args[0]);
                        self.out.push_str(", ");
                        self.emit_expr(&args[1]);
                        self.out.push(')');
                        return;
                    }
                    if segs.len() == 1 && (segs[0] == "aster_str_trim_start" || segs[0] == "aster_str_trim_end") && args.len() == 1 {
                        self.out.push_str(&segs[0]);
                        self.out.push('(');
                        self.emit_expr(&args[0]);
                        self.out.push(')');
                        return;
                    }
                    if segs.len() == 1 && (segs[0] == "aster_str_pad_left" || segs[0] == "aster_str_pad_right") && args.len() == 3 {
                        self.out.push_str(&segs[0]);
                        self.out.push('(');
                        self.emit_expr(&args[0]);
                        self.out.push_str(", ");
                        self.emit_expr(&args[1]);
                        self.out.push_str(", ");
                        self.emit_expr(&args[2]);
                        self.out.push(')');
                        return;
                    }
                    if segs.len() == 1 && segs[0] == "aster_str_index_of" && args.len() == 2 {
                        self.out.push_str("(FIND(");
                        self.emit_expr(&args[0]);
                        self.out.push_str(", ");
                        self.emit_expr(&args[1]);
                        self.out.push_str(") - 1)");
                        return;
                    }
                    if segs.len() == 1 && segs[0] == "aster_str_is_empty" && args.len() == 1 {
                        self.out.push_str("(LEN(");
                        self.emit_expr(&args[0]);
                        self.out.push_str(") = 0)");
                        return;
                    }
                    if segs.len() == 1 && segs[0] == "aster_str_contains" && args.len() == 2 {
                        self.out.push_str("(FIND(");
                        self.emit_expr(&args[0]);
                        self.out.push_str(", ");
                        self.emit_expr(&args[1]);
                        self.out.push_str(") > 0)");
                        return;
                    }
                    if segs.len() == 1 && segs[0] == "aster_str_starts_with" && args.len() == 2 {
                        self.out.push_str("(LEFT(");
                        self.emit_expr(&args[0]);
                        self.out.push_str(", LEN(");
                        self.emit_expr(&args[1]);
                        self.out.push_str(")) = ");
                        self.emit_expr(&args[1]);
                        self.out.push(')');
                        return;
                    }
                    if segs.len() == 1 && segs[0] == "aster_str_ends_with" && args.len() == 2 {
                        self.out.push_str("(RIGHT(");
                        self.emit_expr(&args[0]);
                        self.out.push_str(", LEN(");
                        self.emit_expr(&args[1]);
                        self.out.push_str(")) = ");
                        self.emit_expr(&args[1]);
                        self.out.push(')');
                        return;
                    }
                }
                if let ExprKind::Path(segs) = &callee.kind {
                    if segs.len() == 2 && self.payload_enums.contains_key(&segs[0]) {
                        let idx = self.payload_enums.get(&segs[0])
                            .and_then(|vs| vs.iter().position(|v| v == &segs[1]))
                            .unwrap_or(0);
                        self.out.push_str(&format!("(tag := {}, payload := ", idx));
                        if let Some(first_arg) = args.first() {
                            if matches!(first_arg.kind, ExprKind::Lit(Lit::Int(_)) | ExprKind::Path(_) | ExprKind::Binary { .. } | ExprKind::Unary { .. }) {
                                self.emit_expr(first_arg);
                            } else {
                                self.out.push('0');
                            }
                        } else {
                            self.out.push('0');
                        }
                        self.out.push(')');
                        return;
                    }
                }
                if let ExprKind::Field { object, name } = &callee.kind {
                    let recv_type = match &object.kind {
                        ExprKind::Path(segs) if segs.len() == 1 => {
                            self.var_types.get(&segs[0]).cloned().unwrap_or_else(|| "int".to_string())
                        }
                        ExprKind::StructLit { name: sname, .. } => sname.clone(),
                        ExprKind::Lit(Lit::Float(_)) => "f64".to_string(),
                        ExprKind::Lit(Lit::Bool(_)) => "bool".to_string(),
                        _ => "int".to_string(),
                    };
                    write!(self.out, "{}_{}(", recv_type, name).ok();
                    self.emit_expr(object);
                    for a in args {
                        self.out.push_str(", ");
                        self.emit_expr(a);
                    }
                    self.out.push(')');
                    return;
                }
                let name = match &callee.kind {
                    ExprKind::Path(segs) if segs.len() == 1 => segs[0].clone(),
                    _ => { self.error("only direct calls supported in PLC", callee.span); return; }
                };
                self.out.push_str(&name);
                self.out.push('(');
                for (i, a) in args.iter().enumerate() {
                    if i > 0 { self.out.push_str(", "); }
                    // Strip &x[0] / *x / &x for array parameter passing (PLC arrays pass by ref)
                    if let ExprKind::Unary { op: UnOp::Ref | UnOp::RefMut, expr: inner } = &a.kind {
                        if let ExprKind::Index { object, .. } = &inner.kind {
                            self.emit_expr(object);
                            continue;
                        }
                        self.emit_expr(inner);
                        continue;
                    }
                    if let ExprKind::Unary { op: UnOp::Deref, expr: inner } = &a.kind {
                        self.emit_expr(inner);
                        continue;
                    }
                    self.emit_expr(a);
                }
                self.out.push(')');
            }
            ExprKind::Index { object, index } => {
                self.emit_expr(object);
                self.out.push('[');
                self.emit_expr(index);
                self.out.push(']');
            }
            ExprKind::Path(segs) if segs.len() == 2 => {
                // IEC 61131-3 enum access: Enum#Variant
                write!(self.out, "{}#{}", segs[0], segs[1]).ok();
            }
            ExprKind::Lit(Lit::Str(s)) => {
                self.out.push('\'');
                self.out.push_str(&s.replace('\'', "''"));
                self.out.push('\'');
            }
            ExprKind::Lit(Lit::Char(c)) => {
                write!(self.out, "'{}'", c).ok();
            }
            ExprKind::Lit(Lit::Float(f)) => {
                self.out.push_str(&f.to_string());
            }
            ExprKind::Lit(Lit::Unit) => self.out.push('0'),
            ExprKind::StructLit { fields, .. } => {
                // IEC 61131-3 struct initializer: (f1 := v1, f2 := v2)
                self.out.push('(');
                for (i, (fname, fexpr)) in fields.iter().enumerate() {
                    if i > 0 { self.out.push_str(", "); }
                    write!(self.out, "{} := ", fname).ok();
                    self.emit_expr(fexpr);
                }
                self.out.push(')');
            }
            ExprKind::Array(items) => {
                // IEC 61131-3 array initializer: [e1, e2, e3]
                self.out.push('[');
                for (i, e) in items.iter().enumerate() {
                    if i > 0 { self.out.push_str(", "); }
                    self.emit_expr(e);
                }
                self.out.push(']');
            }
            ExprKind::Unary { op, expr: inner } => {
                match op {
                    UnOp::Not => self.out.push_str("NOT "),
                    UnOp::Neg => self.out.push('-'),
                    UnOp::BitNot => self.out.push_str("NOT "),
                    UnOp::Ref | UnOp::RefMut => {
                        // PLC arrays pass by reference implicitly â€” strip &
                    }
                    UnOp::Deref => {
                        // PLC has no explicit deref â€” implicit in array access
                    }
                }
                self.emit_expr(inner);
            }
            ExprKind::If { cond, then_block, else_branch } => {
                // If-expr in expression position: IEC 61131-3 has no ternary,
                // so use SEL(G, IN0, IN1) â€” returns IN0 when G=FALSE, IN1 when G=TRUE.
                // Thus: if cond { then } else { els }  ->  SEL(cond, els, then)
                let then_ok = then_block.stmts.is_empty() && then_block.tail.is_some();
                let else_block_opt = match else_branch.as_deref() {
                    Some(Expr { kind: ExprKind::Block(b), .. }) => Some(b),
                    _ => None,
                };
                let else_ok = match else_block_opt {
                    Some(b) => b.stmts.is_empty() && b.tail.is_some(),
                    None => false,
                };
                if !then_ok || !else_ok {
                    self.error("if-expression in PLC requires single-expression arms on both sides (IEC SEL function)", e.span);
                } else {
                    let then_tail = then_block.tail.as_ref().unwrap();
                    let else_tail = else_block_opt.unwrap().tail.as_ref().unwrap();
                    self.out.push_str("SEL(");
                    self.emit_expr(cond);
                    self.out.push_str(", ");
                    self.emit_expr(else_tail);
                    self.out.push_str(", ");
                    self.emit_expr(then_tail);
                    self.out.push(')');
                }
            }
            ExprKind::Cast { expr, ty } => {
                let is_float = matches!(&ty.kind, TyKind::Path(segs) if segs.len() == 1 && (segs[0] == "f32" || segs[0] == "f64" || segs[0] == "float"));
                let is_bool = matches!(&ty.kind, TyKind::Path(segs) if segs.len() == 1 && segs[0] == "bool");
                let is_int = matches!(&ty.kind, TyKind::Path(segs) if segs.len() == 1 && (segs[0] == "int" || segs[0] == "i32" || segs[0] == "i64" || segs[0] == "u32" || segs[0] == "u64"));
                if is_float {
                    self.out.push_str("DINT_TO_REAL(");
                    self.emit_expr(expr);
                    self.out.push(')');
                } else if is_bool {
                    self.out.push_str("DINT_TO_BOOL(");
                    self.emit_expr(expr);
                    self.out.push(')');
                } else if is_int {
                    self.out.push_str("REAL_TO_DINT(");
                    self.emit_expr(expr);
                    self.out.push(')');
                } else {
                    self.emit_expr(expr);
                }
            }
            ExprKind::Try { inner } => {
                self.out.push('(');
                self.emit_expr(inner);
                self.out.push_str(").payload");
            }
            _ => self.error("unsupported expression in PLC (ST has no equivalent for this construct)", e.span),
        }
    }
}
#[cfg(test)]
mod real_verify_plc_st {
    use super::*;
    #[test]
    fn plc_emitter_initializes_clean_state() {
        let emitter = PlcEmitter::new();
        assert!(emitter.errors.is_empty());
        assert!(emitter.out.is_empty());
    }
}


