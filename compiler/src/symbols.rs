//! Symbol table for LSP hover + go-to-definition.
//!
//! Pure AST walk — no sema dependency, no type resolution. For each
//! top-level item (fn, extern fn, struct, enum, trait), returns:
//!   - name
//!   - item kind
//!   - declaration span (for go-to-def jump target)
//!   - display text (for hover markdown)
//!
//! This supplements CheckResult.globals (which has SemTy only — no spans,
//! no signatures, and only registers fn/enum/foreign-fn, not struct/trait).

use crate::ast::{
    EnumDef, File, FnSig, ItemKind, StructDef, TraitDef, Ty, TyKind,
};
use crate::lexer::Span;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolKind {
    Fn,
    ForeignFn,
    Struct,
    Enum,
    Trait,
    /// Local `let` binding inside a fn body.
    Local,
    /// Function parameter.
    Param,
}

#[derive(Debug, Clone)]
pub struct SymbolInfo {
    pub name: String,
    pub kind: SymbolKind,
    /// Span of the declaration — used as go-to-definition jump target.
    pub span: Span,
    /// Plain-text signature for hover display (LSP renders as markdown block).
    pub detail: String,
}

pub fn symbols(file: &File) -> HashMap<String, SymbolInfo> {
    let mut out: HashMap<String, SymbolInfo> = HashMap::new();
    for item in &file.items {
        match &item.kind {
            ItemKind::Fn(sig) => {
                out.insert(
                    sig.name.clone(),
                    SymbolInfo {
                        name: sig.name.clone(),
                        kind: SymbolKind::Fn,
                        span: item.span,
                        detail: format_fn_sig(sig),
                    },
                );
            }
            ItemKind::ExternBlock(eb) => {
                for f in &eb.fns {
                    out.insert(
                        f.name.clone(),
                        SymbolInfo {
                            name: f.name.clone(),
                            kind: SymbolKind::ForeignFn,
                            span: item.span,
                            detail: format_foreign_sig(f),
                        },
                    );
                }
            }
            ItemKind::Struct(sd) => {
                out.insert(
                    sd.name.clone(),
                    SymbolInfo {
                        name: sd.name.clone(),
                        kind: SymbolKind::Struct,
                        span: item.span,
                        detail: format_struct_def(sd),
                    },
                );
            }
            ItemKind::Enum(ed) => {
                out.insert(
                    ed.name.clone(),
                    SymbolInfo {
                        name: ed.name.clone(),
                        kind: SymbolKind::Enum,
                        span: item.span,
                        detail: format_enum_def(ed),
                    },
                );
            }
            ItemKind::Trait(td) => {
                out.insert(
                    td.name.clone(),
                    SymbolInfo {
                        name: td.name.clone(),
                        kind: SymbolKind::Trait,
                        span: item.span,
                        detail: format_trait_def(td),
                    },
                );
            }
            _ => {}
        }
    }
    out
}

fn format_ty(ty: &Ty) -> String {
    match &ty.kind {
        TyKind::Path(segs) => segs.join("::"),
        TyKind::Tensor { elem, shape } => format!("Tensor<{}, {:?}>", format_ty(elem), shape),
        TyKind::Unit => "()".into(),
        TyKind::Tuple(items) => format!(
            "({})",
            items.iter().map(format_ty).collect::<Vec<_>>().join(", ")
        ),
        TyKind::Array(inner, _) => format!("[{}]", format_ty(inner)),
        TyKind::Ptr(inner) => format!("*{}", format_ty(inner)),
        TyKind::ConstPtr(inner) => format!("*const {}", format_ty(inner)),
        TyKind::Ref {
            mutable,
            lifetime,
            inner,
        } => {
            let mut s = String::from("&");
            if let Some(lt) = lifetime {
                s.push('\'');
                s.push_str(lt);
                s.push(' ');
            }
            if *mutable {
                s.push_str("mut ");
            }
            s.push_str(&format_ty(inner));
            s
        }
        TyKind::Fn { params, ret } => format!(
            "fn({}) -> {}",
            params.iter().map(format_ty).collect::<Vec<_>>().join(", "),
            format_ty(ret)
        ),
    }
}

fn format_generic_suffix(lifetimes: &[String], generics: &[crate::ast::GenericParam]) -> String {
    if lifetimes.is_empty() && generics.is_empty() {
        return String::new();
    }
    let mut parts: Vec<String> = Vec::new();
    for lt in lifetimes {
        parts.push(format!("'{}", lt));
    }
    for g in generics {
        if g.trait_bounds.is_empty() {
            parts.push(g.name.clone());
        } else {
            parts.push(format!("{}: {}", g.name, g.trait_bounds.join(" + ")));
        }
    }
    format!("<{}>", parts.join(", "))
}

