//! Stage D: Monomorphization (generic fn specialization).
//! D-2a: identity generics + literal args.
//! D-2b: + variable args (let-literal init + fn params).
//! D-2c (current): + non-identity bodies (multi-arg fns like add<T>(x,y) { x + y }).
//! D-2d/D-3 (future): inner-type annotation substitution, generic structs.

use crate::ast::{Field, StructDef, 
    Block, Expr, ExprKind, File, FnSig, Item, ItemKind, Lit, Stmt, StmtKind, Ty, TyKind, ImplBlock};
use crate::lexer::Span;
use crate::diagnostics::Diagnostic;
use std::collections::HashMap;

#[derive(Debug, Clone)]
enum LitKind {
    Int,
    Float,
    Bool,
    Str,
    Char,
    Struct(String),
    Fn(Vec<Ty>, Box<Ty>),
    CapFn(Vec<Ty>, Box<Ty>),
}

fn write_ty_mangle_part(ty: &Ty, out: &mut String) {
    match &ty.kind {
        TyKind::Path(segs) => {
            for (i, s) in segs.iter().enumerate() {
                if i > 0 { out.push('_'); }
                out.push_str(s);
            }
        }
        TyKind::Ref { mutable, inner, .. } => {
            out.push_str(if *mutable { "mutref_" } else { "ref_" });
            write_ty_mangle_part(inner, out);
        }
        TyKind::Ptr(inner) => {
            out.push_str("ptr_");
            write_ty_mangle_part(inner, out);
        }
        TyKind::ConstPtr(inner) => {
            out.push_str("cptr_");
            write_ty_mangle_part(inner, out);
        }
        TyKind::Array(inner, _) => {
            out.push_str("arr_");
            write_ty_mangle_part(inner, out);
        }
        TyKind::Tuple(items) => {
            out.push_str("tup_");
            for (i, item) in items.iter().enumerate() {
                if i > 0 { out.push('_'); }
                write_ty_mangle_part(item, out);
            }
        }
        TyKind::Fn { params, ret } => {
            out.push_str("fn_");
            for (i, p) in params.iter().enumerate() {
                if i > 0 { out.push('_'); }
                write_ty_mangle_part(p, out);
            }
            out.push_str("_to_");
            write_ty_mangle_part(ret, out);
        }
        TyKind::Tensor { .. } => out.push_str("tensor"),
        TyKind::Unit => out.push_str("unit"),
    }
}


impl PartialEq for LitKind {
    fn eq(&self, other: &Self) -> bool {
        self.suffix() == other.suffix()
    }
}
impl Eq for LitKind {}
impl std::hash::Hash for LitKind {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.suffix().hash(state);
    }
}

impl LitKind {
    fn suffix(&self) -> String {
        match self {
            LitKind::Int => "int".to_string(),
            LitKind::Float => "float".to_string(),
            LitKind::Bool => "bool".to_string(),
            LitKind::Str => "string".to_string(),
            LitKind::Char => "char".to_string(),
            LitKind::Struct(name) => name.clone(),
            LitKind::Fn(params, ret) => {
                let mut out = String::with_capacity(24);
                out.push_str("fn_");
                for (i, p) in params.iter().enumerate() {
                    if i > 0 { out.push('_'); }
                    write_ty_mangle_part(p, &mut out);
                }
                out.push_str("_to_");
                write_ty_mangle_part(ret, &mut out);
                out
            }
            LitKind::CapFn(params, ret) => {
                let mut out = String::with_capacity(28);
                out.push_str("capfn_");
                for (i, p) in params.iter().enumerate() {
                    if i > 0 { out.push('_'); }
                    write_ty_mangle_part(p, &mut out);
                }
                out.push_str("_to_");
                write_ty_mangle_part(ret, &mut out);
                out
            }
        }
    }

    fn concrete_ty(&self) -> Ty {
        match self {
            LitKind::Fn(params, ret) => Ty::new(
                TyKind::Fn {
                    params: params.clone(),
                    ret: ret.clone(),
                },
                Span::dummy(),
            ),
            LitKind::CapFn(params, ret) => {
                let mut name = String::with_capacity(34);
                name.push_str("aster_capfn_");
                for (i, p) in params.iter().enumerate() {
                    if i > 0 { name.push('_'); }
                    write_ty_mangle_part(p, &mut name);
                }
                name.push_str("_to_");
                write_ty_mangle_part(ret, &mut name);
                Ty::new(TyKind::Path(vec![name]), Span::dummy())
            }
            _ => Ty::new(
                TyKind::Path(vec![self.suffix()]),
                Span::dummy(),
            ),
        }
    }
}

pub fn specialize_generic_fns(file: &File) -> std::borrow::Cow<'_, File> {
    // D-3b: structs first, then enums (B.1.1), then fns. Idempotent on call sites.
    let file_after_structs = specialize_generic_structs(file);
    let file_after_enums = specialize_generic_enums(&file_after_structs);
    // Fast pre-check before allocating HashMap
    let has_generic_fn = file_after_enums.items.iter().any(|item| {
        if let ItemKind::Fn(sig) = &item.kind {
            if sig.generic_params.len() == 1 && !sig.params.is_empty() {
                let gname = &sig.generic_params[0].name;
                return sig.params.iter().any(|(_, ty)| {
                    matches!(
                        &ty.kind,
                        TyKind::Path(segs) if segs.len() == 1 && &segs[0] == gname
                    )
                });
            }
        }
        false
    });
    if !has_generic_fn {
        let base = match file_after_enums {
            std::borrow::Cow::Borrowed(_) => file_after_structs.into_owned(),
            std::borrow::Cow::Owned(f) => f,
        };
        return match specialize_multi_param_generic_fns(&base) {
            std::borrow::Cow::Borrowed(_) => std::borrow::Cow::Owned(base),
            std::borrow::Cow::Owned(m) => std::borrow::Cow::Owned(m),
        };
    }
    let file = &*file_after_enums;
    // 1. Identify generic fns: single generic param, ret uses T, >=1 param uses T
    let mut generic_fns: HashMap<String, String> = HashMap::new();
    for item in &file.items {
        if let ItemKind::Fn(sig) = &item.kind {
            if sig.generic_params.len() == 1 && !sig.params.is_empty() {
                let gname = &sig.generic_params[0].name;
                let any_param_generic = sig.params.iter().any(|(_, ty)| {
                    matches!(
                        &ty.kind,
                        TyKind::Path(segs) if segs.len() == 1 && &segs[0] == gname
                    )
                });
                // D-4: ret need not be T (trait-bound fns commonly return int, bool, etc.)
                if any_param_generic {
                    generic_fns.insert(sig.name.clone(), gname.clone());
                }
            }
        }
    }

    // Collect top-level non-generic fn signatures for fn-pointer / HRTB Fn specialization
    let mut top_fns: HashMap<String, LitKind> = HashMap::new();
    for item in &file.items {
        if let ItemKind::Fn(sig) = &item.kind {
            if sig.generic_params.is_empty() {
                let ps: Vec<Ty> = sig.params.iter().map(|(_, t)| t.clone()).collect();
                let rt = sig
                    .ret
                    .clone()
                    .unwrap_or_else(|| Ty::new(TyKind::Unit, Span::dummy()));
                top_fns.insert(sig.name.clone(), LitKind::Fn(ps, Box::new(rt)));
            }
        }
    }

    let known_fns: std::collections::HashSet<String> = top_fns
        .iter()
        .filter(|(_, k)| matches!(k, LitKind::Fn(..)))
        .map(|(n, _)| n.clone())
        .collect();

    // 2. Walk all fn bodies for call sites (per-fn locals + top_fns), caching locals for Step 4
    let mut calls: HashMap<String, Vec<LitKind>> = HashMap::new();
    let mut locals_by_fn: HashMap<String, HashMap<String, LitKind>> = HashMap::with_capacity(file.items.len());
    for item in &file.items {
        if let ItemKind::Fn(sig) = &item.kind {
            let locals = collect_locals_with_known_fns(sig, &top_fns, &known_fns);
            walk_block_for_calls(&sig.body, &generic_fns, &locals, &mut calls);
            locals_by_fn.insert(sig.name.clone(), locals);
        }
    }

    // D-4b-v3: also track calls where arg kind was NOT inferrable (fn ptr,
    // closure, complex expr). Those still count as "called" for the drop
    // decision, even though no specialization can be produced.
    let mut called_names: std::collections::HashSet<String> = std::collections::HashSet::new();
    for item in &file.items {
        if let ItemKind::Fn(sig) = &item.kind {
            walk_block_for_any_calls(&sig.body, &generic_fns, &mut called_names);
        }
    }

    // 3. Build specialized fns + spec_map
    let mut new_items: Vec<Item> = Vec::with_capacity(file.items.len() + 4);
    let mut spec_map: HashMap<(String, LitKind), String> = HashMap::new();

    let mut emitted_capfn_structs: Vec<String> = Vec::new();
    for item in &file.items {
        if let ItemKind::Fn(sig) = &item.kind {
            if let Some(gname) = generic_fns.get(&sig.name) {
                let mut specialized_any = false;
                let was_called = called_names.contains(&sig.name);
                if let Some(kinds) = calls.get(&sig.name) {
                    let mut seen: Vec<LitKind> = Vec::new();
                    for kind in kinds {
                        if seen.contains(kind) {
                            continue;
                        }
                        seen.push(kind.clone());
                        let suffix = kind.suffix();
                        if let LitKind::CapFn(ref cparams, ref cret) = kind {
                            let struct_name = format!("aster_{}", suffix);
                            if !emitted_capfn_structs.contains(&struct_name) {
                                emitted_capfn_structs.push(struct_name.clone());
                                new_items.push(make_capfn_struct_item(&struct_name));
                                new_items.push(make_capfn_caller_fn_item(&suffix, &struct_name, cparams, cret));
                            }
                        }
                        let new_name = format!("{}_{}", sig.name, suffix);
                        let new_sig = specialize_sig(sig, gname, kind.clone(), &new_name);
                        new_items.push(Item {
                            source_module: None,
                            is_pub: item.is_pub,
                            kind: ItemKind::Fn(new_sig),
                            span: item.span,
                        });
                        spec_map.insert((sig.name.clone(), kind.clone()), new_name);
                        specialized_any = true;
                    }
                }
                if !specialized_any && was_called {
                    // D-4b: called but no valid call-kind (fn ptr/closure arg).
                    // Keep original so sema reports clearly; D-4a skips codegen emit.
                    new_items.push(item.clone());
                }
                // If never called -> drop (preserves old behavior; test
                // `mono_unused_generic_dropped` expects this).
                continue;
            }
            new_items.push(item.clone());
        } else {
            new_items.push(item.clone());
        }
    }

    // 4. Rewrite call sites in-place (reusing cached locals for non-synthesized fns)
    for item in &mut new_items {
        item.source_module = None;
        if let ItemKind::Fn(sig) = &mut item.kind {
            if let Some(locals) = locals_by_fn.get(&sig.name) {
                rewrite_block_calls(&mut sig.body, &spec_map, locals);
            } else {
                let locals = collect_locals_with_known_fns(sig, &top_fns, &known_fns);
                rewrite_block_calls(&mut sig.body, &spec_map, &locals);
            }
        }
    }

    std::borrow::Cow::Owned(File {
        items: new_items,
        span: file.span,
    })
}

/// D-4b-v3: record fn names that appear as `name(...)` callee anywhere,
/// regardless of whether arg types are inferrable.
fn walk_block_for_any_calls(
    block: &Block,
    generic_fns: &HashMap<String, String>,
    out: &mut std::collections::HashSet<String>,
) {
    // Conservative: only variants we know exist in Aster's StmtKind.
    // If/Match are ExprKind (not StmtKind) so handled via tail/Expr.
    for stmt in &block.stmts {
        match &stmt.kind {
            StmtKind::Expr(e) => walk_expr_for_any_calls(e, generic_fns, out),
            StmtKind::Let { init: Some(e), .. } => walk_expr_for_any_calls(e, generic_fns, out),
            StmtKind::Return(Some(e)) | StmtKind::Break(Some(e)) => {
                walk_expr_for_any_calls(e, generic_fns, out)
            }
            StmtKind::While { cond, body } => {
                walk_expr_for_any_calls(cond, generic_fns, out);
                walk_block_for_any_calls(body, generic_fns, out);
            }
            _ => {}
        }
    }
    if let Some(t) = &block.tail {
        walk_expr_for_any_calls(t, generic_fns, out);
    }
}

fn walk_expr_for_any_calls(
    e: &Expr,
    generic_fns: &HashMap<String, String>,
    out: &mut std::collections::HashSet<String>,
) {
    match &e.kind {
        ExprKind::Call { callee, args } => {
            if let ExprKind::Path(segs) = &callee.kind {
                if segs.len() == 1 && generic_fns.contains_key(&segs[0]) {
                    out.insert(segs[0].clone());
                }
            }
            walk_expr_for_any_calls(callee, generic_fns, out);
            for a in args {
                walk_expr_for_any_calls(a, generic_fns, out);
            }
        }
        ExprKind::Paren(inner) => walk_expr_for_any_calls(inner, generic_fns, out),
        ExprKind::Unary { expr, .. } => walk_expr_for_any_calls(expr, generic_fns, out),
        ExprKind::Binary { left, right, .. } => {
            walk_expr_for_any_calls(left, generic_fns, out);
            walk_expr_for_any_calls(right, generic_fns, out);
        }
        ExprKind::Field { object, .. } => walk_expr_for_any_calls(object, generic_fns, out),
        ExprKind::Index { object, index } => {
            walk_expr_for_any_calls(object, generic_fns, out);
            walk_expr_for_any_calls(index, generic_fns, out);
        }
        ExprKind::Tuple(ts) | ExprKind::Array(ts) => {
            for t in ts {
                walk_expr_for_any_calls(t, generic_fns, out);
            }
        }
        ExprKind::StructLit { fields, .. } => {
            for (_, v) in fields {
                walk_expr_for_any_calls(v, generic_fns, out);
            }
        }
        ExprKind::If { cond, then_block, else_branch } => {
            walk_expr_for_any_calls(cond, generic_fns, out);
            walk_block_for_any_calls(then_block, generic_fns, out);
            if let Some(eb) = else_branch {
                walk_expr_for_any_calls(eb, generic_fns, out);
            }
        }
        ExprKind::Block(b) => walk_block_for_any_calls(b, generic_fns, out),
        ExprKind::Match { scrutinee, arms } => {
            walk_expr_for_any_calls(scrutinee, generic_fns, out);
            for arm in arms {
                walk_expr_for_any_calls(&arm.body, generic_fns, out);
                if let Some(g) = &arm.guard {
                    walk_expr_for_any_calls(g, generic_fns, out);
                }
            }
        }
        _ => {}
    }
}

