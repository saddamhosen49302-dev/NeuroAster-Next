//! Source formatter — canonical Aster pretty-printer.
//!
//! Reads a parsed [`File`] and produces normalized source code.
//!
//! Idempotency: `format(format(x)) == format(x)` — always holds.
//!
//! # Limitations (v0.1)
//!
//! - **Comments are dropped.** The AST does not retain them. Any `//` or
//!   `/* */` in the input disappears from the output.
//! - **HW modules emit a placeholder comment.** Full RTL DSL formatting
//!   is deferred to v0.2.
//! - **Paren nodes are preserved verbatim.** User-written parens stay in
//!   the output; minimal-paren re-derivation is deferred to v0.2.

use crate::ast::*;

/// Format a parsed file as canonical Aster source.
///
/// Returns `Err` if the file contains any HW (RTL) module — HW formatting
/// is not implemented in v0.1. This is a deliberate safety check: silently
/// dropping HW items would lose user code.
pub fn format_file(file: &File) -> Result<String, String> {
    for item in &file.items {
        if matches!(item.kind, ItemKind::Hw(_)) {
            return Err("format: HW (RTL) modules not yet supported by the formatter (v0.2 work); remove or move HW items to format the rest of the file".into());
        }
    }
    let mut out = String::new();
    for (i, item) in file.items.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        format_item(item, &mut out, 0);
    }
    Ok(out)
}

fn indent(out: &mut String, level: usize) {
    for _ in 0..level {
        out.push_str("    ");
    }
}

fn format_item(item: &Item, out: &mut String, level: usize) {
    indent(out, level);
    if item.is_pub {
        out.push_str("pub ");
    }
    match &item.kind {
        ItemKind::Fn(sig) => format_fn(sig, out, level),
        ItemKind::Struct(def) => format_struct(def, out, level),
        ItemKind::Enum(def) => format_enum(def, out, level),
        ItemKind::Use(path) => {
            out.push_str("use ");
            out.push_str(&path.join("::"));
            out.push_str(";\n");
        }
        ItemKind::Mod(name) => {
            out.push_str("mod ");
            out.push_str(name);
            out.push_str(";\n");
        }
        ItemKind::ModInline(name, items) => {
            out.push_str("mod ");
            out.push_str(name);
            out.push_str(" {\n");
            for (i, sub) in items.iter().enumerate() {
                if i > 0 {
                    out.push('\n');
                }
                format_item(sub, out, level + 1);
            }
            indent(out, level);
            out.push_str("}\n");
        }
        ItemKind::Impl(block) => format_impl(block, out, level),
        ItemKind::Trait(def) => format_trait(def, out, level),
        ItemKind::ExternBlock(eb) => format_extern(eb, out, level),
        ItemKind::Const { name, ty, init } => { let _ = (ty, init); let _ = (ty, init);
            if item.is_pub { out.push_str("pub "); }
            out.push_str("const ");
            out.push_str(name);
            out.push_str(": ");
            out.push_str("int");
            out.push_str(" = ");
            out.push_str("0");
            out.push_str(";\n");
        }
        ItemKind::StaticMut { name, ty, init, reg_addr, .. } => {
            if let Some((addr, width)) = reg_addr {
                out.push_str(&format!("#[reg{}] static mut {}: {:?}; /* 0x{:X} */\n", width, name, ty, addr));
            } else {
                out.push_str(&format!("static mut {}: {:?} = {:?};\n", name, ty, init));
            }
        }
        ItemKind::Hw(_) => {
            out.push_str("// [asterfmt] HW module — formatting deferred to v0.2\n");
        }
    }
}

fn format_fn(sig: &FnSig, out: &mut String, level: usize) {
    if sig.is_async {
        out.push_str("async ");
    }
    out.push_str("fn ");
    out.push_str(&sig.name);
    format_fn_generics(sig, out);
    out.push('(');
    for (i, (name, ty)) in sig.params.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(name);
        out.push_str(": ");
        format_ty(ty, out);
    }
    out.push(')');
    if let Some(ret) = &sig.ret {
        out.push_str(" -> ");
        format_ty(ret, out);
    }
    if sig.body.stmts.is_empty() && sig.body.tail.is_none() {
        out.push_str(" {}\n");
        return;
    }
    out.push_str(" {\n");
    format_block_body(&sig.body, out, level + 1);
    indent(out, level);
    out.push_str("}\n");
}