fn format_fn_sig(sig: &FnSig) -> String {
    let mut s = String::new();
    if sig.is_async {
        s.push_str("async ");
    }
    s.push_str("fn ");
    s.push_str(&sig.name);
    s.push_str(&format_generic_suffix(&sig.lifetimes, &sig.generic_params));
    s.push('(');
    s.push_str(
        &sig.params
            .iter()
            .map(|(n, t)| format!("{}: {}", n, format_ty(t)))
            .collect::<Vec<_>>()
            .join(", "),
    );
    s.push(')');
    if let Some(ret) = &sig.ret {
        s.push_str(" -> ");
        s.push_str(&format_ty(ret));
    }
    s
}

fn format_foreign_sig(sig: &FnSig) -> String {
    let mut s = String::from("extern fn ");
    s.push_str(&sig.name);
    s.push('(');
    s.push_str(
        &sig.params
            .iter()
            .map(|(n, t)| format!("{}: {}", n, format_ty(t)))
            .collect::<Vec<_>>()
            .join(", "),
    );
    s.push(')');
    if let Some(ret) = &sig.ret {
        s.push_str(" -> ");
        s.push_str(&format_ty(ret));
    }
    s
}

fn format_struct_def(sd: &StructDef) -> String {
    let mut s = String::from("struct ");
    s.push_str(&sd.name);
    s.push_str(&format_generic_suffix(&sd.lifetimes, &sd.generic_params));
    if sd.fields.is_empty() {
        s.push_str(" {}");
        return s;
    }
    s.push_str(" {\n");
    for f in &sd.fields {
        s.push_str(&format!("    {}: {},\n", f.name, format_ty(&f.ty)));
    }
    s.push('}');
    s
}

fn format_enum_def(ed: &EnumDef) -> String {
    let mut s = String::from("enum ");
    s.push_str(&ed.name);
    s.push_str(&format_generic_suffix(&ed.lifetimes, &ed.generic_params));
    if ed.variants.is_empty() {
        s.push_str(" {}");
        return s;
    }
    s.push_str(" {\n");
    for v in &ed.variants {
        s.push_str(&format!("    {}", v.name));
        if !v.payload.is_empty() {
            s.push('(');
            s.push_str(&v.payload.iter().map(format_ty).collect::<Vec<_>>().join(", "));
            s.push(')');
        }
        s.push_str(",\n");
    }
    s.push('}');
    s
}

fn format_trait_def(td: &TraitDef) -> String {
    let mut s = String::from("trait ");
    s.push_str(&td.name);
    if td.methods.is_empty() {
        s.push_str(" {}");
        return s;
    }
    s.push_str(" {\n");
    for m in &td.methods {
        s.push_str("    ");
        s.push_str(&format_fn_sig(m));
        s.push_str(";\n");
    }
    s.push('}');
    s
}

/// Collect local symbols (params + let bindings) visible at `offset`
/// within the fn whose body contains that offset.
///
/// Pure AST walk — does not consult sema. Uses available spans:
///   - params: `(name, ty)` has no name span; the param's SymbolInfo.span
///     is approximated as the fn's declaration span (goto jumps to fn).
///   - lets: `stmt.span` covers the whole `let x = ...;` statement.
///
/// For MVP: only top-level lets in the fn body + for-loop bindings। Nested
/// block scopes (if/while/match bodies) are deferred to session 4b.
pub fn symbols_at_offset(file: &File, offset: usize) -> Vec<SymbolInfo> {
    let mut out: Vec<SymbolInfo> = Vec::new();
    for item in &file.items {
        if let ItemKind::Fn(sig) = &item.kind {
            if sig.body.span.start <= offset && offset <= sig.body.span.end {
                // Params (all in scope within the whole body)
                for (pname, pty) in &sig.params {
                    out.push(SymbolInfo {
                        name: pname.clone(),
                        kind: SymbolKind::Param,
                        span: item.span, // approximation: whole fn
                        detail: format!("{}: {}", pname, format_ty(pty)),
                    });
                }
                // Lets in fn body (only those whose stmt.span.end <= offset)
                collect_visible_lets(&sig.body, offset, &mut out);
                return out;
            }
        }
    }
    out
}