fn rewrite_capfn_calls_in_block(block: &mut Block, fn_param: &str, cparams: &[Ty], cret: &Ty) {
    for stmt in &mut block.stmts {
        match &mut stmt.kind {
            StmtKind::Let { init: Some(e), .. } => {
                rewrite_capfn_calls_in_expr(e, fn_param, cparams, cret);
            }
            StmtKind::Assign { target, value } => {
                rewrite_capfn_calls_in_expr(target, fn_param, cparams, cret);
                rewrite_capfn_calls_in_expr(value, fn_param, cparams, cret);
            }
            StmtKind::Expr(e) => rewrite_capfn_calls_in_expr(e, fn_param, cparams, cret),
            StmtKind::Return(Some(e)) | StmtKind::Break(Some(e)) => {
                rewrite_capfn_calls_in_expr(e, fn_param, cparams, cret);
            }
            StmtKind::While { cond, body } => {
                rewrite_capfn_calls_in_expr(cond, fn_param, cparams, cret);
                rewrite_capfn_calls_in_block(body, fn_param, cparams, cret);
            }
            _ => {}
        }
    }
    if let Some(tail) = &mut block.tail {
        rewrite_capfn_calls_in_expr(tail, fn_param, cparams, cret);
    }
}

fn rewrite_capfn_calls_in_expr(expr: &mut Expr, fn_param: &str, cparams: &[Ty], cret: &Ty) {
    if let ExprKind::Call { callee, args } = &mut expr.kind {
        for a in args.iter_mut() {
            rewrite_capfn_calls_in_expr(a, fn_param, cparams, cret);
        }
        let _ = (cparams, cret);
        if let ExprKind::Path(segs) = &callee.kind {
            if segs.len() == 1 && segs[0] == fn_param {
                let mut helper_name = String::with_capacity(40);
                helper_name.push_str("aster_call_capfn_");
                for (i, p) in cparams.iter().enumerate() {
                    if i > 0 { helper_name.push('_'); }
                    write_ty_mangle_part(p, &mut helper_name);
                }
                helper_name.push_str("_to_");
                write_ty_mangle_part(cret, &mut helper_name);
                *callee = Box::new(Expr::new(
                    ExprKind::Path(vec![helper_name]),
                    Span::dummy(),
                ));
                let mut new_args = vec![Expr::new(
                    ExprKind::Path(vec![fn_param.to_string()]),
                    Span::dummy(),
                )];
                new_args.append(args);
                *args = new_args;
                return;
            }
        }
    }
    match &mut expr.kind {
        ExprKind::Unary { expr: inner, .. } | ExprKind::Paren(inner) => {
            rewrite_capfn_calls_in_expr(inner, fn_param, cparams, cret);
        }
        ExprKind::Binary { left, right, .. } => {
            rewrite_capfn_calls_in_expr(left, fn_param, cparams, cret);
            rewrite_capfn_calls_in_expr(right, fn_param, cparams, cret);
        }
        ExprKind::Field { object, .. } => {
            rewrite_capfn_calls_in_expr(object, fn_param, cparams, cret);
        }
        ExprKind::Index { object, index } => {
            rewrite_capfn_calls_in_expr(object, fn_param, cparams, cret);
            rewrite_capfn_calls_in_expr(index, fn_param, cparams, cret);
        }
        ExprKind::Block(b) => rewrite_capfn_calls_in_block(b, fn_param, cparams, cret),
        ExprKind::If {
            cond,
            then_block,
            else_branch,
        } => {
            rewrite_capfn_calls_in_expr(cond, fn_param, cparams, cret);
            rewrite_capfn_calls_in_block(then_block, fn_param, cparams, cret);
            if let Some(eb) = else_branch {
                rewrite_capfn_calls_in_expr(eb, fn_param, cparams, cret);
            }
        }
        _ => {}
    }
}

fn specialize_sig(sig: &FnSig, gname: &str, kind: LitKind, new_name: &str) -> FnSig {
    let concrete = kind.concrete_ty();
    let new_params: Vec<(String, Ty)> = sig
        .params
        .iter()
        .map(|(n, t)| (n.clone(), substitute_ty(t, gname, &concrete)))
        .collect();
    let new_ret = sig
        .ret
        .as_ref()
        .map(|t| substitute_ty(t, gname, &concrete));
    let mut new_body = sig.body.clone();
    if let LitKind::CapFn(ref cparams, ref cret) = kind {
        for (pname, pty) in &sig.params {
            if matches!(&pty.kind, TyKind::Path(segs) if segs.len() == 1 && &segs[0] == gname) {
                rewrite_capfn_calls_in_block(&mut new_body, pname, cparams, cret);
            }
        }
    }
    FnSig {
        name: new_name.to_string(),
        lifetimes: Vec::new(),
        lifetime_bounds: Vec::new(),
        generic_params: Vec::new(),
        params: new_params,
        ret: new_ret,
        body: new_body,
        is_async: sig.is_async,
        pou_kind: sig.pou_kind.clone(),
    }
}

fn substitute_ty(ty: &Ty, gname: &str, concrete: &Ty) -> Ty {
    // Direct match: `T` -> concrete
    if let TyKind::Path(segs) = &ty.kind {
        if segs.len() == 2 && segs[1] == gname {
            if let TyKind::Path(csegs) = &concrete.kind {
                if let Some(c) = csegs.first() {
                    return Ty::new(
                        TyKind::Path(vec![segs[0].clone(), c.clone()]),
                        ty.span,
                    );
                }
            }
        }
        if segs.len() == 1 && segs[0] == gname {
            return concrete.clone();
        }
    }
    // Recurse into composite types (fixes `*T`, `&T`, `[T]`, `(T, U)`, `fn(T) -> U`)
    let new_kind = match &ty.kind {
        TyKind::Ptr(inner) => TyKind::Ptr(Box::new(substitute_ty(inner, gname, concrete))),
        TyKind::ConstPtr(inner) => TyKind::ConstPtr(Box::new(substitute_ty(inner, gname, concrete))),
        TyKind::Ref { mutable, lifetime, inner } => TyKind::Ref {
            mutable: *mutable,
            lifetime: lifetime.clone(),
            inner: Box::new(substitute_ty(inner, gname, concrete)),
        },
        TyKind::Tensor { elem, shape } => TyKind::Tensor { elem: Box::new(substitute_ty(elem, gname, concrete)), shape: shape.clone() },
        TyKind::Array(inner, _) => {
            TyKind::Array(Box::new(substitute_ty(inner, gname, concrete)), None)
        }
        TyKind::Tuple(items) => TyKind::Tuple(
            items.iter().map(|t| substitute_ty(t, gname, concrete)).collect(),
        ),
        TyKind::Fn { params, ret } => TyKind::Fn {
            params: params.iter().map(|p| substitute_ty(p, gname, concrete)).collect(),
            ret: Box::new(substitute_ty(ret, gname, concrete)),
        },
        // Path (non-match) / Unit — no recursion needed
        _ => return ty.clone(),
    };
    Ty::new(new_kind, ty.span)
}

// ===== D-2b: variable-arg inference =====

fn ty_to_litkind(ty: &Ty) -> Option<LitKind> {
    if let TyKind::Path(segs) = &ty.kind {
        if segs.len() == 1 {
            return match segs[0].as_str() {
                "int" => Some(LitKind::Int),
                "float" => Some(LitKind::Float),
                "bool" => Some(LitKind::Bool),
                "string" => Some(LitKind::Str),
                "char" => Some(LitKind::Char),
                _ => None,
            };
        }
    }
    None
}

#[allow(dead_code)]
fn collect_locals(sig: &FnSig) -> HashMap<String, LitKind> {
    collect_locals_with_fns(sig, &HashMap::new())
}

fn collect_locals_with_fns(sig: &FnSig, top_fns: &HashMap<String, LitKind>) -> HashMap<String, LitKind> {
    let known_fns: std::collections::HashSet<String> = top_fns
        .iter()
        .filter(|(_, k)| matches!(k, LitKind::Fn(..)))
        .map(|(n, _)| n.clone())
        .collect();
    collect_locals_with_known_fns(sig, top_fns, &known_fns)
}

fn collect_locals_with_known_fns(
    sig: &FnSig,
    top_fns: &HashMap<String, LitKind>,
    known_fns: &std::collections::HashSet<String>,
) -> HashMap<String, LitKind> {
    let mut out = if top_fns.is_empty() { HashMap::new() } else { top_fns.clone() };
    for (name, ty) in &sig.params {
        if let Some(k) = ty_to_litkind(ty) {
            out.insert(name.clone(), k);
        }
    }
    collect_locals_into(&sig.body, known_fns, &mut out);
    out
}

fn collect_locals_into(
    block: &Block,
    known_fns: &std::collections::HashSet<String>,
    out: &mut HashMap<String, LitKind>,
) {
    for stmt in &block.stmts {
        match &stmt.kind {
            StmtKind::Let {
                name,
                init: Some(e),
                ..
            } => {
                if let ExprKind::Lit(l) = &e.kind {
                    if let Some(k) = lit_to_kind(l) {
                        out.insert(name.clone(), k);
                    }
                }
                if let ExprKind::StructLit { name: sname, .. } = &e.kind {
                    out.insert(name.clone(), LitKind::Struct(sname.clone()));
                }
                if let Some(ck) = closure_to_litkind(e, known_fns) {
                    out.insert(name.clone(), ck);
                }
            }
            StmtKind::While { body, .. } => collect_locals_into(body, known_fns, out),
            _ => {}
        }
    }
    if let Some(tail) = &block.tail {
        if let ExprKind::Block(b) = &tail.kind {
            collect_locals_into(b, known_fns, out);
        }
    }
}

fn make_capfn_caller_fn_item(suffix: &str, struct_name: &str, cparams: &[Ty], cret: &Ty) -> Item {
    let mut params = vec![(
        "__cap_fn".to_string(),
        Ty::new(TyKind::Path(vec![struct_name.to_string()]), Span::dummy()),
    )];
    for (idx, pty) in cparams.iter().enumerate() {
        params.push((format!("__a{}", idx), pty.clone()));
    }
    Item {
        source_module: None,
        is_pub: false,
        kind: ItemKind::Fn(FnSig {
            name: format!("aster_call_{}", suffix),
            lifetimes: Vec::new(),
            lifetime_bounds: Vec::new(),
            generic_params: Vec::new(),
            params,
            ret: Some(cret.clone()),
            body: Block {
                stmts: Vec::new(),
                tail: None,
                span: Span::dummy(),
            },
            is_async: false,
            pou_kind: None,
        }),
        span: Span::dummy(),
    }
}

fn make_capfn_struct_item(struct_name: &str) -> Item {
    let ptr_int = Ty::new(
        TyKind::Ptr(Box::new(Ty::new(
            TyKind::Path(vec!["int".to_string()]),
            Span::dummy(),
        ))),
        Span::dummy(),
    );
    Item {
        source_module: None,
        is_pub: false,
        kind: ItemKind::Struct(StructDef {
            name: struct_name.to_string(),
            lifetimes: Vec::new(),
            generic_params: Vec::new(),
            fields: vec![
                Field {
                    name: "fn_ptr".to_string(),
                    ty: ptr_int.clone(),
                    span: Span::dummy(),
                },
                Field {
                    name: "env".to_string(),
                    ty: ptr_int,
                    span: Span::dummy(),
                },
            ],
        }),
        span: Span::dummy(),
    }
}

fn expr_has_free_outside(
    expr: &Expr,
    bound: &std::collections::HashSet<String>,
    known_fns: &std::collections::HashSet<String>,
) -> bool {
    match &expr.kind {
        ExprKind::Path(segs) if segs.len() == 1 => {
            let name = &segs[0];
            !bound.contains(name) && !known_fns.contains(name)
        }
        ExprKind::Paren(inner) | ExprKind::Unary { expr: inner, .. } => {
            expr_has_free_outside(inner, bound, known_fns)
        }
        ExprKind::Binary { left, right, .. } => {
            expr_has_free_outside(left, bound, known_fns)
                || expr_has_free_outside(right, bound, known_fns)
        }
        ExprKind::Call { callee, args } => {
            let callee_free = match &callee.kind {
                ExprKind::Path(segs) if segs.len() == 1 => {
                    let n = &segs[0];
                    !bound.contains(n) && !known_fns.contains(n)
                }
                _ => expr_has_free_outside(callee, bound, known_fns),
            };
            callee_free
                || args
                    .iter()
                    .any(|a| expr_has_free_outside(a, bound, known_fns))
        }
        ExprKind::Field { object, .. } => expr_has_free_outside(object, bound, known_fns),
        ExprKind::Index { object, index } => {
            expr_has_free_outside(object, bound, known_fns)
                || expr_has_free_outside(index, bound, known_fns)
        }
        ExprKind::Block(b) => block_has_free_outside(b, bound, known_fns),
        ExprKind::If {
            cond,
            then_block,
            else_branch,
        } => {
            expr_has_free_outside(cond, bound, known_fns)
                || block_has_free_outside(then_block, bound, known_fns)
                || else_branch
                    .as_ref()
                    .map(|eb| expr_has_free_outside(eb, bound, known_fns))
                    .unwrap_or(false)
        }
        _ => false,
    }
}

