//! Arduino/AVR (C++) code generation.
#![allow(missing_docs)]

use crate::ast::{Pattern, 
    BinOp, Block, Expr, ExprKind, File, FnSig, ItemKind, Lit, Stmt, StmtKind, Ty, TyKind, UnOp, StructDef};
use crate::diagnostics::Diagnostic;
use crate::lexer::Span;
use std::collections::HashMap;
use std::fmt::Write;

pub fn emit_avr(file: &File) -> Result<String, Vec<Diagnostic>> {
    let mut e = AvrEmitter::new();
    e.emit_file(file);
    if e.errors.is_empty() { Ok(e.out) } else { Err(e.errors) }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum CType { Unit, Int, Float, Bool, Char, String, Struct(String) }

impl CType {
    fn to_c(&self) -> &str {
        match self {
            CType::Unit => "void",
            CType::Int => "long",
            CType::Float => "double",
            CType::Bool => "bool",
            CType::Char => "char",
            CType::String => "const char*",
            CType::Struct(name) => name.as_str(),
        }
    }
}

struct AvrEmitter {
    out: String,
    errors: Vec<Diagnostic>,
    indent: usize,
    locals: Vec<HashMap<String, CType>>,
    // P5-avr-enum-S1: name -> variant names (populated for both unit and
    // payload enums; enum_payloads distinguishes the two)
    enums: HashMap<String, Vec<String>>,
    // P5-avr-enum-payload-L1: name -> (variant -> payload types)
    enum_payloads: HashMap<String, HashMap<String, Vec<CType>>>,
    closures: std::collections::HashMap<String, (Vec<(String, CType)>, Box<Expr>)>,
}

impl AvrEmitter {
    fn new() -> Self {
        Self {
            out: String::new(),
            errors: Vec::new(),
            indent: 0,
            locals: Vec::new(),
            enums: HashMap::new(),
            enum_payloads: HashMap::new(),
            closures: std::collections::HashMap::new(),
        }
    }

    fn error(&mut self, msg: impl Into<String>, span: Span) {
        self.errors.push(Diagnostic::error(msg, span));
    }

    fn write_indent(&mut self) {
        for _ in 0..self.indent { self.out.push_str("    "); }
    }

    fn emit_struct_typedef(&mut self, sd: &StructDef) {
        writeln!(self.out, "typedef struct {{").ok();
        for f in &sd.fields {
            let cty = self.ty_to_ctype(&f.ty);
            let cty_str: &str = match cty {
                CType::Int    => "long",
                CType::Bool   => "int",
                CType::Char   => "char",
                CType::Float  => "float",
                CType::String => "char*",
                CType::Unit   => "void",
                CType::Struct(_) => "long",
            };
            writeln!(self.out, "    {} {};", cty_str, f.name).ok();
        }
        writeln!(self.out, "}} {};", sd.name).ok();
        writeln!(self.out).ok();
    }

    fn emit_file(&mut self, file: &File) {
        writeln!(self.out, "#include <Arduino.h>").ok();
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
            writeln!(self.out, "// NeuroAster Neuromorphic SNN LIF & Neural MAC Core (AVR)").ok();
            writeln!(self.out, "static inline int aster_snn_lif_step(int* v_mem, int current_in, int thresh) {{").ok();
            writeln!(self.out, "    int next_v = (*v_mem >> 1) + current_in;").ok();
            writeln!(self.out, "    if (next_v >= thresh) {{ *v_mem = 0; return 1; }}").ok();
            writeln!(self.out, "    *v_mem = next_v; return 0;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "static inline long aster_nn_mac(long acc, int w, int x) {{ return acc + (long)w * (long)x; }}").ok();
        }
        writeln!(self.out).ok();

        // Struct typedefs first (must precede any use)
        for item in &file.items {
            if let ItemKind::Struct(sd) = &item.kind {
                self.emit_struct_typedef(sd);
            }
        }

        // P5-avr-enum-S1 + P5-avr-enum-payload-L1:
        // Unit enums   -> typedef enum { Color_Red, ... } Color;
        // Payload enums -> typedef struct { long tag; long payload; } Option;
        let mut enum_typedefs: Vec<String> = Vec::new();
        for item in &file.items {
            if let ItemKind::Enum(ed) = &item.kind {
                if ed.variants.is_empty() { continue; }
                let variants: Vec<String> = ed.variants.iter().map(|v| v.name.clone()).collect();
                let has_payload = ed.variants.iter().any(|v| !v.payload.is_empty());
                self.enums.insert(ed.name.clone(), variants.clone());
                if has_payload {
                    let mut payloads_map: HashMap<String, Vec<CType>> = HashMap::new();
                    for v in &ed.variants {
                        let ctys: Vec<CType> = v.payload.iter()
                            .map(|t| self.ty_to_ctype(t))
                            .collect();
                        payloads_map.insert(v.name.clone(), ctys);
                    }
                    self.enum_payloads.insert(ed.name.clone(), payloads_map);
                    let max = ed.variants.iter().map(|v| v.payload.len()).max().unwrap_or(0);
                    let mut fields = String::from("long tag;");
                    if max <= 1 {
                        fields.push_str(" long payload;");
                    } else {
                        for i in 0..max {
                            fields.push_str(&format!(" long payload{};", i));
                        }
                    }
                    enum_typedefs.push(format!("typedef struct {{ {} }} {};", fields, ed.name));
                } else {
                    let variant_list: Vec<String> = variants.iter()
                        .map(|v| format!("{}_{}", ed.name, v))
                        .collect();
                    enum_typedefs.push(format!(
                        "typedef enum {{ {} }} {};",
                        variant_list.join(", "),
                        ed.name
                    ));
                }
            }
        }
        if !enum_typedefs.is_empty() {
            for line in &enum_typedefs {
                writeln!(self.out, "{}", line).ok();
            }
            writeln!(self.out).ok();
        }

        for item in &file.items {
            if let ItemKind::Fn(sig) = &item.kind {
                self.emit_fn(sig);
            } else if let ItemKind::Impl(ib) = &item.kind {
                for m in &ib.methods {
                    let mut renamed = m.clone();
                    renamed.name = format!("{}_{}", ib.type_name, m.name);
                    self.emit_fn(&renamed);
                }
            }
        }
    }

    fn ty_to_ctype(&self, ty: &Ty) -> CType {
        let ty = match &ty.kind {
            TyKind::Ref { inner, .. } => inner.as_ref(),
            _ => ty,
        };
        match &ty.kind {
            TyKind::Unit => CType::Unit,
            TyKind::Path(segs) if segs.len() == 1 => match segs[0].as_str() {
                "int" => CType::Int,
                "float" => CType::Float,
                "bool" => CType::Bool,
                "char" => CType::Char,
                "string" => CType::String,
                "unit" => CType::Unit,
                _ => {
                    // P5-avr-enum-payload-L1: payload enum name -> Struct
                    if self.enum_payloads.contains_key(&segs[0]) || segs[0].chars().next().map(|c| c.is_uppercase()).unwrap_or(false) {
                        CType::Struct(segs[0].clone())
                    } else {
                        CType::Int
                    }
                }
            },
            _ => CType::Int,
        }
    }

    fn substitute_binding(&self, e: &Expr, name: &str, sub: &Expr) -> Expr {
        match &e.kind {
            ExprKind::Path(segs) if segs.len() == 1 && segs[0] == name => sub.clone(),
            ExprKind::Paren(inner) => Expr::new(ExprKind::Paren(Box::new(self.substitute_binding(inner, name, sub))), e.span),
            ExprKind::Unary { op, expr } => Expr::new(ExprKind::Unary { op: *op, expr: Box::new(self.substitute_binding(expr, name, sub)) }, e.span),
            ExprKind::Binary { op, left, right } => Expr::new(ExprKind::Binary { op: *op, left: Box::new(self.substitute_binding(left, name, sub)), right: Box::new(self.substitute_binding(right, name, sub)) }, e.span),
            ExprKind::Call { callee, args } => Expr::new(ExprKind::Call { callee: Box::new(self.substitute_binding(callee, name, sub)), args: args.iter().map(|a| self.substitute_binding(a, name, sub)).collect() }, e.span),
            _ => e.clone(),
        }
    }

    fn emit_fn(&mut self, sig: &FnSig) {
        // Arduino: main() has no equivalent â€” core provides int main()
        // that calls setup() once then loops loop() forever.
        // Translate Aster `fn main() -> int { ... }` into:
        //   void setup() { Serial.begin(9600); <body sans return> }
        //   void loop() {}
        if sig.name == "main" {
            // Detect trailing `while true { ... }` FIRST so we know whether
            // pre-loop `let` bindings need to become globals.
            let stmts = &sig.body.stmts;
            let mut loop_idx: Option<usize> = None;
            for (i, stmt) in stmts.iter().enumerate().rev() {
                if matches!(&stmt.kind, StmtKind::Return(_)) { continue; }
                if let StmtKind::While { cond, .. } = &stmt.kind {
                    if let ExprKind::Lit(Lit::Bool(true)) = &cond.kind {
                        loop_idx = Some(i);
                    }
                }
                break;
            }
            // Pre-loop `let` bindings become C globals when a while-true
            // exists. loop() is a separate function - it cannot see setup()
            // locals, so shared state must live at file scope.
            let global_lets: Vec<(String, CType, Option<&Expr>)> = if let Some(idx) = loop_idx {
                stmts.iter().take(idx).filter_map(|stmt| {
                    if let StmtKind::Let { name, ty, init, .. } = &stmt.kind {
                        let ct = match ty {
                            Some(t) => self.ty_to_ctype(t),
                            None => match init {
                                Some(e) => self.infer_ty(e).unwrap_or(CType::Int),
                                None => CType::Int,
                            },
                        };
                        Some((name.clone(), ct, init.as_ref()))
                    } else { None }
                }).collect()
            } else { Vec::new() };
            // Emit global declarations BEFORE setup()
            for (name, ct, init) in &global_lets {
                self.out.push_str(ct.to_c());
                self.out.push(' ');
                self.out.push_str(name);
                if let Some(e) = init {
                    self.out.push_str(" = ");
                    self.emit_expr(e);
                }
                self.out.push_str(";\n");
            }
            if !global_lets.is_empty() { self.out.push('\n'); }

            // --- setup() ---
            self.out.push_str("void setup() {\n");
            self.out.push_str("    Serial.begin(9600);\n");
            self.indent = 1;
            self.locals.push(HashMap::new());
            for (name, ct, _) in &global_lets {
                self.locals.last_mut().expect("locals stack non-empty after push").insert(name.clone(), ct.clone());
            }
            for (i, stmt) in stmts.iter().enumerate() {
                if matches!(&stmt.kind, StmtKind::Return(_)) { continue; }
                if Some(i) == loop_idx { continue; }
                if let StmtKind::Let { name, .. } = &stmt.kind {
                    if global_lets.iter().any(|(n, _, _)| n == name) {
                        continue;
                    }
                }
                self.emit_stmt(stmt);
            }
            self.locals.pop();
            self.indent = 0;
            self.out.push_str("}\n\n");

            // --- loop() ---
            self.out.push_str("void loop() {\n");
            if let Some(idx) = loop_idx {
                self.indent = 1;
                self.locals.push(HashMap::new());
                for (name, ct, _) in &global_lets {
                    self.locals.last_mut().expect("locals stack non-empty after push").insert(name.clone(), ct.clone());
                }
                if let StmtKind::While { body, .. } = &stmts[idx].kind {
                    for stmt in &body.stmts {
                        self.emit_stmt(stmt);
                    }
                    // Emit trailing expression (`if ...` at end of while body
                    // becomes body.tail, not body.stmts). Without this the
                    // final if/match silently drops from loop() output.
                    if let Some(tail) = &body.tail {
                        match &tail.kind {
                            ExprKind::If { cond, then_block, else_branch } => {
                                self.emit_if_stmt(cond, then_block, else_branch.as_deref());
                            }
                            ExprKind::Match { scrutinee, arms } => {
                                if Self::match_has_stmt_block_arm(arms) {
                                    self.emit_match_stmt(scrutinee, arms);
                                } else {
                                    self.write_indent();
                                    self.emit_expr(tail);
                                    self.out.push_str(";\n");
                                }
                            }
                            ExprKind::Block(b) => {
                                self.write_indent();
                                self.out.push_str("{\n");
                                self.indent += 1;
                                self.locals.push(HashMap::new());
                                for st in &b.stmts { self.emit_stmt(st); }
                                self.locals.pop();
                                self.indent -= 1;
                                self.write_indent();
                                self.out.push_str("}\n");
                            }
                            _ => {
                                self.write_indent();
                                self.emit_expr(tail);
                                self.out.push_str(";\n");
                            }
                        }
                    }
                }
                self.locals.pop();
                self.indent = 0;
            }
            self.out.push_str("}\n\n");
            return;
        }
        let ret = match &sig.ret {
            Some(t) => self.ty_to_ctype(t),
            None => CType::Unit,
        };
        self.out.push_str(ret.to_c());
        self.out.push(' ');
        self.out.push_str(&sig.name);
        self.out.push('(');
        if sig.params.is_empty() {
            self.out.push_str("void");
        } else {
            let params = sig.params.clone();
            for (i, (pname, pty)) in params.iter().enumerate() {
                if i > 0 { self.out.push_str(", "); }
                let pt = self.ty_to_ctype(pty);
                write!(self.out, "{} {}", pt.to_c(), pname).ok();
            }
        }
        self.out.push_str(") {\n");
        self.locals.push(HashMap::new());
        let params = sig.params.clone();
        for (pname, pty) in &params {
            let ct = self.ty_to_ctype(pty);
            self.locals.last_mut().expect("locals stack non-empty after push").insert(pname.clone(), ct);
        }
        self.indent = 1;
        for stmt in &sig.body.stmts { self.emit_stmt(stmt); }
        if let Some(tail) = &sig.body.tail {
            // P5-avr-match-fntail: match-as-tail with stmt-block arms
            // diverges; delegate to emit_match_stmt (if/else chain, no
            // `return` prefix â€” arms carry their own return).
            if let ExprKind::Match { scrutinee, arms } = &tail.kind {
                if Self::match_has_stmt_block_arm(arms) {
                    self.emit_match_stmt(scrutinee, arms);
                } else if ret != CType::Unit {
                    self.write_indent();
                    self.out.push_str("return ");
                    self.emit_expr(tail);
                    self.out.push_str(";\n");
                } else {
                    self.write_indent();
                    self.emit_expr(tail);
                    self.out.push_str(";\n");
                }
            } else if ret != CType::Unit {
                self.write_indent();
                self.out.push_str("return ");
                self.emit_expr(tail);
                self.out.push_str(";\n");
            } else {
                self.write_indent();
                self.emit_expr(tail);
                self.out.push_str(";\n");
            }
        }
        self.locals.pop();
        self.indent = 0;
        self.out.push_str("}\n\n");
    }

    fn emit_stmt(&mut self, s: &Stmt) {
        match &s.kind {
            StmtKind::Let { mutable: _, name, ty, init } => {
                if let Some(init_expr) = &init {
                    let closure_opt = match &init_expr.kind {
                        ExprKind::Closure { params, body, .. } => Some((params.clone(), body.clone())),
                        ExprKind::Paren(inner) => match &inner.kind {
                            ExprKind::Closure { params, body, .. } => Some((params.clone(), body.clone())),
                            _ => None,
                        },
                        _ => None,
                    };
                    if let Some((c_params, c_body)) = closure_opt {
                        let mapped_params: Vec<(String, CType)> = c_params.into_iter()
                            .map(|(p, t)| (p, self.ty_to_ctype(&t)))
                            .collect();
                        self.closures.insert(name.clone(), (mapped_params, c_body));
                        self.locals.last_mut().expect("locals stack non-empty after push").insert(name.clone(), CType::Int);
                        return;
                    }
                }
                if let Some(init_expr) = &init {
                    if let ExprKind::Try { inner } = &init_expr.kind {
                        let inner_ty = self.infer_ty(inner);
                        let enum_name = match inner_ty {
                            Some(CType::Struct(n)) => n,
                            _ => {
                                self.error("`?` requires inner to be an enum with Ok/Err variants", s.span);
                                return;
                            }
                        };
                        let err_idx = self.enums.get(&enum_name)
                            .and_then(|vs| vs.iter().position(|v| v == "Err" || v == "None"))
                            .unwrap_or(1);
                        let ok_ct = self.enum_payloads.get(&enum_name)
                            .and_then(|m| m.get("Ok").or_else(|| m.get("Some")))
                            .and_then(|v| v.first().cloned())
                            .unwrap_or(CType::Int);
                        let bind_ct = match ty {
                            Some(t) => self.ty_to_ctype(t),
                            None => ok_ct,
                        };
                        let tmp = format!("__try_{}_{}", name, s.span.start);
                        self.write_indent();
                        writeln!(self.out, "{} {} = ", enum_name, tmp).ok();
                        self.out.truncate(self.out.len() - 2);
                        self.emit_expr(inner);
                        self.out.push_str(";\n");
                        self.write_indent();
                        writeln!(self.out, "if ({}.tag == {}) return {};", tmp, err_idx, tmp).ok();
                        self.write_indent();
                        writeln!(self.out, "{} {} = {}.payload;", bind_ct.to_c(), name, tmp).ok();
                        self.locals.last_mut().expect("locals stack non-empty after push").insert(name.clone(), bind_ct);
                        return;
                    }
                }
                let ct = match ty {
                    Some(t) => self.ty_to_ctype(t),
                    None => match init {
                        Some(e) => match &e.kind {
                            ExprKind::StructLit { name: sname, .. } => CType::Struct(sname.clone()),
                            _ => self.infer_ty(e).unwrap_or(CType::Int),
                        },
                        None => CType::Int,
                    },
                };
                self.write_indent();
                self.out.push_str(ct.to_c());
                self.out.push(' ');
                self.out.push_str(name);
                let is_array_init = init.as_ref().is_some_and(|e| matches!(&e.kind, ExprKind::Array(_)));
                if is_array_init { self.out.push_str("[]"); }
                match init {
                    Some(e) => {
                        self.out.push_str(" = ");
                        self.emit_expr(e);
                        self.out.push_str(";\n");
                    }
                    None => self.out.push_str(" = 0;\n"),
                }
                self.locals.last_mut().expect("locals stack non-empty after push").insert(name.clone(), ct);
            }
            StmtKind::Assign { target, value } => {
                self.write_indent();
                self.emit_expr(target);
                self.out.push_str(" = ");
                self.emit_expr(value);
                self.out.push_str(";\n");
            }
            StmtKind::Expr(e) => match &e.kind {
                ExprKind::If { cond, then_block, else_branch } => {
                    self.emit_if_stmt(cond, then_block, else_branch.as_deref());
                }
                ExprKind::Match { scrutinee, arms } => {
                    // P5-avr-match-stmtblock: stmt-block arms -> if/else chain
                    if Self::match_has_stmt_block_arm(arms) {
                        self.emit_match_stmt(scrutinee, arms);
                    } else {
                        self.write_indent();
                        self.emit_expr(e);
                        self.out.push_str(";\n");
                    }
                }
                ExprKind::Block(b) => {
                    self.write_indent();
                    self.out.push_str("{\n");
                    self.indent += 1;
                    self.locals.push(HashMap::new());
                    for st in &b.stmts { self.emit_stmt(st); }
                    if let Some(t) = &b.tail {
                        self.write_indent();
                        self.emit_expr(t);
                        self.out.push_str(";\n");
                    }
                    self.locals.pop();
                    self.indent -= 1;
                    self.write_indent();
                    self.out.push_str("}\n");
                }
                _ => {
                    self.write_indent();
                    self.emit_expr(e);
                    self.out.push_str(";\n");
                }
            },
            StmtKind::Return(Some(e)) => {
                if let ExprKind::Call { callee, args: _ } = &e.kind { if let ExprKind::Path(segs) = &callee.kind { if segs.len() == 1 && self.closures.contains_key(&segs[0]) {
                            self.write_indent();
                            self.out.push_str("return ");
                            self.emit_expr(e);
                            self.out.push_str(";\n");
                            return;
                        }
                    }
                }
                self.write_indent();
                self.out.push_str("return ");
                self.emit_expr(e);
                self.out.push_str(";\n");
            }
            StmtKind::Return(None) => {
                self.write_indent();
                self.out.push_str("return;\n");
            }
            StmtKind::Break(_) => {
                self.write_indent();
                self.out.push_str("break;\n");
            }
            StmtKind::Continue => {
                self.write_indent();
                self.out.push_str("continue;\n");
            }
            StmtKind::While { cond, body } => {
                self.write_indent();
                self.out.push_str("while (");
                self.emit_expr(cond);
                self.out.push_str(") {\n");
                self.indent += 1;
                self.locals.push(HashMap::new());
                for st in &body.stmts { self.emit_stmt(st); }
                self.locals.pop();
                self.indent -= 1;
                self.write_indent();
                self.out.push_str("}\n");
            }
            _ => self.error("unsupported stmt in AVR backend", s.span),
        }
    }

    fn max_payloads_for(&self, enum_name: &str) -> usize {
        self.enum_payloads.get(enum_name)
            .map(|vs| vs.values().map(|p| p.len()).max().unwrap_or(0))
            .unwrap_or(0)
    }

    fn emit_match_stmt(&mut self, scrutinee: &Expr, arms: &[crate::ast::MatchArm]) {
        // P5-avr-match-stmtblock: emit match as if/else chain (statement context).
        // Used only when at least one arm body is Block-with-stmts or diverges;
        // otherwise emit_expr emits compact ternary.
        for (i, arm) in arms.iter().enumerate() {
            if i == 0 { self.write_indent(); self.out.push_str("if ("); }
            else { self.write_indent(); self.out.push_str("else if ("); }
            let mut body_eff = arm.body.clone();
            let mut guard_eff = arm.guard.clone();
            match &arm.pattern {
                Pattern::Wildcard => self.out.push('1'),
                Pattern::Bind(n) => {
                    self.out.push('1');
                    body_eff = self.substitute_binding(&body_eff, n, scrutinee);
                    guard_eff = guard_eff.as_ref().map(|g| self.substitute_binding(g, n, scrutinee));
                }
                Pattern::Lit(lit) => {
                    self.emit_expr(scrutinee);
                    self.out.push_str(" == ");
                    self.emit_lit(lit);
                }
                Pattern::EnumVariant { enum_name, variant_name, payload_binds } => {
                    let has_payload = self.enum_payloads.contains_key(enum_name);
                    let idx = self.enums.get(enum_name)
                        .and_then(|vs| vs.iter().position(|v| v == variant_name))
                        .unwrap_or(0);
                    self.emit_expr(scrutinee);
                    if has_payload {
                        write!(self.out, ".tag == {}", idx).ok();
                    } else {
                        write!(self.out, " == {}_{}", enum_name, variant_name).ok();
                    }
                    if !payload_binds.is_empty() {
                        let max = self.max_payloads_for(enum_name);
                        for (bi, bind) in payload_binds.iter().enumerate() {
                            let field = if max <= 1 { "payload".to_string() } else { format!("payload{}", bi) };
                            let sub = Expr::new(
                                ExprKind::Field { object: Box::new(scrutinee.clone()), name: field },
                                scrutinee.span);
                            body_eff = self.substitute_binding(&body_eff, bind, &sub);
                            guard_eff = guard_eff.as_ref().map(|g| self.substitute_binding(g, bind, &sub));
                        }
                    }
                }
            }
            if let Some(g) = &guard_eff {
                self.out.push_str(" && ");
                self.emit_expr(g);
            }
            self.out.push_str(") {\n");
            self.indent += 1;
            match &body_eff.kind {
                ExprKind::Block(b) => {
                    self.locals.push(HashMap::new());
                    for st in &b.stmts { self.emit_stmt(st); }
                    if let Some(t) = &b.tail {
                        self.write_indent();
                        self.emit_expr(t);
                        self.out.push_str(";\n");
                    }
                    self.locals.pop();
                }
                _ => {
                    self.write_indent();
                    self.emit_expr(&body_eff);
                    self.out.push_str(";\n");
                }
            }
            self.indent -= 1;
            self.write_indent();
            self.out.push('}');
            if i < arms.len() - 1 { self.out.push('\n'); }
        }
        self.out.push('\n');
    }

    fn match_has_stmt_block_arm(arms: &[crate::ast::MatchArm]) -> bool {
        arms.iter().any(|a| matches!(&a.body.kind, ExprKind::Block(b) if !b.stmts.is_empty()))
    }

    fn emit_if_stmt(&mut self, cond: &Expr, then_block: &Block, else_branch: Option<&Expr>) {
        self.write_indent();
        self.out.push_str("if (");
        self.emit_expr(cond);
        self.out.push_str(") {\n");
        self.indent += 1;
        for st in &then_block.stmts { self.emit_stmt(st); }
        if let Some(t) = &then_block.tail {
            self.write_indent();
            self.emit_expr(t);
            self.out.push_str(";\n");
        }
        self.indent -= 1;
        self.write_indent();
        self.out.push('}');
        if let Some(eb) = else_branch {
            if let ExprKind::Block(b) = &eb.kind {
                self.out.push_str(" else {\n");
                self.indent += 1;
                for st in &b.stmts { self.emit_stmt(st); }
                if let Some(t) = &b.tail {
                    self.write_indent();
                    self.emit_expr(t);
                    self.out.push_str(";\n");
                }
                self.indent -= 1;
                self.write_indent();
                self.out.push('}');
            }
        }
        self.out.push('\n');
    }

    fn emit_expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Await { inner } => self.emit_expr(inner),
            ExprKind::Lit(l) => self.emit_lit(l),
            ExprKind::Path(segs) if segs.len() == 1 => self.out.push_str(&segs[0]),
            ExprKind::Paren(inner) => {
                self.out.push('(');
                self.emit_expr(inner);
                self.out.push(')');
            }
            ExprKind::Unary { op, expr } => {
                match op {
                    UnOp::Neg => self.out.push('-'),
                    UnOp::Not => self.out.push('!'),
                    _ => {}
                }
                self.emit_expr(expr);
            }
            ExprKind::Binary { op, left, right } => {
                self.out.push('(');
                self.emit_expr(left);
                self.out.push(' ');
                self.out.push_str(match op {
                    BinOp::Add => "+", BinOp::Sub => "-",
                    BinOp::Mul => "*", BinOp::Div => "/",
                    BinOp::Eq => "==", BinOp::Ne => "!=",
                    BinOp::Lt => "<", BinOp::Le => "<=",
                    BinOp::Gt => ">", BinOp::Ge => ">=",
                    BinOp::And => "&&", BinOp::Or => "||",
                    BinOp::BitAnd => "&", BinOp::BitOr => "|",
                    BinOp::BitXor => "^",
                    _ => "?",
                });
                self.out.push(' ');
                self.emit_expr(right);
                self.out.push(')');
            }
            ExprKind::Call { callee, args } => {
                if let ExprKind::Path(segs) = &callee.kind {
                    if segs.len() == 1 && segs[0] == "snn_step" && args.len() == 3 {
                        self.out.push_str("aster_snn_lif_step(&");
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
                    if segs.len() == 1 {
                        if let Some((c_params, c_body)) = self.closures.get(&segs[0]).cloned() {
                            let mut subst = (*c_body).clone();
                            for ((pname, _), arg) in c_params.iter().zip(args.iter()) {
                                subst = self.substitute_binding(&subst, pname, arg);
                            }
                            self.out.push('(');
                            self.emit_expr(&subst);
                            self.out.push(')');
                            return;
                        }
                    }
                }
                // P5-avr-enum-payload-L2: Option::Some(42) ->
                //   (Option){ .tag = 0, .payload = 42 }
                if let ExprKind::Path(segs) = &callee.kind {
                    if segs.len() == 2 {
                        if let Some(payload_map) = self.enum_payloads.get(&segs[0]).cloned() {
                            if let Some(ptys) = payload_map.get(&segs[1]) {
                                if !ptys.is_empty() && ptys.len() == args.len() {
                                    let idx = self.enums.get(&segs[0])
                                        .and_then(|vs| vs.iter().position(|v| v == &segs[1]))
                                        .unwrap_or(0);
                                    let max = self.max_payloads_for(&segs[0]);
                                    write!(self.out, "({}){{ .tag = {}", segs[0], idx).ok();
                                    for (i, a) in args.iter().enumerate() {
                                        let field = if max <= 1 { "payload".to_string() } else { format!("payload{}", i) };
                                        write!(self.out, ", .{} = ", field).ok();
                                        self.emit_expr(a);
                                    }
                                    self.out.push_str(" }");
                                    return;
                                }
                            }
                        }
                    }
                }
                if let ExprKind::Field { object, name } = &callee.kind {
                    let recv_type = match &object.kind {
                        ExprKind::Path(segs) if segs.len() == 1 => {
                            let mut found = None;
                            for scope in self.locals.iter().rev() {
                                if let Some(ct) = scope.get(&segs[0]) {
                                    found = Some(match ct {
                                        CType::Struct(s) => s.clone(),
                                        CType::Float => "f64".to_string(),
                                        CType::Bool => "bool".to_string(),
                                        _ => "int".to_string(),
                                    });
                                    break;
                                }
                            }
                            found.unwrap_or_else(|| "int".to_string())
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
                    _ => { self.error("only direct calls supported", callee.span); return; }
                };
                match name.as_str() {
                    "print_int" => {
                        self.out.push_str("Serial.println(");
                        if !args.is_empty() { self.emit_expr(&args[0]); }
                        self.out.push(')');
                    }
                    "print_str" => {
                        self.out.push_str("Serial.print(");
                        if !args.is_empty() { self.emit_expr(&args[0]); }
                        self.out.push(')');
                    }
                    "pin_mode" => {
                        self.out.push_str("pinMode(");
                        if args.len() == 2 {
                            self.emit_expr(&args[0]);
                            self.out.push_str(", ");
                            if let ExprKind::Lit(Lit::Str(s)) = &args[1].kind {
                                match s.as_str() {
                                    "out" => self.out.push_str("OUTPUT"),
                                    "in" => self.out.push_str("INPUT"),
                                    "in_pullup" => self.out.push_str("INPUT_PULLUP"),
                                    _ => self.out.push_str("INPUT"),
                                }
                            } else {
                                self.emit_expr(&args[1]);
                            }
                        }
                        self.out.push(')');
                    }
                    "digital_write" => {
                        self.out.push_str("digitalWrite(");
                        for (i, a) in args.iter().enumerate() {
                            if i > 0 { self.out.push_str(", "); }
                            self.emit_expr(a);
                        }
                        self.out.push(')');
                    }
                    "digital_read" => {
                        self.out.push_str("digitalRead(");
                        for (i, a) in args.iter().enumerate() {
                            if i > 0 { self.out.push_str(", "); }
                            self.emit_expr(a);
                        }
                        self.out.push(')');
                    }
                    "delay" | "delay_ms" => {
                        self.out.push_str("delay(");
                        for (i, a) in args.iter().enumerate() {
                            if i > 0 { self.out.push_str(", "); }
                            self.emit_expr(a);
                        }
                        self.out.push(')');
                    }
                    "millis" => self.out.push_str("millis()"),
                    "micros" => self.out.push_str("micros()"),
                    "attach_interrupt" => {
                        self.out.push_str("attachInterrupt(digitalPinToInterrupt(");
                        if args.len() >= 3 {
                            self.emit_expr(&args[0]);
                            self.out.push_str("), ");
                            self.emit_expr(&args[1]);
                            self.out.push_str(", ");
                            if let ExprKind::Lit(Lit::Str(s)) = &args[2].kind {
                                match s.as_str() {
                                    "rising" => self.out.push_str("RISING"),
                                    "falling" => self.out.push_str("FALLING"),
                                    "change" => self.out.push_str("CHANGE"),
                                    "low" => self.out.push_str("LOW"),
                                    _ => self.out.push_str("CHANGE"),
                                }
                            }
                        }
                        self.out.push(')');
                    }
                    "delay_microseconds" => {
                        self.out.push_str("delayMicroseconds(");
                        if !args.is_empty() { self.emit_expr(&args[0]); }
                        self.out.push(')');
                    }
                    "serial_available" => self.out.push_str("Serial.available()"),
                    "tone" => {
                        self.out.push_str("tone(");
                        if args.len() >= 2 {
                            self.emit_expr(&args[0]);
                            self.out.push_str(", ");
                            self.emit_expr(&args[1]);
                        }
                        self.out.push(')');
                    }
                    "no_tone" => {
                        self.out.push_str("noTone(");
                        if !args.is_empty() { self.emit_expr(&args[0]); }
                        self.out.push(')');
                    }
                    "serial_read" => self.out.push_str("Serial.read()"),
                    "analog_read" => {
                        self.out.push_str("analogRead(");
                        for (i, a) in args.iter().enumerate() {
                            if i > 0 { self.out.push_str(", "); }
                            self.emit_expr(a);
                        }
                        self.out.push(')');
                    }
                    "analog_write" => {
                        self.out.push_str("analogWrite(");
                        for (i, a) in args.iter().enumerate() {
                            if i > 0 { self.out.push_str(", "); }
                            self.emit_expr(a);
                        }
                        self.out.push(')');
                    }
                    _ => {
                        self.out.push_str(&name);
                        self.out.push('(');
                        for (i, a) in args.iter().enumerate() {
                            if i > 0 { self.out.push_str(", "); }
                            self.emit_expr(a);
                        }
                        self.out.push(')');
                    }
                }
            }
            ExprKind::Match { scrutinee, arms } => {
                self.out.push('(');
                for (i, arm) in arms.iter().enumerate() {
                    if i > 0 { self.out.push_str(" : "); }
                    let (mut body_eff, mut guard_eff): (Expr, Option<Expr>) = match &arm.pattern {
                        Pattern::Bind(n) => (
                            self.substitute_binding(&arm.body, n, scrutinee),
                            arm.guard.as_ref().map(|g| self.substitute_binding(g, n, scrutinee)),
                        ),
                        _ => (arm.body.clone(), arm.guard.clone()),
                    };
                    // P5-avr-enum-payload-L3: payload bind substitution
                    if let Pattern::EnumVariant { enum_name, payload_binds, .. } = &arm.pattern {
                        if !payload_binds.is_empty() {
                            let max = self.max_payloads_for(enum_name);
                            for (bi, bind) in payload_binds.iter().enumerate() {
                                let field = if max <= 1 { "payload".to_string() } else { format!("payload{}", bi) };
                                let sub = Expr::new(
                                    ExprKind::Field { object: scrutinee.clone(), name: field },
                                    scrutinee.span);
                                body_eff = self.substitute_binding(&body_eff, bind, &sub);
                                guard_eff = guard_eff.as_ref().map(|g| self.substitute_binding(g, bind, &sub));
                            }
                        }
                    }
                    match &arm.pattern {
                        Pattern::Lit(lit) => match &guard_eff {
                            None => {
                                self.emit_expr(scrutinee);
                                self.out.push_str(" == ");
                                self.emit_lit(lit);
                                self.out.push_str(" ? ");
                                self.emit_expr(&body_eff);
                            }
                            Some(g) => {
                                self.out.push('(');
                                self.emit_expr(scrutinee);
                                self.out.push_str(" == ");
                                self.emit_lit(lit);
                                self.out.push_str(" && ");
                                self.emit_expr(g);
                                self.out.push_str(") ? ");
                                self.emit_expr(&body_eff);
                            }
                        },
                        Pattern::EnumVariant { enum_name, variant_name, .. } => {
                            let has_payload = self.enum_payloads.contains_key(enum_name);
                            let idx = self.enums.get(enum_name)
                                .and_then(|vs| vs.iter().position(|v| v == variant_name))
                                .unwrap_or(0);
                            match &guard_eff {
                                None => {
                                    self.emit_expr(scrutinee);
                                    if has_payload {
                                        write!(self.out, ".tag == {}", idx).ok();
                                    } else {
                                        write!(self.out, " == {}_{}", enum_name, variant_name).ok();
                                    }
                                    self.out.push_str(" ? ");
                                    self.emit_expr(&body_eff);
                                }
                                Some(g) => {
                                    self.out.push('(');
                                    self.emit_expr(scrutinee);
                                    if has_payload {
                                        write!(self.out, ".tag == {}", idx).ok();
                                    } else {
                                        write!(self.out, " == {}_{}", enum_name, variant_name).ok();
                                    }
                                    self.out.push_str(" && ");
                                    self.emit_expr(g);
                                    self.out.push_str(") ? ");
                                    self.emit_expr(&body_eff);
                                }
                            }
                        }
                        Pattern::Wildcard | Pattern::Bind(_) => match &guard_eff {
                            None => self.emit_expr(&body_eff),
                            Some(g) => {
                                self.emit_expr(g);
                                self.out.push_str(" ? ");
                                self.emit_expr(&body_eff);
                            }
                        },
                    }
                }
                // P5-avr-enum-payload-L3b: if last arm isn't a pure wildcard,
                // the emitted ternary has no else branch. Append `: 0` so C is valid.
                if let Some(last) = arms.last() {
                    let pure_wild = matches!(&last.pattern, Pattern::Wildcard | Pattern::Bind(_))
                        && last.guard.is_none();
                    if !pure_wild {
                        self.out.push_str(" : 0");
                    }
                }
                self.out.push(')');
            }
            ExprKind::Path(segs) if segs.len() == 2 => {
                let enum_name = &segs[0];
                let variant_name = &segs[1];
                let idx = self.enums.get(enum_name)
                    .and_then(|vs| vs.iter().position(|v| v == variant_name))
                    .unwrap_or(0);
                if self.enum_payloads.contains_key(enum_name) {
                    // P5-avr-enum-payload-L1: bare payload variant (Option::None)
                    // -> compound literal `(Option){ .tag = 1 }`
                    write!(self.out, "({}){{ .tag = {} }}", enum_name, idx).ok();
                } else if self.enums.contains_key(enum_name) {
                    // Unit enum: Color::Red -> Color_Red
                    write!(self.out, "{}_{}", enum_name, variant_name).ok();
                } else {
                    self.error(
                        format!("unknown enum variant `{}::{}` in AVR backend", enum_name, variant_name),
                        e.span,
                    );
                }
            }
            ExprKind::Field { object, name } => {
                self.emit_expr(object);
                self.out.push('.');
                self.out.push_str(name);
            }
            ExprKind::StructLit { name, fields } => {
                write!(self.out, "({}){{ ", name).ok();
                for (i, (fname, fexpr)) in fields.iter().enumerate() {
                    if i > 0 { self.out.push_str(", "); }
                    write!(self.out, ".{} = ", fname).ok();
                    self.emit_expr(fexpr);
                }
                self.out.push_str(" }");
            }
            ExprKind::Array(items) => {
                self.out.push('{');
                for (i, e) in items.iter().enumerate() {
                    if i > 0 { self.out.push_str(", "); }
                    self.emit_expr(e);
                }
                self.out.push('}');
            }
            ExprKind::Index { object, index } => {
                self.emit_expr(object);
                self.out.push('[');
                self.emit_expr(index);
                self.out.push(']');
            }
            ExprKind::If { cond, then_block, else_branch } => {
                // If-expr in expression position: emit ternary when both
                // arms are single-expression blocks (no statements).
                // Multi-statement arms would need a temp var -- deferred.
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
                    self.error("if-expression in AVR requires single-expression arms on both sides", e.span);
                } else {
                    let then_tail = then_block.tail.as_ref().unwrap();
                    let else_tail = else_block_opt.unwrap().tail.as_ref().unwrap();
                    self.out.push('(');
                    self.emit_expr(cond);
                    self.out.push_str(" ? ");
                    self.emit_expr(then_tail);
                    self.out.push_str(" : ");
                    self.emit_expr(else_tail);
                    self.out.push(')');
                }
            }
            ExprKind::Cast { expr, ty } => {
                let ctype = self.ty_to_ctype(ty);
                let c_ty_str = match &ctype {
                    CType::Float => "float",
                    CType::Int => "int32_t",
                    CType::Bool => "bool",
                    CType::Char => "char",
                    CType::String => "const char*",
                    CType::Unit => "void",
                    CType::Struct(ref s) => s.as_str(),
                };
                self.out.push_str("((");
                self.out.push_str(c_ty_str);
                self.out.push_str(")(");
                self.emit_expr(expr);
                self.out.push_str("))");
            }
            _ => self.error("unsupported expression in AVR backend", e.span),
        }
    }

    fn emit_lit(&mut self, l: &Lit) {
        match l {
            Lit::Int(s) => self.out.push_str(s),
            Lit::Float(s) => self.out.push_str(s),
            Lit::Str(s) => self.escape_string(s),
            Lit::Char(c) => {
                self.out.push('\'');
                self.out.push(*c);
                self.out.push('\'');
            }
            Lit::Bool(b) => self.out.push_str(if *b { "true" } else { "false" }),
            Lit::Unit => self.out.push('0'),
        }
    }

    fn escape_string(&mut self, s: &str) {
        self.out.push('"');
        for ch in s.chars() {
            match ch {
                '"' => self.out.push_str("\\\""),
                '\\' => self.out.push_str("\\\\"),
                '\n' => self.out.push_str("\\n"),
                '\t' => self.out.push_str("\\t"),
                c => self.out.push(c),
            }
        }
        self.out.push('"');
    }

    fn infer_ty(&self, e: &Expr) -> Option<CType> {
        match &e.kind {
            ExprKind::Lit(Lit::Int(_)) => Some(CType::Int),
            ExprKind::Lit(Lit::Float(_)) => Some(CType::Float),
            ExprKind::Lit(Lit::Bool(_)) => Some(CType::Bool),
            ExprKind::Lit(Lit::Char(_)) => Some(CType::Char),
            ExprKind::Lit(Lit::Str(_)) => Some(CType::String),
            ExprKind::Path(segs) if segs.len() == 2 => {
                if self.enum_payloads.contains_key(&segs[0]) {
                    Some(CType::Struct(segs[0].clone()))
                } else {
                    Some(CType::Int)
                }
            }
            ExprKind::Call { callee, .. } => {
                if let ExprKind::Path(segs) = &callee.kind {
                    if segs.len() == 2 && self.enum_payloads.contains_key(&segs[0]) {
                        return Some(CType::Struct(segs[0].clone()));
                    }
                }
                None
            }
            ExprKind::Try { inner } => {
                match self.infer_ty(inner) {
                    Some(CType::Struct(sname)) => self.enum_payloads.get(&sname)
                        .and_then(|m| m.get("Ok").or_else(|| m.get("Some")))
                        .and_then(|v| v.first().cloned()),
                    _ => None,
                }
            }
            ExprKind::Match { arms, .. } => arms.first().and_then(|a| self.infer_ty(&a.body)),
            _ => None,
        }
    }
}
#[cfg(test)]
mod real_verify_avr {
    use super::*;
    #[test]
    fn avr_emitter_initializes_clean_state() {
        let emitter = AvrEmitter::new();
        assert!(emitter.errors.is_empty());
        assert!(emitter.out.is_empty());
    }
}