fn collect_visible_lets(block: &crate::ast::Block, offset: usize, out: &mut Vec<SymbolInfo>) {
    use crate::ast::StmtKind;
    for stmt in &block.stmts {
        // Stops at first stmt whose start is past offset — this stmt and
        // everything after is not yet in scope at cursor.
        if stmt.span.start > offset {
            break;
        }
        match &stmt.kind {
            StmtKind::Let { name, ty, .. } => {
                let detail = match ty {
                    Some(t) => format!("let {}: {}", name, format_ty(t)),
                    None => format!("let {} = ...", name),
                };
                out.push(SymbolInfo {
                    name: name.clone(),
                    kind: SymbolKind::Local,
                    span: stmt.span,
                    detail,
                });
            }
            StmtKind::ForRange { name, body, .. } => {
                // Only add the for-var if offset is inside the body
                if body.span.start <= offset && offset <= body.span.end {
                    out.push(SymbolInfo {
                        name: name.clone(),
                        kind: SymbolKind::Local,
                        span: stmt.span,
                        detail: format!("for {} in ...", name),
                    });
                    collect_visible_lets(body, offset, out);
                }
            }
            StmtKind::While { body, .. } => {
                if body.span.start <= offset && offset <= body.span.end {
                    collect_visible_lets(body, offset, out);
                }
            }
            StmtKind::Expr(e) => {
                collect_visible_lets_from_expr(e, offset, out);
            }
            _ => {}
        }
    }
    // Session 4e fix: also check the block's tail expression. A `match`
    // at the end of a fn body is a `block.tail`, not a `stmt` — without
    // this, lets declared inside match arms are invisible to hover.
    if let Some(tail) = &block.tail {
        if tail.span.start <= offset && offset <= tail.span.end {
            collect_visible_lets_from_expr(tail, offset, out);
        }
    }
}