fn block_has_free_outside(
    block: &Block,
    outer_bound: &std::collections::HashSet<String>,
    known_fns: &std::collections::HashSet<String>,
) -> bool {
    let mut local_bound = outer_bound.clone();
    for stmt in &block.stmts {
        match &stmt.kind {
            StmtKind::Let {
                name,
                init: Some(e),
                ..
            } => {
                if expr_has_free_outside(e, &local_bound, known_fns) {
                    return true;
                }
                local_bound.insert(name.clone());
            }
            StmtKind::Assign { target, value } => {
                if expr_has_free_outside(target, &local_bound, known_fns)
                    || expr_has_free_outside(value, &local_bound, known_fns)
                {
                    return true;
                }
            }
            StmtKind::Expr(e) => {
                if expr_has_free_outside(e, &local_bound, known_fns) {
                    return true;
                }
            }
            StmtKind::Return(Some(e)) | StmtKind::Break(Some(e)) => {
                if expr_has_free_outside(e, &local_bound, known_fns) {
                    return true;
                }
            }
            StmtKind::While { cond, body } => {
                if expr_has_free_outside(cond, &local_bound, known_fns)
                    || block_has_free_outside(body, &local_bound, known_fns)
                {
                    return true;
                }
            }
            _ => {}
        }
    }
    if let Some(tail) = &block.tail {
        if expr_has_free_outside(tail, &local_bound, known_fns) {
            return true;
        }
    }
    false
}

fn closure_to_litkind(
    expr: &Expr,
    known_fns: &std::collections::HashSet<String>,
) -> Option<LitKind> {
    if let ExprKind::Closure { params, ret, body } = &expr.kind {
        let ps: Vec<Ty> = params.iter().map(|(_, ty)| ty.clone()).collect();
        let rt = ret
            .clone()
            .unwrap_or_else(|| Ty::new(TyKind::Path(vec!["int".to_string()]), Span::dummy()));
        let mut bound: std::collections::HashSet<String> =
            params.iter().map(|(n, _)| n.clone()).collect();
        bound.insert("print_int".to_string());
        let captures = expr_has_free_outside(body, &bound, known_fns);
        if captures {
            Some(LitKind::CapFn(ps, Box::new(rt)))
        } else {
            Some(LitKind::Fn(ps, Box::new(rt)))
        }
    } else {
        None
    }
}

fn arg_to_litkind(arg: &Expr, locals: &HashMap<String, LitKind>) -> Option<LitKind> {
    match &arg.kind {
        ExprKind::Lit(l) => lit_to_kind(l),
        ExprKind::Path(segs) if segs.len() == 1 => locals.get(&segs[0]).cloned(),
        ExprKind::Field { object, name } => {
            if let ExprKind::Path(segs) = &object.kind {
                if segs.len() == 1 {
                    return locals.get(&format!("{}.{}", segs[0], name)).cloned();
                }
            }
            None
        }
        ExprKind::Paren(inner) => arg_to_litkind(inner, locals),
        ExprKind::StructLit { name, .. } => Some(LitKind::Struct(name.clone())),
        ExprKind::Closure { .. } => {
            let known_fns: std::collections::HashSet<String> = locals.iter().filter(|(_, k)| matches!(k, LitKind::Fn(..))).map(|(n, _)| n.clone()).collect();
            closure_to_litkind(arg, &known_fns)
        }
        _ => None,
    }
}

// D-2c: try each arg until one yields an inferable kind
fn infer_call_kind(args: &[Expr], locals: &HashMap<String, LitKind>) -> Option<LitKind> {
    for a in args {
        if let Some(k) = arg_to_litkind(a, locals) {
            return Some(k);
        }
    }
    None
}

// ===== Walkers =====

fn walk_block_for_calls(
    block: &Block,
    generics: &HashMap<String, String>,
    locals: &HashMap<String, LitKind>,
    calls: &mut HashMap<String, Vec<LitKind>>,
) {
    for stmt in &block.stmts {
        walk_stmt_for_calls(stmt, generics, locals, calls);
    }
    if let Some(tail) = &block.tail {
        walk_expr_for_calls(tail, generics, locals, calls);
    }
}

fn walk_stmt_for_calls(
    stmt: &Stmt,
    generics: &HashMap<String, String>,
    locals: &HashMap<String, LitKind>,
    calls: &mut HashMap<String, Vec<LitKind>>,
) {
    match &stmt.kind {
        StmtKind::Let { init: Some(e), .. } => walk_expr_for_calls(e, generics, locals, calls),
        StmtKind::Assign { target, value } => {
            walk_expr_for_calls(target, generics, locals, calls);
            walk_expr_for_calls(value, generics, locals, calls);
        }
        StmtKind::Expr(e) => walk_expr_for_calls(e, generics, locals, calls),
        StmtKind::Return(Some(e)) | StmtKind::Break(Some(e)) => {
            walk_expr_for_calls(e, generics, locals, calls)
        }
        StmtKind::While { cond, body } => {
            walk_expr_for_calls(cond, generics, locals, calls);
            walk_block_for_calls(body, generics, locals, calls);
        }
        _ => {}
    }
}

fn walk_expr_for_calls(
    e: &Expr,
    generics: &HashMap<String, String>,
    locals: &HashMap<String, LitKind>,
    calls: &mut HashMap<String, Vec<LitKind>>,
) {
    if let ExprKind::Call { callee, args } = &e.kind {
        if let ExprKind::Path(segs) = &callee.kind {
            if segs.len() == 1 && generics.contains_key(&segs[0]) && !args.is_empty() {
                if let Some(kind) = infer_call_kind(args, locals) {
                    calls.entry(segs[0].clone()).or_default().push(kind);
                }
            }
        }
        walk_expr_for_calls(callee, generics, locals, calls);
        for a in args {
            walk_expr_for_calls(a, generics, locals, calls);
        }
        return;
    }
    match &e.kind {
        ExprKind::Unary { expr, .. } => walk_expr_for_calls(expr, generics, locals, calls),
        ExprKind::Binary { left, right, .. } => {
            walk_expr_for_calls(left, generics, locals, calls);
            walk_expr_for_calls(right, generics, locals, calls);
        }
        ExprKind::Paren(inner) => walk_expr_for_calls(inner, generics, locals, calls),
        ExprKind::Field { object, .. } => walk_expr_for_calls(object, generics, locals, calls),
        ExprKind::Index { object, index } => {
            walk_expr_for_calls(object, generics, locals, calls);
            walk_expr_for_calls(index, generics, locals, calls);
        }
        ExprKind::If {
            cond,
            then_block,
            else_branch,
        } => {
            walk_expr_for_calls(cond, generics, locals, calls);
            walk_block_for_calls(then_block, generics, locals, calls);
            if let Some(eb) = else_branch {
                walk_expr_for_calls(eb, generics, locals, calls);
            }
        }
        ExprKind::Block(b) => walk_block_for_calls(b, generics, locals, calls),
        _ => {}
    }
}

fn lit_to_kind(lit: &Lit) -> Option<LitKind> {
    match lit {
        Lit::Int(_) => Some(LitKind::Int),
        Lit::Float(_) => Some(LitKind::Float),
        Lit::Bool(_) => Some(LitKind::Bool),
        Lit::Str(_) => Some(LitKind::Str),
        Lit::Char(_) => Some(LitKind::Char),
        Lit::Unit => None,
    }
}

// ===== Rewrite walkers =====

fn make_capfn_arg_expr(
    var_name: &str,
    params: &[Ty],
    ret: &Ty,
    struct_name: &str,
) -> Expr {
    let fn_cast = Expr::new(
        ExprKind::Call {
            callee: Box::new(Expr::new(
                ExprKind::Path(vec!["__aster_trampoline_of".to_string()]),
                Span::dummy(),
            )),
            args: vec![Expr::new(
                ExprKind::Path(vec![var_name.to_string()]),
                Span::dummy(),
            )],
        },
        Span::dummy(),
    );
    let env_call = Expr::new(
        ExprKind::Call {
            callee: Box::new(Expr::new(
                ExprKind::Path(vec!["__aster_env_of".to_string()]),
                Span::dummy(),
            )),
            args: vec![Expr::new(
                ExprKind::Path(vec![var_name.to_string()]),
                Span::dummy(),
            )],
        },
        Span::dummy(),
    );
    let _ = (params, ret);
    Expr::new(
        ExprKind::StructLit {
            name: struct_name.to_string(),
            fields: vec![
                ("fn_ptr".to_string(), fn_cast),
                ("env".to_string(), env_call),
            ],
        },
        Span::dummy(),
    )
}

fn hoist_capfn_args_in_expr(
    expr: &mut Expr,
    locals: &HashMap<String, LitKind>,
    hoisted: &mut Vec<Stmt>,
    tmp_counter: &mut usize,
) {
    if let ExprKind::Call { callee, args } = &mut expr.kind {
        let mut cap_suffix_for_callee: Option<String> = None;
        for a in args.iter_mut() {
            if let Some(LitKind::CapFn(params, ret)) = arg_to_litkind(a, locals) {
                let mut suffix = String::with_capacity(32);
                suffix.push_str("capfn_");
                for (i, p) in params.iter().enumerate() {
                    if i > 0 { suffix.push('_'); }
                    write_ty_mangle_part(p, &mut suffix);
                }
                suffix.push_str("_to_");
                write_ty_mangle_part(&ret, &mut suffix);

                let struct_name = format!("aster_{}", suffix);
                match &a.kind {
                    ExprKind::Path(segs) if segs.len() == 1 => {
                        *a = make_capfn_arg_expr(&segs[0], &params, &ret, &struct_name);
                    }
                    ExprKind::Closure { .. } => {
                        let tmp_name = format!("__aster_cap_tmp_{}", *tmp_counter);
                        *tmp_counter += 1;
                        let replacement = make_capfn_arg_expr(&tmp_name, &params, &ret, &struct_name);
                        let init_closure = std::mem::replace(a, replacement);
                        hoisted.push(Stmt {
                            kind: StmtKind::Let {
                                mutable: false,
                                name: tmp_name,
                                ty: None,
                                init: Some(init_closure),
                            },
                            span: Span::dummy(),
                        });
                    }
                    _ => {}
                }
                cap_suffix_for_callee = Some(suffix);
            }
        }
        if let Some(suffix) = cap_suffix_for_callee {
            if let ExprKind::Path(segs) = &mut callee.kind {
                if segs.len() == 1 {
                    segs[0].push('_');
                    segs[0].push_str(&suffix);
                }
            }
        }
    }
    match &mut expr.kind {
        ExprKind::Call { callee, args } => {
            hoist_capfn_args_in_expr(callee, locals, hoisted, tmp_counter);
            for a in args {
                hoist_capfn_args_in_expr(a, locals, hoisted, tmp_counter);
            }
        }
        ExprKind::Unary { expr: inner, .. } | ExprKind::Paren(inner) => {
            hoist_capfn_args_in_expr(inner, locals, hoisted, tmp_counter);
        }
        ExprKind::Binary { left, right, .. } => {
            hoist_capfn_args_in_expr(left, locals, hoisted, tmp_counter);
            hoist_capfn_args_in_expr(right, locals, hoisted, tmp_counter);
        }
        ExprKind::Field { object, .. } => {
            hoist_capfn_args_in_expr(object, locals, hoisted, tmp_counter);
        }
        ExprKind::Index { object, index } => {
            hoist_capfn_args_in_expr(object, locals, hoisted, tmp_counter);
            hoist_capfn_args_in_expr(index, locals, hoisted, tmp_counter);
        }
        ExprKind::Block(b) => hoist_capfn_args_in_block(b, locals, tmp_counter),
        ExprKind::If {
            cond,
            then_block,
            else_branch,
        } => {
            hoist_capfn_args_in_expr(cond, locals, hoisted, tmp_counter);
            hoist_capfn_args_in_block(then_block, locals, tmp_counter);
            if let Some(eb) = else_branch {
                hoist_capfn_args_in_expr(eb, locals, hoisted, tmp_counter);
            }
        }
        _ => {}
    }
}

fn hoist_capfn_args_in_block(
    block: &mut Block,
    locals: &HashMap<String, LitKind>,
    tmp_counter: &mut usize,
) {
    let mut next_stmts: Vec<Stmt> = Vec::with_capacity(block.stmts.len());
    for mut stmt in block.stmts.drain(..) {
        let mut hoisted: Vec<Stmt> = Vec::new();
        match &mut stmt.kind {
            StmtKind::Let { init: Some(e), .. } => {
                hoist_capfn_args_in_expr(e, locals, &mut hoisted, tmp_counter);
            }
            StmtKind::Assign { target, value } => {
                hoist_capfn_args_in_expr(target, locals, &mut hoisted, tmp_counter);
                hoist_capfn_args_in_expr(value, locals, &mut hoisted, tmp_counter);
            }
            StmtKind::Expr(e) => {
                hoist_capfn_args_in_expr(e, locals, &mut hoisted, tmp_counter);
            }
            StmtKind::Return(Some(e)) | StmtKind::Break(Some(e)) => {
                hoist_capfn_args_in_expr(e, locals, &mut hoisted, tmp_counter);
            }
            StmtKind::While { cond, body } => {
                hoist_capfn_args_in_expr(cond, locals, &mut hoisted, tmp_counter);
                hoist_capfn_args_in_block(body, locals, tmp_counter);
            }
            _ => {}
        }
        next_stmts.extend(hoisted);
        next_stmts.push(stmt);
    }
    block.stmts = next_stmts;
    if let Some(tail) = &mut block.tail {
        let mut tail_hoisted: Vec<Stmt> = Vec::new();
        hoist_capfn_args_in_expr(tail, locals, &mut tail_hoisted, tmp_counter);
        if !tail_hoisted.is_empty() {
            block.stmts.extend(tail_hoisted);
        }
    }
}

