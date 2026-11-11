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
    EnumDef, File, FnSig, Item, ItemKind, StructDef, TraitDef, Ty, TyKind,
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
        TyKind::Unit => "()".into(),
        TyKind::Tuple(items) => format!(
            "({})",
            items.iter().map(format_ty).collect::<Vec<_>>().join(", ")
        ),
        TyKind::Array(inner) => format!("[{}]", format_ty(inner)),
        TyKind::Ptr(inner) => format!("*{}", format_ty(inner)),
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
    fn symbols_trait() {
        let file = parse_source("trait Show { fn show(self) -> int; }\n").expect("parse");
        let syms = symbols(&file);
        let info = syms.get("Show").expect("Show");
        assert_eq!(info.kind, SymbolKind::Trait);
        assert!(info.detail.contains("trait Show"));
        assert!(info.detail.contains("fn show"));
    }
}