/// Session 4e: recurse into if/match/block statements so lets declared
/// inside those nested scopes are visible at `offset` when it falls inside.
fn collect_visible_lets_from_expr(
    expr: &crate::ast::Expr,
    offset: usize,
    out: &mut Vec<SymbolInfo>,
) {
    use crate::ast::ExprKind;
    match &expr.kind {
        ExprKind::If { then_block, else_branch, .. } => {
            if then_block.span.start <= offset && offset <= then_block.span.end {
                collect_visible_lets(then_block, offset, out);
            }
            if let Some(eb) = else_branch {
                if eb.span.start <= offset && offset <= eb.span.end {
                    collect_visible_lets_from_expr(eb, offset, out);
                }
            }
        }
        ExprKind::Match { arms, .. } => {
            for arm in arms {
                if arm.body.span.start <= offset && offset <= arm.body.span.end {
                    if let ExprKind::Block(b) = &arm.body.kind {
                        collect_visible_lets(b, offset, out);
                    } else {
                        collect_visible_lets_from_expr(&arm.body, offset, out);
                    }
                }
            }
        }
        ExprKind::Block(b)
            if b.span.start <= offset && offset <= b.span.end => {
                collect_visible_lets(b, offset, out);
            }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_source;

    #[test]
    fn symbols_empty_file() {
        let file = parse_source("").expect("parse");
        let syms = symbols(&file);
        assert!(syms.is_empty());
    }

    #[test]
    fn symbols_simple_fn() {
        let file = parse_source("fn add(a: int, b: int) -> int { a + b }\n").expect("parse");
        let syms = symbols(&file);
        assert_eq!(syms.len(), 1);
        let info = syms.get("add").expect("add");
        assert_eq!(info.kind, SymbolKind::Fn);
        assert_eq!(info.detail, "fn add(a: int, b: int) -> int");
        assert!(info.span.end > info.span.start);
    }

    #[test]
    fn symbols_struct_with_fields() {
        let file = parse_source("struct Point { x: int, y: int }\n").expect("parse");
        let syms = symbols(&file);
        let info = syms.get("Point").expect("Point");
        assert_eq!(info.kind, SymbolKind::Struct);
        assert!(info.detail.contains("struct Point"));
        assert!(info.detail.contains("x: int"));
        assert!(info.detail.contains("y: int"));
    }

    #[test]
    fn symbols_enum_with_payload() {
        let file = parse_source("enum IntResult { Ok(int), Err(int) }\n").expect("parse");
        let syms = symbols(&file);
        let info = syms.get("IntResult").expect("IntResult");
        assert_eq!(info.kind, SymbolKind::Enum);
        assert!(info.detail.contains("enum IntResult"));
        assert!(info.detail.contains("Ok(int)"));
        assert!(info.detail.contains("Err(int)"));
    }

    #[test]
    fn symbols_generic_enum() {
        let file = parse_source("enum Result<T, E> { Ok(T), Err(E) }\n").expect("parse");
        let syms = symbols(&file);
        let info = syms.get("Result").expect("Result");
        assert_eq!(info.kind, SymbolKind::Enum);
        assert!(info.detail.contains("enum Result<T, E>"));
    }

    #[test]
    fn symbols_foreign_fn() {
        let file = parse_source("extern \"C\" {\n    fn puts(s: *char) -> int;\n}\n").expect("parse");
        let syms = symbols(&file);
        let info = syms.get("puts").expect("puts");
        assert_eq!(info.kind, SymbolKind::ForeignFn);
        assert!(info.detail.contains("extern fn puts"));
        assert!(info.detail.contains("*char"));
    }

    #[test]
    fn symbols_at_offset_finds_param() {
        let src = "fn f(x: int) -> int { return x + 1; }\n";
        let file = parse_source(src).expect("parse");
        let x_pos = src.find("return x").unwrap() + 7; // position of `x`
        let locals = symbols_at_offset(&file, x_pos);
        let x = locals.iter().find(|s| s.name == "x").expect("param x");
        assert_eq!(x.kind, SymbolKind::Param);
        assert!(x.detail.contains("int"));
    }

    #[test]
    fn symbols_at_offset_finds_local_let() {
        let src = "fn f() -> int { let r = 42; return r; }\n";
        let file = parse_source(src).expect("parse");
        let r_pos = src.rfind("return r").unwrap() + 7; // position of second `r`
        let locals = symbols_at_offset(&file, r_pos);
        let r = locals.iter().find(|s| s.name == "r").expect("local r");
        assert_eq!(r.kind, SymbolKind::Local);
        assert!(r.detail.starts_with("let r"));
    }

    #[test]
    fn symbols_at_offset_skips_later_lets() {
        let src = "fn f() -> int { let a = 1; return a; let b = 2; }\n";
        let file = parse_source(src).expect("parse");
        let a_pos = src.find("return a").unwrap() + 7;
        let locals = symbols_at_offset(&file, a_pos);
        // a is in scope at `return a`; b is declared after, must not appear.
        assert!(locals.iter().any(|s| s.name == "a"));
        assert!(!locals.iter().any(|s| s.name == "b"));
    }

    #[test]
    fn symbols_at_offset_finds_let_in_if_body() {
        let src = "fn f(c: bool) -> int {\n    if c {\n        let x = 5;\n        return x;\n    }\n    return 0;\n}\n";
        let file = parse_source(src).expect("parse");
        let x_pos = src.find("return x").unwrap() + 7;
        let locals = symbols_at_offset(&file, x_pos);
        let x = locals.iter().find(|s| s.name == "x");
        assert!(
            x.is_some(),
            "expected x inside if-body in scope; got: {:?}",
            locals.iter().map(|s| &s.name).collect::<Vec<_>>()
        );
    }

    #[test]
    fn symbols_at_offset_finds_let_in_match_arm() {
        let src = "enum IR { Ok(int), Err(int) }\nfn g(r: IR) -> int {\n    match r {\n        IR::Ok(v) => {\n            let x = v + 1;\n            return x;\n        }\n        IR::Err(_) => return 0,\n    }\n}\n";
        let file = parse_source(src).expect("parse");
        let x_pos = src.find("return x").unwrap() + 7;
        let locals = symbols_at_offset(&file, x_pos);
        let x = locals.iter().find(|s| s.name == "x");
        assert!(
            x.is_some(),
            "expected x inside match-arm block in scope; got: {:?}",
            locals.iter().map(|s| &s.name).collect::<Vec<_>>()
        );
    }

    #[test]
    fn symbols_at_offset_if_does_not_leak_to_outer() {
        let src = "fn f(c: bool) -> int {\n    if c {\n        let x = 5;\n    }\n    return 0;\n}\n";
        let file = parse_source(src).expect("parse");
        // offset at `return 0` — outside if-block, x should NOT be visible
        let r_pos = src.find("return 0").unwrap() + 7;
        let locals = symbols_at_offset(&file, r_pos);
        assert!(
            !locals.iter().any(|s| s.name == "x"),
            "expected x NOT in scope at `return 0` (outside if-block); got: {:?}",
            locals.iter().map(|s| &s.name).collect::<Vec<_>>()
        );
    }

    #[test]
    fn symbols_trait() {
        let file = parse_source("trait Show { fn show(self) -> int; }\n").expect("parse");
        let syms = symbols(&file);
        let info = syms.get("Show").expect("Show");
        assert_eq!(info.kind, SymbolKind::Trait);
        assert!(info.detail.contains("trait Show"));
        assert!(info.detail.contains("fn show"));
    }
}