fn rewrite_block_calls(
    block: &mut Block,
    spec_map: &HashMap<(String, LitKind), String>,
    locals: &HashMap<String, LitKind>,
) {
    let mut tmp_counter: usize = 0;
    hoist_capfn_args_in_block(block, locals, &mut tmp_counter);
    for stmt in &mut block.stmts {
        rewrite_stmt_calls(stmt, spec_map, locals);
    }
    if let Some(tail) = &mut block.tail {
        rewrite_expr_calls(tail, spec_map, locals);
    }
}

fn rewrite_stmt_calls(
    stmt: &mut Stmt,
    spec_map: &HashMap<(String, LitKind), String>,
    locals: &HashMap<String, LitKind>,
) {
    match &mut stmt.kind {
        StmtKind::Let { init: Some(e), .. } => rewrite_expr_calls(e, spec_map, locals),
        StmtKind::Assign { target, value } => {
            rewrite_expr_calls(target, spec_map, locals);
            rewrite_expr_calls(value, spec_map, locals);
        }
        StmtKind::Expr(e) => rewrite_expr_calls(e, spec_map, locals),
        StmtKind::Return(Some(e)) | StmtKind::Break(Some(e)) => {
            rewrite_expr_calls(e, spec_map, locals)
        }
        StmtKind::While { cond, body } => {
            rewrite_expr_calls(cond, spec_map, locals);
            rewrite_block_calls(body, spec_map, locals);
        }
        _ => {}
    }
}

fn rewrite_expr_calls(
    e: &mut Expr,
    spec_map: &HashMap<(String, LitKind), String>,
    locals: &HashMap<String, LitKind>,
) {
    if let ExprKind::Call { callee, args } = &mut e.kind {
        if let ExprKind::Path(segs) = &mut callee.kind {
            if segs.len() == 1 && !args.is_empty() {
                let old_name = segs[0].clone();
                if let Some(kind) = infer_call_kind(args, locals) {
                    if let Some(new_name) = spec_map.get(&(old_name, kind)) {
                        segs[0] = new_name.clone();
                    }
                }
            }
        }
        rewrite_expr_calls(callee, spec_map, locals);
        for a in args {
            rewrite_expr_calls(a, spec_map, locals);
        }
        return;
    }
    match &mut e.kind {
        ExprKind::Unary { expr, .. } => rewrite_expr_calls(expr, spec_map, locals),
        ExprKind::Binary { left, right, .. } => {
            rewrite_expr_calls(left, spec_map, locals);
            rewrite_expr_calls(right, spec_map, locals);
        }
        ExprKind::Paren(inner) => rewrite_expr_calls(inner, spec_map, locals),
        ExprKind::Field { object, .. } => rewrite_expr_calls(object, spec_map, locals),
        ExprKind::Index { object, index } => {
            rewrite_expr_calls(object, spec_map, locals);
            rewrite_expr_calls(index, spec_map, locals);
        }
        ExprKind::If {
            cond,
            then_block,
            else_branch,
        } => {
            rewrite_expr_calls(cond, spec_map, locals);
            rewrite_block_calls(then_block, spec_map, locals);
            if let Some(eb) = else_branch {
                rewrite_expr_calls(eb, spec_map, locals);
            }
        }
        ExprKind::Block(b) => rewrite_block_calls(b, spec_map, locals),
        _ => {}
    }
}

// ============================================================================
// D-3b: generic struct monomorphization
// ============================================================================

pub fn specialize_generic_structs(file: &File) -> std::borrow::Cow<'_, File> {
    if !file.items.iter().any(|item| matches!(&item.kind, ItemKind::Struct(sd) if !sd.generic_params.is_empty())) {
        return std::borrow::Cow::Borrowed(file);
    }

    // 1. Find structs with one or more generic params -> ordered param names
    let mut generic_structs: HashMap<String, Vec<String>> = HashMap::new();
    for item in &file.items {
        if let ItemKind::Struct(sd) = &item.kind {
            if !sd.generic_params.is_empty() {
                generic_structs.insert(
                    sd.name.clone(),
                    sd.generic_params.iter().map(|gp| gp.name.clone()).collect(),
                );
            }
        }
    }

    // 2. Scan type positions for Path([Name, arg1, arg2, ...])
    let mut instantiations: HashMap<String, Vec<Vec<String>>> = HashMap::new();
    for item in &file.items {
        scan_item_tys_multi(item, &generic_structs, &mut instantiations);
    }

    // 3. Emit specialized structs; drop originals
    let mut new_items: Vec<Item> = Vec::with_capacity(file.items.len());
    let mut spec_map: HashMap<(String, Vec<String>), String> = HashMap::new();

    for item in &file.items {
        if let ItemKind::Struct(sd) = &item.kind {
            if let Some(gparams) = generic_structs.get(&sd.name) {
                if let Some(arg_lists) = instantiations.get(&sd.name) {
                    let mut seen: Vec<Vec<String>> = Vec::new();
                    for args in arg_lists {
                        if args.len() != gparams.len() || seen.contains(args) {
                            continue;
                        }
                        seen.push(args.clone());
                        let new_name = format!("{}_{}", sd.name, args.join("_"));
                        let new_sd = specialize_struct_def_multi(sd, gparams, args, &new_name);
                        new_items.push(Item {
                            kind: ItemKind::Struct(new_sd),
                            is_pub: item.is_pub,
                            source_module: item.source_module.clone(),
                            span: item.span,
                        });
                        spec_map.insert((sd.name.clone(), args.clone()), new_name);
                    }
                }
                continue;
            }
            new_items.push(item.clone());
        } else {
            new_items.push(item.clone());
        }
    }

    // 3b. Build single-spec map only for structs that have a single specialization
    let mut single_spec: HashMap<String, String> = HashMap::new();
    let mut multi_spec: Vec<String> = Vec::new();
    for ((generic, _args), spec_name) in &spec_map {
        if multi_spec.contains(generic) {
            continue;
        }
        match single_spec.get(generic) {
            None => {
                single_spec.insert(generic.clone(), spec_name.clone());
            }
            Some(existing) if existing == spec_name => {}
            Some(_) => {
                multi_spec.push(generic.clone());
                single_spec.remove(generic);
            }
        }
    }

    // 4. Rewrite type references in fns and structs
    for item in &mut new_items {
        match &mut item.kind {
            ItemKind::Fn(sig) => {
                for (_, ty) in &mut sig.params {
                    rewrite_struct_paths_multi(ty, &spec_map);
                }
                if let Some(ret) = &mut sig.ret {
                    rewrite_struct_paths_multi(ret, &spec_map);
                }
                rewrite_body_ctx_multi(&mut sig.body, &spec_map, &single_spec);
            }
            ItemKind::Struct(sd) => {
                for field in &mut sd.fields {
                    rewrite_struct_paths_multi(&mut field.ty, &spec_map);
                }
            }
            _ => {}
        }
    }

    let mut impl_specs: HashMap<String, Vec<(Vec<String>, String)>> = HashMap::new();
    for ((base, args), spec_name) in &spec_map {
        impl_specs
            .entry(base.clone())
            .or_default()
            .push((args.clone(), spec_name.clone()));
    }

    let mut final_items: Vec<Item> = Vec::with_capacity(new_items.len() + 4);
    for item in &new_items {
        if let ItemKind::Impl(ib) = &item.kind {
            if let Some(gparams) = generic_structs.get(&ib.type_name) {
                if let Some(specs) = impl_specs.get(&ib.type_name) {
                    for (args, spec_name) in specs {
                        let concrete_tys: Vec<Ty> = args
                            .iter()
                            .map(|c| Ty::new(TyKind::Path(vec![c.clone()]), Span::dummy()))
                            .collect();
                        let new_methods: Vec<FnSig> = ib
                            .methods
                            .iter()
                            .map(|m| {
                                let mut nm = m.clone();
                                nm.generic_params = Vec::new();
                                nm.params = nm
                                    .params
                                    .iter()
                                    .map(|(n, t)| {
                                        let mut t2 = substitute_multi_ty(t, gparams, &concrete_tys);
                                        rewrite_struct_paths_multi(&mut t2, &spec_map);
                                        (n.clone(), t2)
                                    })
                                    .collect();
                                if let Some(rt) = &mut nm.ret {
                                    let mut rt2 = substitute_multi_ty(rt, gparams, &concrete_tys);
                                    rewrite_struct_paths_multi(&mut rt2, &spec_map);
                                    *rt = rt2;
                                }
                                rewrite_body_ctx_multi(&mut nm.body, &spec_map, &HashMap::new());
                                nm
                            })
                            .collect();
                        final_items.push(Item {
                            kind: ItemKind::Impl(ImplBlock {
                                type_name: spec_name.clone(),
                                trait_name: ib.trait_name.clone(),
                                methods: new_methods,
                                span: ib.span,
                            }),
                            is_pub: item.is_pub,
                            source_module: item.source_module.clone(),
                            span: item.span,
                        });
                    }
                    continue;
                }
            }
        }
        final_items.push(item.clone());
    }

    std::borrow::Cow::Owned(File {
        items: final_items,
        span: file.span,
    })
}

fn specialize_struct_def_multi(
    sd: &StructDef,
    gparams: &[String],
    args: &[String],
    new_name: &str,
) -> StructDef {
    let concrete_tys: Vec<Ty> = args
        .iter()
        .map(|c| Ty::new(TyKind::Path(vec![c.clone()]), Span::dummy()))
        .collect();
    StructDef {
        name: new_name.to_string(),
        lifetimes: Vec::new(),
        generic_params: Vec::new(),
        fields: sd
            .fields
            .iter()
            .map(|f| Field {
                name: f.name.clone(),
                ty: substitute_multi_ty(&f.ty, gparams, &concrete_tys),
                span: f.span,
            })
            .collect(),
    }
}

fn rewrite_struct_paths_multi(ty: &mut Ty, spec_map: &HashMap<(String, Vec<String>), String>) {
    if let TyKind::Path(segs) = &mut ty.kind {
        if segs.len() >= 2 {
            let key = (segs[0].clone(), segs[1..].to_vec());
            if let Some(new_name) = spec_map.get(&key) {
                let nn = new_name.clone();
                segs.clear();
                segs.push(nn);
            }
        }
    }
    match &mut ty.kind {
        TyKind::Tensor { elem: inner, .. }
        | TyKind::Array(inner, _)
        | TyKind::Ptr(inner)
        | TyKind::ConstPtr(inner) => rewrite_struct_paths_multi(inner, spec_map),
        TyKind::Ref { inner, .. } => rewrite_struct_paths_multi(inner, spec_map),
        TyKind::Tuple(tys) => {
            for t in tys {
                rewrite_struct_paths_multi(t, spec_map);
            }
        }
        TyKind::Fn { params, ret } => {
            for p in params {
                rewrite_struct_paths_multi(p, spec_map);
            }
            rewrite_struct_paths_multi(ret, spec_map);
        }
        _ => {}
    }
}

fn scan_item_tys_multi(
    item: &Item,
    generics: &HashMap<String, Vec<String>>,
    out: &mut HashMap<String, Vec<Vec<String>>>,
) {
    match &item.kind {
        ItemKind::Fn(sig) => {
            for (_, ty) in &sig.params {
                scan_ty_multi(ty, generics, out);
            }
            if let Some(ret) = &sig.ret {
                scan_ty_multi(ret, generics, out);
            }
            scan_block_tys_multi(&sig.body, generics, out);
        }
        ItemKind::Struct(sd) => {
            for field in &sd.fields {
                scan_ty_multi(&field.ty, generics, out);
            }
        }
        _ => {}
    }
}

fn scan_ty_multi(
    ty: &Ty,
    generics: &HashMap<String, Vec<String>>,
    out: &mut HashMap<String, Vec<Vec<String>>>,
) {
    if let TyKind::Path(segs) = &ty.kind {
        if let Some(gparams) = generics.get(&segs[0]) {
            if segs.len() == 1 + gparams.len() && !gparams.is_empty() {
                out.entry(segs[0].clone())
                    .or_default()
                    .push(segs[1..].to_vec());
            }
        }
    }
    match &ty.kind {
        TyKind::Tensor { elem: inner, .. }
        | TyKind::Array(inner, _)
        | TyKind::Ptr(inner)
        | TyKind::ConstPtr(inner) => scan_ty_multi(inner, generics, out),
        TyKind::Ref { inner, .. } => scan_ty_multi(inner, generics, out),
        TyKind::Tuple(tys) => {
            for t in tys {
                scan_ty_multi(t, generics, out);
            }
        }
        TyKind::Fn { params, ret } => {
            for p in params {
                scan_ty_multi(p, generics, out);
            }
            scan_ty_multi(ret, generics, out);
        }
        _ => {}
    }
}

// ============================================================================
// D-3c: struct literal name rewriting
// ============================================================================

#[allow(dead_code)]
fn rewrite_struct_lit_names(block: &mut Block, map: &HashMap<String, String>) {
    for stmt in &mut block.stmts {
        rewrite_struct_lit_in_stmt(stmt, map);
    }
    if let Some(tail) = &mut block.tail {
        rewrite_struct_lit_in_expr(tail, map);
    }
}