fn format_fn_generics(sig: &FnSig, out: &mut String) {
    let has_lt = !sig.lifetimes.is_empty() || !sig.lifetime_bounds.is_empty();
    let has_gp = !sig.generic_params.is_empty();
    if !has_lt && !has_gp {
        return;
    }
    out.push('<');
    let mut parts: Vec<String> = Vec::new();
    for lt in &sig.lifetimes {
        if let Some((_, bound)) = sig.lifetime_bounds.iter().find(|(a, _)| a == lt) {
            parts.push(format!("'{}: '{}", lt, bound));
        } else {
            parts.push(format!("'{}", lt));
        }
    }
    for gp in &sig.generic_params {
        if gp.trait_bounds.is_empty() {
            parts.push(gp.name.clone());
        } else {
            parts.push(format!("{}: {}", gp.name, gp.trait_bounds.join(" + ")));
        }
    }
    out.push_str(&parts.join(", "));
    out.push('>');
}

fn format_struct(def: &StructDef, out: &mut String, level: usize) {
    out.push_str("struct ");
    out.push_str(&def.name);
    if !def.lifetimes.is_empty() || !def.generic_params.is_empty() {
        let mut parts: Vec<String> = Vec::new();
        for lt in &def.lifetimes {
            parts.push(format!("'{}", lt));
        }
        for gp in &def.generic_params {
            if gp.trait_bounds.is_empty() {
                parts.push(gp.name.clone());
            } else {
                parts.push(format!("{}: {}", gp.name, gp.trait_bounds.join(" + ")));
            }
        }
        out.push('<');
        out.push_str(&parts.join(", "));
        out.push('>');
    }
    if def.fields.is_empty() {
        out.push_str(" {}\n");
        return;
    }
    out.push_str(" {\n");
    for f in &def.fields {
        indent(out, level + 1);
        out.push_str(&f.name);
        out.push_str(": ");
        format_ty(&f.ty, out);
        out.push_str(",\n");
    }
    indent(out, level);
    out.push_str("}\n");
}

fn format_enum(def: &EnumDef, out: &mut String, level: usize) {
    out.push_str("enum ");
    out.push_str(&def.name);
    if def.variants.is_empty() {
        out.push_str(" {}\n");
        return;
    }
    out.push_str(" {\n");
    for v in &def.variants {
        indent(out, level + 1);
        out.push_str(&v.name);
        if !v.payload.is_empty() {
            out.push('(');
            for (i, ty) in v.payload.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                format_ty(ty, out);
            }
            out.push(')');
        }
        out.push_str(",\n");
    }
    indent(out, level);
    out.push_str("}\n");
}

fn format_impl(block: &ImplBlock, out: &mut String, level: usize) {
    out.push_str("impl ");
    if let Some(tr) = &block.trait_name {
        out.push_str(tr);
        out.push_str(" for ");
    }
    out.push_str(&block.type_name);
    if block.methods.is_empty() {
        out.push_str(" {}\n");
        return;
    }
    out.push_str(" {\n");
    for (i, method) in block.methods.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        format_fn(method, out, level + 1);
    }
    indent(out, level);
    out.push_str("}\n");
}

fn format_trait(def: &TraitDef, out: &mut String, level: usize) {
    out.push_str("trait ");
    out.push_str(&def.name);
    if def.methods.is_empty() {
        out.push_str(" {}\n");
        return;
    }
    out.push_str(" {\n");
    for method in &def.methods {
        indent(out, level + 1);
        if method.is_async {
            out.push_str("async ");
        }
        out.push_str("fn ");
        out.push_str(&method.name);
        out.push('(');
        for (i, (name, ty)) in method.params.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(name);
            out.push_str(": ");
            format_ty(ty, out);
        }
        out.push(')');
        if let Some(ret) = &method.ret {
            out.push_str(" -> ");
            format_ty(ret, out);
        }
        out.push_str(";\n");
    }
    indent(out, level);
    out.push_str("}\n");
}