#[allow(dead_code)]
fn rewrite_struct_lit_in_stmt(stmt: &mut Stmt, map: &HashMap<String, String>) {
    match &mut stmt.kind {
        StmtKind::Let { init: Some(e), .. } => rewrite_struct_lit_in_expr(e, map),
        StmtKind::Assign { target, value } => {
            rewrite_struct_lit_in_expr(target, map);
            rewrite_struct_lit_in_expr(value, map);
        }
        StmtKind::Expr(e) => rewrite_struct_lit_in_expr(e, map),
        StmtKind::Return(Some(e)) | StmtKind::Break(Some(e)) => {
            rewrite_struct_lit_in_expr(e, map)
        }
        StmtKind::While { cond, body } => {
            rewrite_struct_lit_in_expr(cond, map);
            rewrite_struct_lit_names(body, map);
        }
        _ => {}
    }
}

#[allow(dead_code)]
fn rewrite_struct_lit_in_expr(e: &mut Expr, map: &HashMap<String, String>) {
    match &mut e.kind {
        ExprKind::StructLit { name, fields } => {
            if let Some(spec) = map.get(name.as_str()) {
                *name = spec.clone();
            }
            for (_, v) in fields {
                rewrite_struct_lit_in_expr(v, map);
            }
        }
        ExprKind::Call { callee, args } => {
            rewrite_struct_lit_in_expr(callee, map);
            for a in args {
                rewrite_struct_lit_in_expr(a, map);
            }
        }
        ExprKind::Unary { expr, .. } => rewrite_struct_lit_in_expr(expr, map),
        ExprKind::Binary { left, right, .. } => {
            rewrite_struct_lit_in_expr(left, map);
            rewrite_struct_lit_in_expr(right, map);
        }
        ExprKind::Paren(i) => rewrite_struct_lit_in_expr(i, map),
        ExprKind::Field { object, .. } => rewrite_struct_lit_in_expr(object, map),
        ExprKind::Index { object, index } => {
            rewrite_struct_lit_in_expr(object, map);
            rewrite_struct_lit_in_expr(index, map);
        }
        ExprKind::Tuple(ts) => {
            for e in ts {
                rewrite_struct_lit_in_expr(e, map);
            }
        }
        ExprKind::Array(ts) => {
            for e in ts {
                rewrite_struct_lit_in_expr(e, map);
            }
        }
        ExprKind::Block(b) => rewrite_struct_lit_names(b, map),
        ExprKind::If { cond, then_block, else_branch } => {
            rewrite_struct_lit_in_expr(cond, map);
            rewrite_struct_lit_names(then_block, map);
            if let Some(e) = else_branch {
                rewrite_struct_lit_in_expr(e, map);
            }
        }
        _ => {}
    }
}
// ============================================================================
// D-3c+: body type annotation scan + rewrite
// ============================================================================

fn scan_block_tys_multi(block: &Block, generics: &HashMap<String, Vec<String>>, out: &mut HashMap<String, Vec<Vec<String>>>) {
    for stmt in &block.stmts { scan_stmt_tys(stmt, generics, out); }
    if let Some(tail) = &block.tail { scan_expr_tys_inner(tail, generics, out); }
}

fn scan_stmt_tys(stmt: &Stmt, generics: &HashMap<String, Vec<String>>, out: &mut HashMap<String, Vec<Vec<String>>>) {
    match &stmt.kind {
        StmtKind::Let { ty, init, .. } => {
            if let Some(t) = ty { scan_ty_multi(t, generics, out); }
            if let Some(e) = init { scan_expr_tys_inner(e, generics, out); }
        }
        StmtKind::While { body, .. } => scan_block_tys_multi(body, generics, out),
        _ => {}
    }
}

fn scan_expr_tys_inner(e: &Expr, generics: &HashMap<String, Vec<String>>, out: &mut HashMap<String, Vec<Vec<String>>>) {
    match &e.kind {
        ExprKind::Block(b) => scan_block_tys_multi(b, generics, out),
        ExprKind::If { then_block, else_branch, .. } => {
            scan_block_tys_multi(then_block, generics, out);
            if let Some(e) = else_branch { scan_expr_tys_inner(e, generics, out); }
        }
        ExprKind::Call { args, .. } => {
            for a in args { scan_expr_tys_inner(a, generics, out); }
        }
        ExprKind::StructLit { fields, .. } => {
            for (_, v) in fields { scan_expr_tys_inner(v, generics, out); }
        }
        _ => {}
    }
}

#[allow(dead_code)]
fn rewrite_block_ty_annotations(block: &mut Block, spec_map: &HashMap<(String, Vec<String>), String>) {
    for stmt in &mut block.stmts { rewrite_stmt_ty_annotations(stmt, spec_map); }
    if let Some(tail) = &mut block.tail { rewrite_expr_ty_annotations(tail, spec_map); }
}

#[allow(dead_code)]
fn rewrite_stmt_ty_annotations(stmt: &mut Stmt, spec_map: &HashMap<(String, Vec<String>), String>) {
    match &mut stmt.kind {
        StmtKind::Let { ty: Some(t), .. } => rewrite_struct_paths_multi(t, spec_map),
        StmtKind::While { body, .. } => rewrite_block_ty_annotations(body, spec_map),
        _ => {}
    }
}

#[allow(dead_code)]
fn rewrite_expr_ty_annotations(e: &mut Expr, spec_map: &HashMap<(String, Vec<String>), String>) {
    match &mut e.kind {
        ExprKind::Block(b) => rewrite_block_ty_annotations(b, spec_map),
        ExprKind::If { then_block, else_branch, .. } => {
            rewrite_block_ty_annotations(then_block, spec_map);
            if let Some(e) = else_branch { rewrite_expr_ty_annotations(e, spec_map); }
        }
        _ => {}
    }
}
// ============================================================================
// D-3d: context-aware struct literal / body annotation rewriting
// ============================================================================

fn extract_struct_spec(ty: &Ty) -> Option<(String, String)> {
    if let TyKind::Path(segs) = &ty.kind {
        if segs.len() >= 2 {
            return Some((segs[0].clone(), segs[1].clone()));
        }
    }
    None
}

fn rewrite_body_ctx_multi(
    block: &mut Block,
    spec_map: &HashMap<(String, Vec<String>), String>,
    single_spec: &HashMap<String, String>,
) {
    for stmt in &mut block.stmts {
        rewrite_stmt_body_ctx(stmt, spec_map, single_spec);
    }
    if let Some(tail) = &mut block.tail {
        rewrite_expr_body_ctx(tail, spec_map, single_spec, None);
    }
}

fn rewrite_stmt_body_ctx(
    stmt: &mut Stmt,
    spec_map: &HashMap<(String, Vec<String>), String>,
    single_spec: &HashMap<String, String>,
) {
    match &mut stmt.kind {
        StmtKind::Let { ty, init, .. } => {
            let expected: Option<(String, String)> = ty
                .as_ref()
                .and_then(extract_struct_spec);
            if let Some(t) = ty.as_mut() {
                rewrite_struct_paths_multi(t, spec_map);
            }
            if let Some(e) = init.as_mut() {
                rewrite_expr_body_ctx(e, spec_map, single_spec, expected.as_ref());
            }
        }
        StmtKind::Assign { target, value } => {
            rewrite_expr_body_ctx(target, spec_map, single_spec, None);
            rewrite_expr_body_ctx(value, spec_map, single_spec, None);
        }
        StmtKind::Expr(e) => rewrite_expr_body_ctx(e, spec_map, single_spec, None),
        StmtKind::Return(Some(e)) | StmtKind::Break(Some(e)) => {
            rewrite_expr_body_ctx(e, spec_map, single_spec, None);
        }
        StmtKind::While { cond, body } => {
            rewrite_expr_body_ctx(cond, spec_map, single_spec, None);
            rewrite_body_ctx_multi(body, spec_map, single_spec);
        }
        _ => {}
    }
}

fn rewrite_expr_body_ctx(
    e: &mut Expr,
    spec_map: &HashMap<(String, Vec<String>), String>,
    single_spec: &HashMap<String, String>,
    expected: Option<&(String, String)>,
) {
    match &mut e.kind {
        ExprKind::StructLit { name, fields } => {
            let mut rewritten = false;
            if let Some(exp) = expected {
                if exp.0 == *name {
                    if let Some(spec) = spec_map.get(&(exp.0.clone(), vec![exp.1.clone()])) {
                        *name = spec.clone();
                        rewritten = true;
                    }
                }
            }
            if !rewritten {
                if let Some(spec) = single_spec.get(name.as_str()) {
                    *name = spec.clone();
                }
            }
            for (_, v) in fields.iter_mut() {
                rewrite_expr_body_ctx(v, spec_map, single_spec, None);
            }
        }
        ExprKind::Call { callee, args } => {
            rewrite_expr_body_ctx(callee, spec_map, single_spec, None);
            for a in args {
                rewrite_expr_body_ctx(a, spec_map, single_spec, None);
            }
        }
        ExprKind::Unary { expr, .. } => {
            rewrite_expr_body_ctx(expr, spec_map, single_spec, None);
        }
        ExprKind::Binary { left, right, .. } => {
            rewrite_expr_body_ctx(left, spec_map, single_spec, None);
            rewrite_expr_body_ctx(right, spec_map, single_spec, None);
        }
        ExprKind::Paren(i) => rewrite_expr_body_ctx(i, spec_map, single_spec, None),
        ExprKind::Field { object, .. } => {
            rewrite_expr_body_ctx(object, spec_map, single_spec, None);
        }
        ExprKind::Index { object, index } => {
            rewrite_expr_body_ctx(object, spec_map, single_spec, None);
            rewrite_expr_body_ctx(index, spec_map, single_spec, None);
        }
        ExprKind::Tuple(ts) | ExprKind::Array(ts) => {
            for e in ts {
                rewrite_expr_body_ctx(e, spec_map, single_spec, None);
            }
        }
        ExprKind::Block(b) => rewrite_body_ctx_multi(b, spec_map, single_spec),
        ExprKind::If { cond, then_block, else_branch } => {
            rewrite_expr_body_ctx(cond, spec_map, single_spec, None);
            rewrite_body_ctx_multi(then_block, spec_map, single_spec);
            if let Some(e) = else_branch {
                rewrite_expr_body_ctx(e, spec_map, single_spec, None);
            }
        }
        _ => {}
    }
}

// ============================================================================
// D-4d: trait-bound validation at call site
// ============================================================================

/// Validate that concrete types passed to generic fns implement all required
/// trait bounds. Runs BEFORE monomorphization (needs generic_params intact).
/// Returns semantic diagnostics on missing impls.
pub fn validate_generic_bounds(file: &File) -> Vec<Diagnostic> {
    use std::collections::HashSet;

    // Collect (type_name, trait_name) impls
    let mut trait_impls: HashSet<(String, String)> = HashSet::new();
    for item in &file.items {
        if let ItemKind::Impl(ib) = &item.kind {
            if let Some(t) = &ib.trait_name {
                trait_impls.insert((ib.type_name.clone(), t.clone()));
            }
        }
    }

    // Collect generic-fn required bounds per parameter index: fn_name -> Vec<(param_idx, bounds)>
    let mut generic_bounds: HashMap<String, Vec<(usize, Vec<String>)>> = HashMap::new();
    for item in &file.items {
        if let ItemKind::Fn(sig) = &item.kind {
            if !sig.generic_params.is_empty() {
                let mut per_param: Vec<(usize, Vec<String>)> = Vec::new();
                for (param_idx, (_, param_ty)) in sig.params.iter().enumerate() {
                    if let TyKind::Path(segs) = &param_ty.kind {
                        if segs.len() == 1 {
                            if let Some(gp) = sig.generic_params.iter().find(|g| g.name == segs[0]) {
                                if !gp.trait_bounds.is_empty() {
                                    per_param.push((param_idx, gp.trait_bounds.clone()));
                                }
                            }
                        }
                    }
                }
                if !per_param.is_empty() {
                    generic_bounds.insert(sig.name.clone(), per_param);
                }
            }
        }
    }

    if generic_bounds.is_empty() {
        return Vec::new();
    }

    let mut diags: Vec<Diagnostic> = Vec::new();
    for item in &file.items {
        if let ItemKind::Fn(sig) = &item.kind {
            let locals = collect_locals(sig);
            validate_block_bounds(&sig.body, &generic_bounds, &trait_impls, &locals, &mut diags);
        }
    }
    diags
}

fn validate_block_bounds(
    block: &Block,
    generic_bounds: &HashMap<String, Vec<(usize, Vec<String>)>>,
    trait_impls: &std::collections::HashSet<(String, String)>,
    locals: &HashMap<String, LitKind>,
    diags: &mut Vec<Diagnostic>,
) {
    for stmt in &block.stmts {
        validate_stmt_bounds(stmt, generic_bounds, trait_impls, locals, diags);
    }
    if let Some(t) = &block.tail {
        validate_expr_bounds(t, generic_bounds, trait_impls, locals, diags);
    }
}

fn validate_stmt_bounds(
    stmt: &Stmt,
    generic_bounds: &HashMap<String, Vec<(usize, Vec<String>)>>,
    trait_impls: &std::collections::HashSet<(String, String)>,
    locals: &HashMap<String, LitKind>,
    diags: &mut Vec<Diagnostic>,
) {
    match &stmt.kind {
        StmtKind::Let { init: Some(e), .. } => validate_expr_bounds(e, generic_bounds, trait_impls, locals, diags),
        StmtKind::Assign { target, value } => {
            validate_expr_bounds(target, generic_bounds, trait_impls, locals, diags);
            validate_expr_bounds(value, generic_bounds, trait_impls, locals, diags);
        }
        StmtKind::Expr(e) => validate_expr_bounds(e, generic_bounds, trait_impls, locals, diags),
        StmtKind::Return(Some(e)) | StmtKind::Break(Some(e)) => {
            validate_expr_bounds(e, generic_bounds, trait_impls, locals, diags)
        }
        StmtKind::While { cond, body } => {
            validate_expr_bounds(cond, generic_bounds, trait_impls, locals, diags);
            validate_block_bounds(body, generic_bounds, trait_impls, locals, diags);
        }
        _ => {}
    }
}

fn validate_expr_bounds(
    e: &Expr,
    generic_bounds: &HashMap<String, Vec<(usize, Vec<String>)>>,
    trait_impls: &std::collections::HashSet<(String, String)>,
    locals: &HashMap<String, LitKind>,
    diags: &mut Vec<Diagnostic>,
) {
    if let ExprKind::Call { callee, args } = &e.kind {
        if let ExprKind::Path(segs) = &callee.kind {
            if segs.len() == 1 && !args.is_empty() {
                if let Some(param_bounds) = generic_bounds.get(&segs[0]) {
                    for (param_idx, required_traits) in param_bounds {
                        if let Some(arg) = args.get(*param_idx) {
                            if let Some(actual) = arg_to_litkind(arg, locals) {
                                let concrete = actual.suffix();
                                for bound in required_traits {
                                    if !trait_impls.contains(&(concrete.clone(), bound.clone())) {
                                        diags.push(Diagnostic::error(
                                            format!(
                                                "type `{}` does not implement trait `{}` (required by `{}`)",
                                                concrete, bound, segs[0]
                                            ),
                                            arg.span,
                                        ));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        validate_expr_bounds(callee, generic_bounds, trait_impls, locals, diags);
        for a in args {
            validate_expr_bounds(a, generic_bounds, trait_impls, locals, diags);
        }
        return;
    }
    match &e.kind {        ExprKind::Unary { expr, .. } => validate_expr_bounds(expr, generic_bounds, trait_impls, locals, diags),
        ExprKind::Binary { left, right, .. } => {
            validate_expr_bounds(left, generic_bounds, trait_impls, locals, diags);
            validate_expr_bounds(right, generic_bounds, trait_impls, locals, diags);
        }
        ExprKind::Paren(inner) => validate_expr_bounds(inner, generic_bounds, trait_impls, locals, diags),
        ExprKind::Field { object, .. } => validate_expr_bounds(object, generic_bounds, trait_impls, locals, diags),
        ExprKind::Index { object, index } => {
            validate_expr_bounds(object, generic_bounds, trait_impls, locals, diags);
            validate_expr_bounds(index, generic_bounds, trait_impls, locals, diags);
        }
        ExprKind::If { cond, then_block, else_branch } => {
            validate_expr_bounds(cond, generic_bounds, trait_impls, locals, diags);
            validate_block_bounds(then_block, generic_bounds, trait_impls, locals, diags);
            if let Some(eb) = else_branch {
                validate_expr_bounds(eb, generic_bounds, trait_impls, locals, diags);
            }
        }
        ExprKind::Block(b) => validate_block_bounds(b, generic_bounds, trait_impls, locals, diags),
        ExprKind::StructLit { fields, .. } => {
            for (_, v) in fields {
                validate_expr_bounds(v, generic_bounds, trait_impls, locals, diags);
            }
        }
        _ => {}
    }
}
// ============================================================================
// B.1.1: generic enum specialization (prepend + keep original)
//
// Differences from specialize_generic_structs:
//   - Multi-param (Result<T, E> vs struct's single <T>)
//   - PREPEND specializations (sema Pass 2 iterates in item order; the
//     specialized enum must register before any fn sig references it)
//   - KEEP original generic enum (constructors `Result::Ok(x)` still
//     reference base `Result`; contextualization is B.1.2)
//   - Rewrite ONLY fn signature types (bodies come in B.1.2/B.1.3)
// ============================================================================

pub fn specialize_generic_enums(file: &File) -> std::borrow::Cow<'_, File> {
    if !file.items.iter().any(|item| matches!(&item.kind, ItemKind::Enum(ed) if !ed.generic_params.is_empty())) {
        return std::borrow::Cow::Borrowed(file);
    }
    let mut generic_enums: HashMap<String, Vec<String>> = HashMap::new();
    for item in &file.items {
        if let ItemKind::Enum(ed) = &item.kind {
            if !ed.generic_params.is_empty() {
                generic_enums.insert(
                    ed.name.clone(),
                    ed.generic_params.iter().map(|p| p.name.clone()).collect(),
                );
            }
        }
    }

    let mut instantiations: HashMap<String, Vec<Vec<String>>> = HashMap::new();
    for item in &file.items {
        if let ItemKind::Fn(sig) = &item.kind {
            for (_, ty) in &sig.params {
                scan_ty_enum_multi(ty, &generic_enums, &mut instantiations);
            }
            if let Some(ret) = &sig.ret {
                scan_ty_enum_multi(ret, &generic_enums, &mut instantiations);
            }
            scan_block_enum_lets(&sig.body, &generic_enums, &mut instantiations);
        }
    }

    let mut prepended: Vec<Item> = Vec::new();
    let mut spec_map: HashMap<(String, Vec<String>), String> = HashMap::new();

    for item in &file.items {
        if let ItemKind::Enum(ed) = &item.kind {
            if let Some(params) = generic_enums.get(&ed.name) {
                if let Some(concretes_list) = instantiations.get(&ed.name) {
                    let mut seen: Vec<Vec<String>> = Vec::new();
                    for concrete_args in concretes_list {
                        if concrete_args.len() != params.len() {
                            continue;
                        }
                        if seen.contains(concrete_args) {
                            continue;
                        }
                        seen.push(concrete_args.clone());
                        let new_name = format!("{}_{}", ed.name, concrete_args.join("_"));
                        let new_ed = specialize_enum_def(ed, params, concrete_args, &new_name);
                        prepended.push(Item {
                            kind: ItemKind::Enum(new_ed),
                            is_pub: item.is_pub,
                            source_module: item.source_module.clone(),
                            span: item.span,
                        });
                        spec_map.insert((ed.name.clone(), concrete_args.clone()), new_name);
                    }
                }
            }
        }
    }

    if prepended.is_empty() {
        return std::borrow::Cow::Borrowed(file);
    }

    // Prepend specializations, then append all original items (KEPT)
    let mut new_items: Vec<Item> = prepended;
    for item in &file.items {
        new_items.push(item.clone());
    }

    // Rewrite fn-signature and local let-annotation types
    for item in &mut new_items {
        if let ItemKind::Fn(sig) = &mut item.kind {
            for (_, ty) in &mut sig.params {
                rewrite_enum_paths(ty, &spec_map);
            }
            if let Some(ret) = &mut sig.ret {
                rewrite_enum_paths(ret, &spec_map);
            }
            rewrite_block_enum_lets(&mut sig.body, &spec_map);
        }
    }

    // B.1.3b: build single-spec map — base enum -> specialized name, only
    // when exactly one specialization exists for that base in this file.
    // Multi-spec cases (Result<int,string> AND Result<float,int>) become
    // ambiguous here; those remain unresolved (B.2 territory). For the
    // single-spec case we can rewrite body references unambiguously.
    let mut single_spec_map: HashMap<String, String> = HashMap::new();
    let mut multi_spec: Vec<String> = Vec::new();
    for ((base, _concrete), spec_name) in &spec_map {
        if multi_spec.contains(base) { continue; }
        match single_spec_map.get(base) {
            None => {
                single_spec_map.insert(base.clone(), spec_name.clone());
            }
            Some(existing) if existing == spec_name => {}
            Some(_) => {
                multi_spec.push(base.clone());
                single_spec_map.remove(base);
            }
        }
    }

    if !single_spec_map.is_empty() {
        for item in &mut new_items {
            if let ItemKind::Fn(sig) = &mut item.kind {
                rewrite_enum_body_refs(&mut sig.body, &single_spec_map);
            }
        }
    }

    let single_done = File { items: new_items, span: file.span };
    match specialize_multi_param_generic_fns(&single_done) {
        std::borrow::Cow::Borrowed(_) => std::borrow::Cow::Owned(single_done),
        std::borrow::Cow::Owned(multi_done) => std::borrow::Cow::Owned(multi_done),
    }
}

fn scan_block_enum_lets(
    block: &crate::ast::Block,
    generic_enums: &HashMap<String, Vec<String>>,
    instantiations: &mut HashMap<String, Vec<Vec<String>>>,
) {
    for stmt in &block.stmts {
        match &stmt.kind {
            StmtKind::Let { ty: Some(lty), .. } => {
                scan_ty_enum_multi(lty, generic_enums, instantiations);
            }
            StmtKind::While { body, .. } => {
                scan_block_enum_lets(body, generic_enums, instantiations);
            }
            _ => {}
        }
    }
}

fn rewrite_block_enum_lets(
    block: &mut crate::ast::Block,
    spec_map: &HashMap<(String, Vec<String>), String>,
) {
    for stmt in &mut block.stmts {
        match &mut stmt.kind {
            StmtKind::Let { ty: Some(lty), .. } => {
                rewrite_enum_paths(lty, spec_map);
            }
            StmtKind::While { body, .. } => {
                rewrite_block_enum_lets(body, spec_map);
            }
            _ => {}
        }
    }
}

// B.1.3b: walk a Block, rewriting constructor call paths and match pattern
// enum_name fields from base name to specialized name.
fn rewrite_enum_body_refs(block: &mut crate::ast::Block, single_spec: &HashMap<String, String>) {
    for stmt in &mut block.stmts {
        rewrite_enum_stmt_refs(stmt, single_spec);
    }
    if let Some(tail) = &mut block.tail {
        rewrite_enum_expr_refs(tail, single_spec);
    }
}

fn rewrite_enum_stmt_refs(stmt: &mut crate::ast::Stmt, single_spec: &HashMap<String, String>) {
    use crate::ast::StmtKind;
    match &mut stmt.kind {
        StmtKind::Let { init: Some(e), .. } => rewrite_enum_expr_refs(e, single_spec),
        StmtKind::Assign { value, .. } => rewrite_enum_expr_refs(value, single_spec),
        StmtKind::Expr(e) => rewrite_enum_expr_refs(e, single_spec),
        StmtKind::Return(Some(e)) | StmtKind::Break(Some(e)) => {
            rewrite_enum_expr_refs(e, single_spec);
        }
        StmtKind::While { cond, body } => {
            rewrite_enum_expr_refs(cond, single_spec);
            rewrite_enum_body_refs(body, single_spec);
        }
        StmtKind::ForRange { start, end, body, .. } => {
            rewrite_enum_expr_refs(start, single_spec);
            rewrite_enum_expr_refs(end, single_spec);
            rewrite_enum_body_refs(body, single_spec);
        }
        _ => {}
    }
}

fn rewrite_enum_expr_refs(expr: &mut crate::ast::Expr, single_spec: &HashMap<String, String>) {
    use crate::ast::{ExprKind, Pattern};
    match &mut expr.kind {
        ExprKind::Call { callee, args } => {
            rewrite_enum_expr_refs(callee, single_spec);
            for a in args { rewrite_enum_expr_refs(a, single_spec); }
            if let ExprKind::Path(segs) = &mut callee.kind {
                if segs.len() == 2 {
                    if let Some(spec_name) = single_spec.get(&segs[0]) {
                        let spec = spec_name.clone();
                        segs[0] = spec;
                    }
                }
            }
        }
        ExprKind::Binary { left, right, .. } => {
            rewrite_enum_expr_refs(left, single_spec);
            rewrite_enum_expr_refs(right, single_spec);
        }
        ExprKind::Unary { expr, .. } => rewrite_enum_expr_refs(expr, single_spec),
        ExprKind::Paren(inner) => rewrite_enum_expr_refs(inner, single_spec),
        ExprKind::Field { object, .. } => rewrite_enum_expr_refs(object, single_spec),
        ExprKind::Index { object, index } => {
            rewrite_enum_expr_refs(object, single_spec);
            rewrite_enum_expr_refs(index, single_spec);
        }
        ExprKind::Tuple(items) | ExprKind::Array(items) => {
            for i in items { rewrite_enum_expr_refs(i, single_spec); }
        }
        ExprKind::Cast { expr, .. } => rewrite_enum_expr_refs(expr, single_spec),
        ExprKind::Try { inner } => rewrite_enum_expr_refs(inner, single_spec),
        ExprKind::Await { inner } => rewrite_enum_expr_refs(inner, single_spec),
        ExprKind::Block(b) => rewrite_enum_body_refs(b, single_spec),
        ExprKind::If { cond, then_block, else_branch } => {
            rewrite_enum_expr_refs(cond, single_spec);
            rewrite_enum_body_refs(then_block, single_spec);
            if let Some(eb) = else_branch { rewrite_enum_expr_refs(eb, single_spec); }
        }
        ExprKind::StructLit { fields, .. } => {
            for (_, v) in fields { rewrite_enum_expr_refs(v, single_spec); }
        }
        ExprKind::Match { scrutinee, arms } => {
            rewrite_enum_expr_refs(scrutinee, single_spec);
            for arm in arms {
                if let Pattern::EnumVariant { enum_name, .. } = &mut arm.pattern {
                    if let Some(spec_name) = single_spec.get(enum_name) {
                        let spec = spec_name.clone();
                        *enum_name = spec;
                    }
                }
                if let Some(g) = &mut arm.guard { rewrite_enum_expr_refs(g, single_spec); }
                rewrite_enum_expr_refs(&mut arm.body, single_spec);
            }
        }
        _ => {}
    }
}

fn specialize_enum_def(
    ed: &crate::ast::EnumDef,
    params: &[String],
    concretes: &[String],
    new_name: &str,
) -> crate::ast::EnumDef {
    let concrete_tys: Vec<Ty> = concretes
        .iter()
        .map(|c| Ty::new(TyKind::Path(vec![c.clone()]), Span::dummy()))
        .collect();
    crate::ast::EnumDef {
        name: new_name.to_string(),
        lifetimes: Vec::new(),
        generic_params: Vec::new(),
        variants: ed
            .variants
            .iter()
            .map(|v| crate::ast::Variant {
                name: v.name.clone(),
                payload: v
                    .payload
                    .iter()
                    .map(|ty| substitute_multi_ty(ty, params, &concrete_tys))
                    .collect(),
                span: v.span,
            })
            .collect(),
    }
}

fn substitute_multi_ty(ty: &Ty, params: &[String], concretes: &[Ty]) -> Ty {
    let mut result = ty.clone();
    for (p, c) in params.iter().zip(concretes.iter()) {
        result = substitute_ty(&result, p, c);
    }
    result
}

fn rewrite_enum_paths(ty: &mut Ty, spec_map: &HashMap<(String, Vec<String>), String>) {
    if let TyKind::Path(segs) = &mut ty.kind {
        if segs.len() >= 2 {
            let key = (segs[0].clone(), segs[1..].to_vec());
            if let Some(new_name) = spec_map.get(&key) {
                let nn = new_name.clone();
                segs.clear();
                segs.push(nn);
            }
        }
    }
    match &mut ty.kind {
        TyKind::Tensor { elem: inner, .. } | TyKind::Array(inner, _) | TyKind::Ptr(inner) | TyKind::ConstPtr(inner) => rewrite_enum_paths(inner, spec_map),
        TyKind::Ref { inner, .. } => rewrite_enum_paths(inner, spec_map),
        TyKind::Tuple(tys) => {
            for t in tys {
                rewrite_enum_paths(t, spec_map);
            }
        }
        TyKind::Fn { params, ret } => {
            for p in params {
                rewrite_enum_paths(p, spec_map);
            }
            rewrite_enum_paths(ret, spec_map);
        }
        _ => {}
    }
}

fn scan_ty_enum_multi(
    ty: &Ty,
    generics: &HashMap<String, Vec<String>>,
    out: &mut HashMap<String, Vec<Vec<String>>>,
) {
    if let TyKind::Path(segs) = &ty.kind {
        if segs.len() >= 2 && generics.contains_key(&segs[0]) {
            out.entry(segs[0].clone())
                .or_default()
                .push(segs[1..].to_vec());
        }
    }
    match &ty.kind {
        TyKind::Tensor { elem: inner, .. } | TyKind::Array(inner, _) | TyKind::Ptr(inner) | TyKind::ConstPtr(inner) => scan_ty_enum_multi(inner, generics, out),
        TyKind::Ref { inner, .. } => scan_ty_enum_multi(inner, generics, out),
        TyKind::Tuple(tys) => {
            for t in tys {
                scan_ty_enum_multi(t, generics, out);
            }
        }
        TyKind::Fn { params, ret } => {
            for p in params {
                scan_ty_enum_multi(p, generics, out);
            }
            scan_ty_enum_multi(ret, generics, out);
        }
        _ => {}
    }
}

#[cfg(test)]
mod hrtb_fn_monomorph_tests {
    #[test]
    fn hrtb_fn_monomorph_runtime_end_to_end() {
        use std::fs;
        use std::process::Command;

        let dir = std::env::temp_dir().join(format!(
            "aster_hrtb_mono_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let src = r#"
fn double_ref(x: &int) -> int {
    return *x * 2;
}

fn apply<F: for<'a> Fn(&'a int) -> int>(f: F, v: int) -> int {
    return f(&v);
}

fn main() -> int {
    let a = apply(double_ref, 21);
    let b = apply(|x: &int| -> int { return *x + 10; }, 32);
    if a == 42 && b == 42 {
        return 0;
    }
    return 1;
}
"#;
        let ast_path = dir.join("main.ast");
        fs::write(&ast_path, src).unwrap();

        let file = crate::loader::load_with_mods(src, &ast_path).expect("load");
        crate::sema::check(&file).expect("sema check");
        let c_code = crate::codegen::emit_c(&file).expect("emit_c");

        assert!(
            c_code.contains("apply_fn_ref_int_to_int"),
            "expected specialized HRTB Fn symbol in C output:\n{}",
            c_code
        );

        let c_path = dir.join("out.c");
        let exe_path = dir.join(if cfg!(windows) { "out.exe" } else { "out" });
        fs::write(&c_path, &c_code).unwrap();

        let cc = Command::new("gcc")
            .arg(&c_path)
            .arg("-o")
            .arg(&exe_path)
            .output()
            .expect("invoke gcc");
        assert!(
            cc.status.success(),
            "gcc failed: {}\nC:\n{}",
            String::from_utf8_lossy(&cc.stderr),
            c_code
        );

        let run = Command::new(&exe_path).output().expect("run binary");
        assert!(
            run.status.success(),
            "runtime binary exited with {:?}; expected 0",
            run.status.code()
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn capturing_hrtb_fn_monomorph_runtime_end_to_end() {
        use std::process::Command;

        let src = r#"
fn apply_cap<F: for<'a> Fn(&'a int) -> int>(f: F, v: int) -> int {
    return f(&v);
}

fn main() -> int {
    let factor = 3;
    let offset = 2;
    let r1: int = apply_cap(|x: &int| -> int { return *x * factor + offset; }, 10);
    let r2: int = apply_cap(|x: &int| -> int { return *x + factor; }, 7);
    if r1 == 32 && r2 == 10 {
        return 0;
    }
    return 1;
}
"#;
        let file = crate::parser::parse_source(src).expect("parse should succeed");
        let mono = super::specialize_generic_fns(&file);
        let c_code = crate::codegen::c::emit_c(&mono).expect("emit_c should succeed");

        let tmp_dir = std::env::temp_dir().join("aster_cap_hrtb_e2e");
        std::fs::create_dir_all(&tmp_dir).expect("create temp dir");
        let c_path = tmp_dir.join("cap_hrtb_e2e.c");
        let exe_path = tmp_dir.join("cap_hrtb_e2e.exe");
        std::fs::write(&c_path, &c_code).expect("write generated C");

        let status = Command::new("gcc")
            .args([c_path.to_str().unwrap(), "-o", exe_path.to_str().unwrap()])
            .status()
            .expect("gcc should be available");
        assert!(status.success(), "gcc failed on generated C:\n{}", c_code);

        let run = Command::new(&exe_path)
            .status()
            .expect("run compiled binary");
        assert_eq!(run.code(), Some(0), "expected exit code 0 for (10*3+2)==32 and (7+3)==10");
    }

    #[test]
    fn capturing_hrtb_fn_monomorph_llvm_end_to_end() {
        use std::process::Command;

        let src = r#"
fn apply_cap<F: for<'a> Fn(&'a int) -> int>(f: F, v: int) -> int {
    return f(&v);
}

fn main() -> int {
    let factor = 3;
    let offset = 2;
    let scale = |x: &int| -> int { (*x) * factor + offset };
    let r1 = apply_cap(scale, 5);
    let r2 = apply_cap(|y: &int| -> int { (*y) + factor }, 10);
    if r1 == 17 && r2 == 13 {
        return 0;
    }
    return 1;
}
"#;
        let file = crate::parser::parse_source(src).expect("parse should succeed");
        let file = super::specialize_generic_fns(&file);
        let ll = crate::codegen::llvm_text::emit_llvm(&file).expect("llvm emit should succeed");

        assert!(
            ll.contains("@__closure_0_trampoline") && ll.contains("@__closure_1_trampoline"),
            "expected synthesized LLVM closure trampolines in:\n{ll}"
        );
        assert!(
            ll.contains("define i64 @aster_call_capfn_"),
            "expected aster_call_capfn_* indirect call wrapper in:\n{ll}"
        );

        let Ok(clang_check) = Command::new("clang").arg("--version").output() else {
            return;
        };
        if !clang_check.status.success() {
            return;
        }

        let tmp = std::env::temp_dir();
        let ll_path = tmp.join("aster_hrtb_capfn_llvm_test.ll");
        let exe_path = tmp.join(if cfg!(windows) {
            "aster_hrtb_capfn_llvm_test.exe"
        } else {
            "aster_hrtb_capfn_llvm_test"
        });
        std::fs::write(&ll_path, &ll).expect("write .ll file");

        let compile = Command::new("clang")
            .args([
                "-Wno-override-module",
                ll_path.to_str().unwrap(),
                "-o",
                exe_path.to_str().unwrap(),
            ])
            .output()
            .expect("invoke clang");
        assert!(
            compile.status.success(),
            "clang failed to compile generated LLVM IR:\n{}\nIR:\n{}",
            String::from_utf8_lossy(&compile.stderr),
            ll
        );

        let run = Command::new(&exe_path).output().expect("run compiled binary");
        let _ = std::fs::remove_file(&ll_path);
        let _ = std::fs::remove_file(&exe_path);
        assert!(
            run.status.success(),
            "compiled LLVM binary exited with {:?} (expected 0)",
            run.status.code()
        );
    }

    #[test]
    fn capturing_hrtb_fnmut_llvm_end_to_end() {
        use std::process::Command;

        let src = r#"
fn repeat_apply<F: for<'a> FnMut(&'a int) -> int>(f: F, n: int) -> int {
    let mut i = 0;
    let mut last = 0;
    while i < n {
        last = f(&i);
        i = i + 1;
    }
    return last;
}

fn main() -> int {
    let mut total = 0;
    let step = 5;
    let last = repeat_apply(|x: &int| -> int {
        total = total + *x + step;
        return total;
    }, 3);
    if total == 18 && last == 18 {
        return 0;
    }
    return 1;
}
"#;
        let file = crate::parser::parse_source(src).expect("parse should succeed");
        let file = super::specialize_generic_fns(&file);
        let ll = crate::codegen::llvm_text::emit_llvm(&file).expect("llvm emit should succeed");

        let Ok(clang_check) = Command::new("clang").arg("--version").output() else {
            return;
        };
        if !clang_check.status.success() {
            return;
        }

        let tmp = std::env::temp_dir();
        let ll_path = tmp.join("aster_hrtb_fnmut_llvm_test.ll");
        let exe_path = tmp.join(if cfg!(windows) {
            "aster_hrtb_fnmut_llvm_test.exe"
        } else {
            "aster_hrtb_fnmut_llvm_test"
        });
        std::fs::write(&ll_path, &ll).expect("write .ll file");

        let compile = Command::new("clang")
            .args([
                "-Wno-override-module",
                ll_path.to_str().unwrap(),
                "-o",
                exe_path.to_str().unwrap(),
            ])
            .output()
            .expect("invoke clang");
        assert!(
            compile.status.success(),
            "clang failed on FnMut LLVM IR:\n{}\nIR:\n{}",
            String::from_utf8_lossy(&compile.stderr),
            ll
        );

        let run = Command::new(&exe_path).output().expect("run compiled binary");
        let _ = std::fs::remove_file(&ll_path);
        let _ = std::fs::remove_file(&exe_path);
        assert!(
            run.status.success(),
            "compiled FnMut LLVM binary exited with {:?} (expected 0)",
            run.status.code()
        );
    }

    #[test]
    fn capturing_hrtb_fn_monomorph_wasm_end_to_end() {
        let src = r#"
fn apply_cap<F: for<'a> Fn(&'a int) -> int>(f: F, v: int) -> int {
    return f(&v);
}

fn repeat_apply<F: for<'a> FnMut(&'a int) -> int>(f: F, n: int) -> int {
    let mut i = 0;
    let mut last = 0;
    while i < n {
        last = f(&i);
        i = i + 1;
    }
    return last;
}

fn main() -> int {
    let factor = 3;
    let offset = 2;
    let scale = |x: &int| -> int { (*x) * factor + offset };
    let r1 = apply_cap(scale, 5);

    let mut total = 0;
    let step = 5;
    let r2 = repeat_apply(|y: &int| -> int {
        total = total + *y + step;
        return total;
    }, 3);

    if r1 == 17 && r2 == 18 && total == 18 {
        return 0;
    }
    return 1;
}
"#;
        let file = crate::parser::parse_source(src).expect("parse should succeed");
        let file = super::specialize_generic_fns(&file);
        let wat = crate::codegen::wasm::emit_wasm(&file).expect("wasm emit should succeed");

        assert!(
            wat.contains("(func $__closure_0") && wat.contains("(func $__closure_1"),
            "expected synthesized WASM closure functions in:\n{wat}"
        );
        assert!(
            wat.contains("(table 2 funcref)") && wat.contains("(elem (i32.const 0) $__closure_0 $__closure_1)"),
            "expected funcref table and elem segment in:\n{wat}"
        );
        assert!(
            wat.contains("(call_indirect"),
            "expected call_indirect inside aster_call_capfn_* wrapper in:\n{wat}"
        );
    }
}

// ============================================================================
// Multi-parameter generic function monomorphization (<A, B>)
// ============================================================================

fn specialize_multi_param_generic_fns(file: &File) -> std::borrow::Cow<'_, File> {
    let mut multi_fns: HashMap<String, Vec<String>> = HashMap::new();
    for item in &file.items {
        if let ItemKind::Fn(sig) = &item.kind {
            if sig.generic_params.len() > 1 && !sig.params.is_empty() {
                let gparams: Vec<String> = sig.generic_params.iter().map(|g| g.name.clone()).collect();
                let uses_any = sig.params.iter().any(|(_, ty)| {
                    matches!(&ty.kind, TyKind::Path(segs) if segs.len() == 1 && gparams.contains(&segs[0]))
                });
                if uses_any {
                    multi_fns.insert(sig.name.clone(), gparams);
                }
            }
        }
    }

    if multi_fns.is_empty() {
        return std::borrow::Cow::Borrowed(file);
    }

    let mut calls: HashMap<String, Vec<Vec<LitKind>>> = HashMap::new();
    let mut called_names: std::collections::HashSet<String> = std::collections::HashSet::new();
    let empty_top: HashMap<String, LitKind> = HashMap::new();
    let empty_known: std::collections::HashSet<String> = std::collections::HashSet::new();

    for item in &file.items {
        if let ItemKind::Fn(sig) = &item.kind {
            let mut locals = collect_locals_with_known_fns(sig, &empty_top, &empty_known);
            collect_struct_field_kinds(sig, file, &mut locals);
            walk_block_multi_fn_calls(&sig.body, file, &multi_fns, &locals, &mut calls, &mut called_names);
        }
    }

    let mut new_items: Vec<Item> = Vec::with_capacity(file.items.len() + 4);
    let mut spec_map: HashMap<(String, Vec<LitKind>), String> = HashMap::new();

    for item in &file.items {
        if let ItemKind::Fn(sig) = &item.kind {
            if let Some(gparams) = multi_fns.get(&sig.name) {
                let mut specialized_any = false;
                if let Some(arg_lists) = calls.get(&sig.name) {
                    let mut seen: Vec<Vec<LitKind>> = Vec::new();
                    for kinds in arg_lists {
                        if kinds.len() != gparams.len() || seen.contains(kinds) {
                            continue;
                        }
                        seen.push(kinds.clone());
                        let suffixes: Vec<String> = kinds.iter().map(|k| k.suffix()).collect();
                        let new_name = format!("{}_{}", sig.name, suffixes.join("_"));

                        let mut cur_sig = sig.clone();
                        for (gp, k) in gparams.iter().zip(kinds.iter()) {
                            cur_sig = specialize_sig(&cur_sig, gp, k.clone(), &new_name);
                        }
                        cur_sig.generic_params = Vec::new();

                        new_items.push(Item {
                            source_module: item.source_module.clone(),
                            is_pub: item.is_pub,
                            kind: ItemKind::Fn(cur_sig),
                            span: item.span,
                        });
                        spec_map.insert((sig.name.clone(), kinds.clone()), new_name);
                        specialized_any = true;
                    }
                }
                if !specialized_any && called_names.contains(&sig.name) {
                    new_items.push(item.clone());
                }
                continue;
            }
        }
        new_items.push(item.clone());
    }

    let mut out_file = File {
        items: new_items,
        span: file.span,
    };
    let snapshot = out_file.clone();
    for item in &mut out_file.items {
        if let ItemKind::Fn(sig) = &mut item.kind {
            let mut locals = collect_locals_with_known_fns(sig, &empty_top, &empty_known);
            collect_struct_field_kinds(sig, &snapshot, &mut locals);
            rewrite_block_multi_fn_calls(&mut sig.body, &multi_fns, &locals, &spec_map);
        }
    }

    std::borrow::Cow::Owned(out_file)
}

fn infer_multi_call_kinds(
    sig: &FnSig,
    gparams: &[String],
    args: &[Expr],
    locals: &HashMap<String, LitKind>,
) -> Option<Vec<LitKind>> {
    if sig.params.len() != args.len() {
        return None;
    }
    let mut resolved: HashMap<String, LitKind> = HashMap::new();
    for ((_, param_ty), arg_expr) in sig.params.iter().zip(args.iter()) {
        if let TyKind::Path(segs) = &param_ty.kind {
            if segs.len() == 1 && gparams.contains(&segs[0]) {
                let kind = infer_simple_arg_kind(arg_expr, locals)?;
                if let Some(prev) = resolved.get(&segs[0]) {
                    if prev != &kind {
                        return None;
                    }
                } else {
                    resolved.insert(segs[0].clone(), kind);
                }
            }
        }
    }
    let mut out = Vec::with_capacity(gparams.len());
    for gp in gparams {
        out.push(resolved.get(gp)?.clone());
    }
    Some(out)
}

fn infer_simple_arg_kind(expr: &Expr, locals: &HashMap<String, LitKind>) -> Option<LitKind> {
    match &expr.kind {
        ExprKind::Lit(lit) => match lit {
            Lit::Int(_) => Some(LitKind::Int),
            Lit::Float(_) => Some(LitKind::Float),
            Lit::Bool(_) => Some(LitKind::Bool),
            Lit::Str(_) => Some(LitKind::Str),
            _ => None,
        },
        ExprKind::Path(segs) if segs.len() == 1 => locals.get(&segs[0]).cloned(),
        ExprKind::Field { object, name } => {
            if let ExprKind::Path(segs) = &object.kind {
                if segs.len() == 1 {
                    return locals.get(&format!("{}.{}", segs[0], name)).cloned();
                }
            }
            None
        }
        ExprKind::Paren(inner) => infer_simple_arg_kind(inner, locals),
        ExprKind::Unary { expr: inner, .. } => infer_simple_arg_kind(inner, locals),
        _ => None,
    }
}

fn walk_block_multi_fn_calls(
    block: &Block,
    file: &File,
    multi_fns: &HashMap<String, Vec<String>>,
    locals: &HashMap<String, LitKind>,
    calls: &mut HashMap<String, Vec<Vec<LitKind>>>,
    called_names: &mut std::collections::HashSet<String>,
) {
    for stmt in &block.stmts {
        match &stmt.kind {
            StmtKind::Expr(e) | StmtKind::Return(Some(e)) | StmtKind::Break(Some(e)) => {
                walk_expr_multi_fn_calls(e, file, multi_fns, locals, calls, called_names);
            }
            StmtKind::Let { init: Some(e), .. } => {
                walk_expr_multi_fn_calls(e, file, multi_fns, locals, calls, called_names);
            }
            StmtKind::Assign { target, value } => {
                walk_expr_multi_fn_calls(target, file, multi_fns, locals, calls, called_names);
                walk_expr_multi_fn_calls(value, file, multi_fns, locals, calls, called_names);
            }
            StmtKind::While { cond, body } => {
                walk_expr_multi_fn_calls(cond, file, multi_fns, locals, calls, called_names);
                walk_block_multi_fn_calls(body, file, multi_fns, locals, calls, called_names);
            }
            _ => {}
        }
    }
    if let Some(tail) = &block.tail {
        walk_expr_multi_fn_calls(tail, file, multi_fns, locals, calls, called_names);
    }
}

fn walk_expr_multi_fn_calls(
    expr: &Expr,
    file: &File,
    multi_fns: &HashMap<String, Vec<String>>,
    locals: &HashMap<String, LitKind>,
    calls: &mut HashMap<String, Vec<Vec<LitKind>>>,
    called_names: &mut std::collections::HashSet<String>,
) {
    match &expr.kind {
        ExprKind::Call { callee, args } => {
            if let ExprKind::Path(segs) = &callee.kind {
                if segs.len() == 1 {
                    if let Some(gparams) = multi_fns.get(&segs[0]) {
                        called_names.insert(segs[0].clone());
                        if let Some(sig) = file.items.iter().find_map(|it| match &it.kind {
                            ItemKind::Fn(s) if s.name == segs[0] => Some(s),
                            _ => None,
                        }) {
                            if let Some(kinds) = infer_multi_call_kinds(sig, gparams, args, locals) {
                                calls.entry(segs[0].clone()).or_default().push(kinds);
                            }
                        }
                    }
                }
            }
            walk_expr_multi_fn_calls(callee, file, multi_fns, locals, calls, called_names);
            for a in args {
                walk_expr_multi_fn_calls(a, file, multi_fns, locals, calls, called_names);
            }
        }
        ExprKind::Paren(inner) | ExprKind::Unary { expr: inner, .. } | ExprKind::Field { object: inner, .. } => {
            walk_expr_multi_fn_calls(inner, file, multi_fns, locals, calls, called_names);
        }
        ExprKind::Binary { left, right, .. } => {
            walk_expr_multi_fn_calls(left, file, multi_fns, locals, calls, called_names);
            walk_expr_multi_fn_calls(right, file, multi_fns, locals, calls, called_names);
        }
        ExprKind::Index { object, index } => {
            walk_expr_multi_fn_calls(object, file, multi_fns, locals, calls, called_names);
            walk_expr_multi_fn_calls(index, file, multi_fns, locals, calls, called_names);
        }
        ExprKind::If { cond, then_block, else_branch } => {
            walk_expr_multi_fn_calls(cond, file, multi_fns, locals, calls, called_names);
            walk_block_multi_fn_calls(then_block, file, multi_fns, locals, calls, called_names);
            if let Some(eb) = else_branch {
                walk_expr_multi_fn_calls(eb, file, multi_fns, locals, calls, called_names);
            }
        }
        ExprKind::Block(b) => walk_block_multi_fn_calls(b, file, multi_fns, locals, calls, called_names),
        _ => {}
    }
}

fn rewrite_block_multi_fn_calls(
    block: &mut Block,
    multi_fns: &HashMap<String, Vec<String>>,
    locals: &HashMap<String, LitKind>,
    spec_map: &HashMap<(String, Vec<LitKind>), String>,
) {
    for stmt in &mut block.stmts {
        match &mut stmt.kind {
            StmtKind::Expr(e) | StmtKind::Return(Some(e)) | StmtKind::Break(Some(e)) => {
                rewrite_expr_multi_fn_calls(e, multi_fns, locals, spec_map);
            }
            StmtKind::Let { init: Some(e), .. } => {
                rewrite_expr_multi_fn_calls(e, multi_fns, locals, spec_map);
            }
            StmtKind::Assign { target, value } => {
                rewrite_expr_multi_fn_calls(target, multi_fns, locals, spec_map);
                rewrite_expr_multi_fn_calls(value, multi_fns, locals, spec_map);
            }
            StmtKind::While { cond, body } => {
                rewrite_expr_multi_fn_calls(cond, multi_fns, locals, spec_map);
                rewrite_block_multi_fn_calls(body, multi_fns, locals, spec_map);
            }
            _ => {}
        }
    }
    if let Some(tail) = &mut block.tail {
        rewrite_expr_multi_fn_calls(tail, multi_fns, locals, spec_map);
    }
}

fn rewrite_expr_multi_fn_calls(
    expr: &mut Expr,
    multi_fns: &HashMap<String, Vec<String>>,
    locals: &HashMap<String, LitKind>,
    spec_map: &HashMap<(String, Vec<LitKind>), String>,
) {
    match &mut expr.kind {
        ExprKind::Call { callee, args } => {
            for a in args.iter_mut() {
                rewrite_expr_multi_fn_calls(a, multi_fns, locals, spec_map);
            }
            if let ExprKind::Path(segs) = &mut callee.kind {
                if segs.len() == 1 {
                    let fname = segs[0].clone();
                    if let Some(gparams) = multi_fns.get(&fname) {
                        // Match any specialized entry whose suffix sequence matches inferred arg kinds
                        let arg_kinds: Option<Vec<LitKind>> = args
                            .iter()
                            .map(|a| infer_simple_arg_kind(a, locals))
                            .collect();
                        if let Some(ak) = arg_kinds {
                            // Map parameter positions to gparams order
                            let _ = gparams;
                            for ((fn_key, kinds_key), spec_name) in spec_map {
                                if fn_key == &fname && kinds_key.len() == ak.len() {
                                    // Direct lookup when param order matches generic param order, or fallback match
                                    if kinds_key == &ak {
                                        segs[0] = spec_name.clone();
                                        break;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        ExprKind::Paren(inner) | ExprKind::Unary { expr: inner, .. } | ExprKind::Field { object: inner, .. } => {
            rewrite_expr_multi_fn_calls(inner, multi_fns, locals, spec_map);
        }
        ExprKind::Binary { left, right, .. } => {
            rewrite_expr_multi_fn_calls(left, multi_fns, locals, spec_map);
            rewrite_expr_multi_fn_calls(right, multi_fns, locals, spec_map);
        }
        ExprKind::Index { object, index } => {
            rewrite_expr_multi_fn_calls(object, multi_fns, locals, spec_map);
            rewrite_expr_multi_fn_calls(index, multi_fns, locals, spec_map);
        }
        ExprKind::If { cond, then_block, else_branch } => {
            rewrite_expr_multi_fn_calls(cond, multi_fns, locals, spec_map);
            rewrite_block_multi_fn_calls(then_block, multi_fns, locals, spec_map);
            if let Some(eb) = else_branch {
                rewrite_expr_multi_fn_calls(eb, multi_fns, locals, spec_map);
            }
        }
        ExprKind::Block(b) => rewrite_block_multi_fn_calls(b, multi_fns, locals, spec_map),
        _ => {}
    }
}

fn collect_struct_field_kinds(sig: &FnSig, file: &File, locals: &mut HashMap<String, LitKind>) {
    let mut struct_fields: HashMap<String, Vec<(String, LitKind)>> = HashMap::new();
    for item in &file.items {
        if let ItemKind::Struct(sd) = &item.kind {
            let mut f_list = Vec::new();
            for f in &sd.fields {
                if let TyKind::Path(segs) = &f.ty.kind {
                    if segs.len() == 1 {
                        let lk = match segs[0].as_str() {
                            "int" | "i64" | "i32" | "usize" => Some(LitKind::Int),
                            "float" | "f64" | "f32" => Some(LitKind::Float),
                            "bool" => Some(LitKind::Bool),
                            "str" | "String" => Some(LitKind::Str),
                            _ => None,
                        };
                        if let Some(k) = lk {
                            f_list.push((f.name.clone(), k));
                        }
                    }
                }
            }
            struct_fields.insert(sd.name.clone(), f_list);
        }
    }

    for (pname, pty) in &sig.params {
        if let TyKind::Path(segs) = &pty.kind {
            if segs.len() == 1 {
                if let Some(flist) = struct_fields.get(&segs[0]) {
                    for (fname, lk) in flist {
                        locals.insert(format!("{}.{}", pname, fname), lk.clone());
                    }
                }
            }
        }
    }

    for stmt in &sig.body.stmts {
        if let StmtKind::Let { name, ty: Some(lty), .. } = &stmt.kind {
            if let TyKind::Path(segs) = &lty.kind {
                if segs.len() == 1 {
                    if let Some(flist) = struct_fields.get(&segs[0]) {
                        for (fname, lk) in flist {
                            locals.insert(format!("{}.{}", name, fname), lk.clone());
                        }
                    }
                }
            }
        }
    }
}