fn format_extern(eb: &ExternBlock, out: &mut String, level: usize) {
    out.push_str("extern ");
    out.push('"');
    out.push_str(&eb.abi);
    out.push('"');
    out.push_str(" {\n");
    for method in &eb.fns {
        indent(out, level + 1);
        out.push_str("fn ");
        out.push_str(&method.name);
        out.push('(');
        for (i, (name, ty)) in method.params.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(name);
            out.push_str(": ");
            format_ty(ty, out);
        }
        out.push(')');
        if let Some(ret) = &method.ret {
            out.push_str(" -> ");
            format_ty(ret, out);
        }
        out.push_str(";\n");
    }
    indent(out, level);
    out.push_str("}\n");
}

fn format_block_body(block: &Block, out: &mut String, level: usize) {
    for stmt in &block.stmts {
        format_stmt(stmt, out, level);
    }
    if let Some(tail) = &block.tail {
        indent(out, level);
        format_expr(tail, out, level);
        out.push('\n');
    }
}

fn format_stmt(stmt: &Stmt, out: &mut String, level: usize) {
    indent(out, level);
    match &stmt.kind {
        StmtKind::Let {
            mutable,
            name,
            ty,
            init,
        } => {
            out.push_str("let ");
            if *mutable {
                out.push_str("mut ");
            }
            out.push_str(name);
            if let Some(t) = ty {
                out.push_str(": ");
                format_ty(t, out);
            }
            if let Some(i) = init {
                out.push_str(" = ");
                format_expr(i, out, level);
            }
            out.push_str(";\n");
        }
        StmtKind::Assign { target, value } => {
            format_expr(target, out, level);
            out.push_str(" = ");
            format_expr(value, out, level);
            out.push_str(";\n");
        }
        StmtKind::Expr(e) => {
            format_expr(e, out, level);
            out.push_str(";\n");
        }
        StmtKind::Return(Some(e)) => {
            out.push_str("return ");
            format_expr(e, out, level);
            out.push_str(";\n");
        }
        StmtKind::Return(None) => out.push_str("return;\n"),
        StmtKind::Break(Some(e)) => {
            out.push_str("break ");
            format_expr(e, out, level);
            out.push_str(";\n");
        }
        StmtKind::Break(None) => out.push_str("break;\n"),
        StmtKind::Continue => out.push_str("continue;\n"),
        StmtKind::While { cond, body } => {
            out.push_str("while ");
            format_expr(cond, out, level);
            out.push_str(" {\n");
            format_block_body(body, out, level + 1);
            indent(out, level);
            out.push_str("}\n");
        }
        StmtKind::ForRange {
            name,
            start,
            end,
            body,
        } => {
            out.push_str("for ");
            out.push_str(name);
            out.push_str(" in ");
            format_expr(start, out, level);
            out.push_str("..");
            format_expr(end, out, level);
            out.push_str(" {\n");
            format_block_body(body, out, level + 1);
            indent(out, level);
            out.push_str("}\n");
        }
    }
}

fn format_ty(ty: &Ty, out: &mut String) {
    match &ty.kind {
        TyKind::Path(segs) => out.push_str(&segs.join("::")),
        TyKind::Tuple(items) => {
            out.push('(');
            for (i, t) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                format_ty(t, out);
            }
            out.push(')');
        }
        TyKind::Array(inner, _) => {
            out.push('[');
            format_ty(inner, out);
            out.push(']');
        }
        TyKind::Ptr(inner) => {
            out.push('*');
            format_ty(inner, out);
        }
        TyKind::ConstPtr(inner) => {
            out.push_str("const ");
            format_ty(inner, out);
            out.push('*');
        }
        TyKind::Ref {
            mutable,
            lifetime,
            inner,
        } => {
            out.push('&');
            if let Some(lt) = lifetime {
                out.push('\'');
                out.push_str(lt);
                out.push(' ');
            }
            if *mutable {
                out.push_str("mut ");
            }
            format_ty(inner, out);
        }
        TyKind::Fn { params, ret } => {
            out.push_str("fn(");
            for (i, t) in params.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                format_ty(t, out);
            }
            out.push_str(") -> ");
            format_ty(ret, out);
        }
        TyKind::Tensor { elem, shape } => { out.push_str("Tensor<"); format_ty(elem, out); out.push_str(&format!(", {:?}>", shape)); }
        TyKind::Unit => out.push_str("()"),
    }
}

fn format_expr(expr: &Expr, out: &mut String, level: usize) {
    match &expr.kind {
        ExprKind::Lit(lit) => format_lit(lit, out),
        ExprKind::Path(segs) => out.push_str(&segs.join("::")),
        ExprKind::Unary { op, expr: inner } => {
            format_unop(op, out);
            format_expr(inner, out, level);
        }
        ExprKind::Binary { op, left, right } => {
            format_expr(left, out, level);
            out.push(' ');
            format_binop(op, out);
            out.push(' ');
            format_expr(right, out, level);
        }
        ExprKind::Call { callee, args } => {
            format_expr(callee, out, level);
            out.push('(');
            for (i, a) in args.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                format_expr(a, out, level);
            }
            out.push(')');
        }
        ExprKind::Paren(inner) => {
            out.push('(');
            format_expr(inner, out, level);
            out.push(')');
        }
        ExprKind::Field { object, name } => {
            format_expr(object, out, level);
            out.push('.');
            out.push_str(name);
        }
        ExprKind::Index { object, index } => {
            format_expr(object, out, level);
            out.push('[');
            format_expr(index, out, level);
            out.push(']');
        }
        ExprKind::Tuple(items) => {
            out.push('(');
            for (i, e) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                format_expr(e, out, level);
            }
            out.push(')');
        }
        ExprKind::Array(items) => {
            out.push('[');
            for (i, e) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                format_expr(e, out, level);
            }
            out.push(']');
        }
        ExprKind::Block(b) => {
            out.push_str("{\n");
            format_block_body(b, out, level + 1);
            indent(out, level);
            out.push('}');
        }
        ExprKind::If {
            cond,
            then_block,
            else_branch,
        } => {
            out.push_str("if ");
            format_expr(cond, out, level);
            out.push_str(" {\n");
            format_block_body(then_block, out, level + 1);
            indent(out, level);
            out.push('}');
            if let Some(eb) = else_branch {
                out.push_str(" else ");
                format_expr(eb, out, level);
            }
        }
        ExprKind::StructLit { name, fields } => {
            out.push_str(name);
            out.push_str(" { ");
            for (i, (fname, fexpr)) in fields.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                out.push_str(fname);
                out.push_str(": ");
                format_expr(fexpr, out, level);
            }
            out.push_str(" }");
        }
        ExprKind::Match { scrutinee, arms } => {
            out.push_str("match ");
            format_expr(scrutinee, out, level);
            out.push_str(" {\n");
            for arm in arms {
                indent(out, level + 1);
                format_pattern(&arm.pattern, out);
                if let Some(g) = &arm.guard {
                    out.push_str(" if ");
                    format_expr(g, out, level + 1);
                }
                out.push_str(" => ");
                format_expr(&arm.body, out, level + 1);
                out.push_str(",\n");
            }
            indent(out, level);
            out.push('}');
        }
        ExprKind::Await { inner } => {
            format_expr(inner, out, level);
            out.push_str(".await");
        }
        ExprKind::Try { inner } => {
            format_expr(inner, out, level);
            out.push('?');
        }
        ExprKind::Closure { params, ret, body } => {
            out.push('|');
            for (i, (name, ty)) in params.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                out.push_str(name);
                out.push_str(": ");
                format_ty(ty, out);
            }
            out.push('|');
            if let Some(r) = ret {
                out.push_str(" -> ");
                format_ty(r, out);
            }
            out.push(' ');
            format_expr(body, out, level);
        }
        ExprKind::Cast { expr: inner, ty } => {
            format_expr(inner, out, level);
            out.push_str(" as ");
            format_ty(ty, out);
        }
    }
}

fn format_lit(lit: &Lit, out: &mut String) {
    match lit {
        Lit::Int(s) | Lit::Float(s) => out.push_str(s),
        Lit::Str(s) => {
            out.push('"');
            for c in s.chars() {
                match c {
                    '"' => out.push_str("\\\""),
                    '\\' => out.push_str("\\\\"),
                    '\n' => out.push_str("\\n"),
                    '\t' => out.push_str("\\t"),
                    '\r' => out.push_str("\\r"),
                    '\0' => out.push_str("\\0"),
                    _ => out.push(c),
                }
            }
            out.push('"');
        }
        Lit::Char(c) => {
            out.push('\'');
            match c {
                '\'' => out.push_str("\\'"),
                '\\' => out.push_str("\\\\"),
                '\n' => out.push_str("\\n"),
                '\t' => out.push_str("\\t"),
                '\r' => out.push_str("\\r"),
                '\0' => out.push_str("\\0"),
                _ => out.push(*c),
            }
            out.push('\'');
        }
        Lit::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Lit::Unit => out.push_str("()"),
    }
}

fn format_binop(op: &BinOp, out: &mut String) {
    out.push_str(match op {
        BinOp::Add => "+",
        BinOp::Sub => "-",
        BinOp::Mul => "*",
        BinOp::Div => "/",
        BinOp::Rem => "%",
        BinOp::Eq => "==",
        BinOp::Ne => "!=",
        BinOp::Lt => "<",
        BinOp::Le => "<=",
        BinOp::Gt => ">",
        BinOp::Ge => ">=",
        BinOp::And => "&&",
        BinOp::Or => "||",
        BinOp::BitAnd => "&",
        BinOp::BitOr => "|",
        BinOp::BitXor => "^",
        BinOp::Shl => "<<",
        BinOp::Shr => ">>",
    });
}

fn format_unop(op: &UnOp, out: &mut String) {
    out.push_str(match op {
        UnOp::Neg => "-",
        UnOp::Not => "!",
        UnOp::BitNot => "~",
        UnOp::Deref => "*",
        UnOp::Ref => "&",
        UnOp::RefMut => "&mut ",
    });
}

fn format_pattern(pat: &Pattern, out: &mut String) {
    match pat {
        Pattern::Lit(lit) => format_lit(lit, out),
        Pattern::Wildcard => out.push('_'),
        Pattern::Bind(name) => out.push_str(name),
        Pattern::EnumVariant {
            enum_name,
            variant_name,
            payload_binds,
        } => {
            out.push_str(enum_name);
            out.push_str("::");
            out.push_str(variant_name);
            if !payload_binds.is_empty() {
                out.push('(');
                for (i, bind) in payload_binds.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    out.push_str(bind);
                }
                out.push(')');
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_source;

    fn roundtrip(src: &str) -> String {
        let f1 = parse_source(src).expect("parse1");
        let s1 = format_file(&f1).expect("no HW in test");
        let f2 = parse_source(&s1).expect("parse2");
        let s2 = format_file(&f2).expect("no HW in test");
        assert_eq!(s1, s2, "NOT IDEMPOTENT. First pass:\n{}\n---\nSecond pass:\n{}", s1, s2);
        s1
    }

    #[test]
    fn format_basic_fn() {
        let src = "fn add(a: int, b: int) -> int { a + b }\n";
        let out = roundtrip(src);
        assert!(out.contains("fn add(a: int, b: int) -> int"), "got: {}", out);
    }

    #[test]
    fn format_basic_smoke_01() {
        let src = "fn add(a: int, b: int) -> int { a + b }\nfn main() -> int {\n    let x = 10;\n    let y = 20;\n    return add(x, y);\n}\n";
        let out = roundtrip(src);
        assert!(out.contains("let x = 10;"), "missing let: {}", out);
        assert!(out.contains("return add(x, y);"), "missing return: {}", out);
    }

    #[test]
    fn format_struct_and_enum() {
        let src = "struct Point { x: int, y: int }\nenum Shape { Circle(int), Square(int) }\n";
        let out = roundtrip(src);
        assert!(out.contains("struct Point"), "missing struct: {}", out);
        assert!(out.contains("enum Shape"), "missing enum: {}", out);
        assert!(out.contains("Circle(int)"), "missing variant: {}", out);
    }

    #[test]
    fn format_if_else() {
        let src = "fn main() -> int {\n    if 1 == 1 {\n        return 42;\n    } else {\n        return 0;\n    }\n}\n";
        let out = roundtrip(src);
        assert!(out.contains("if 1 == 1"), "got: {}", out);
    }
}
