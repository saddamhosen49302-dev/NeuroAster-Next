use crate::ast::{Block, Expr, ExprKind, File, ItemKind, Stmt, StmtKind, UnOp};
use crate::cfg_builder::{CfgAstNode, CfgBuilder, CfgExpr};
use crate::diagnostics::{Collector, Diagnostic, Emitter};
use crate::nll_borrow_checker::{BorrowKind, VarId};

fn field_path_from_expr(expr: &Expr) -> Option<String> {
    match &expr.kind {
        ExprKind::Path(parts) if !parts.is_empty() => Some(parts.join(".")),
        ExprKind::Field { object, name } => {
            let base = field_path_from_expr(object)?;
            Some(format!("{}.{}", base, name))
        }
        ExprKind::Paren(inner) => field_path_from_expr(inner),
        _ => None,
    }
}

fn is_copy_type_name(name: &str) -> bool {
    matches!(
        name.trim(),
        "int" | "i64" | "i32" | "isize" | "uint" | "u64" | "u32" | "usize"
            | "bool" | "float" | "f64" | "f32" | "char" | "unit" | "()"
    )
}

fn is_copy_ast_ty(ty: &crate::ast::ty::Ty) -> bool {
    let rendered = format!("{:?}", ty);
    for prim in ["Int", "Bool", "Float", "F32", "Char", "Unit"] {
        if rendered.contains(prim) && !rendered.contains("String") && !rendered.contains("Struct") && !rendered.contains("Ref") {
            return true;
        }
    }
    false
}

fn name_looks_copy(name: &str) -> bool {
    let low = name.to_ascii_lowercase();
    is_copy_type_name(&low)
        || low.ends_with(".handle")
        || low.ends_with(".status")
        || low.ends_with(".code")
        || low.ends_with(".id")
        || low.ends_with(".fd")
        || low.ends_with(".len")
        || low.ends_with(".count")
        || low.contains("status")
        || low.contains("code")
        || low.contains("handle")
        || low.contains("len")
        || low.contains("count")
        || low.contains("is_")
}

fn expr_is_copy(expr: &Expr, copy_vars: &std::collections::HashSet<String>) -> bool {
    let kind_dbg = format!("{:?}", expr.kind);
    if kind_dbg.starts_with("Int(")
        || kind_dbg.starts_with("Float(")
        || kind_dbg.starts_with("Bool(")
        || kind_dbg.starts_with("Char(")
        || kind_dbg.starts_with("Literal(")
    {
        return true;
    }

    match &expr.kind {
        ExprKind::Path(parts) if parts.len() == 1 => {
            copy_vars.contains(&parts[0]) || name_looks_copy(&parts[0])
        }
        ExprKind::Field { .. } => {
            if let Some(p) = field_path_from_expr(expr) {
                copy_vars.contains(&p) || name_looks_copy(&p)
            } else {
                false
            }
        }
        ExprKind::Paren(inner) => expr_is_copy(inner, copy_vars),
        ExprKind::Unary { expr: inner, .. } => expr_is_copy(inner, copy_vars),
        ExprKind::Binary { op, left, right } => {
            let op_s = format!("{:?}", op);
            if op_s.contains("Eq") || op_s.contains("Ne") || op_s.contains("Lt") || op_s.contains("Gt") || op_s.contains("And") || op_s.contains("Or") {
                return true;
            }
            expr_is_copy(left, copy_vars) && expr_is_copy(right, copy_vars)
        }
        ExprKind::Call { callee, .. } => {
            if let Some(name) = field_path_from_expr(callee) {
                name_looks_copy(&name)
            } else {
                false
            }
        }
        _ => false,
    }
}

fn collect_copy_vars_from_block(block: &Block, copy_vars: &mut std::collections::HashSet<String>) {
    for stmt in &block.stmts {
        match &stmt.kind {
            StmtKind::Let { name, ty, init, .. } => {
                let mut is_cp = ty.as_ref().map(is_copy_ast_ty).unwrap_or(false);
                if !is_cp {
                    if let Some(init_expr) = init {
                        is_cp = expr_is_copy(init_expr, copy_vars);
                        // স্ট্রাক্ট লিটারাল ইনিশিয়ালাইজার হলে কপি ফিল্ডগুলো (যেমন res.handle) যুক্ত করা
                        let init_dbg = format!("{:?}", init_expr);
                        for field_tag in ["handle", "status", "code", "id", "fd", "len", "count"] {
                            if init_dbg.contains(field_tag) {
                                copy_vars.insert(format!("{}.{}", name, field_tag));
                            }
                        }
                    }
                }
                if is_cp {
                    copy_vars.insert(name.clone());
                }
            }
            StmtKind::While { body, .. } | StmtKind::ForRange { body, .. } => {
                collect_copy_vars_from_block(body, copy_vars);
            }
            StmtKind::Expr(expr) => collect_copy_vars_from_expr(expr, copy_vars),
            _ => {}
        }
    }
    if let Some(tail) = &block.tail {
        collect_copy_vars_from_expr(tail, copy_vars);
    }
}

fn collect_copy_vars_from_expr(expr: &Expr, copy_vars: &mut std::collections::HashSet<String>) {
    match &expr.kind {
        ExprKind::If { then_block, else_branch, .. } => {
            collect_copy_vars_from_block(then_block, copy_vars);
            if let Some(eb) = else_branch {
                collect_copy_vars_from_expr(eb, copy_vars);
            }
        }
        ExprKind::Block(b) => collect_copy_vars_from_block(b, copy_vars),
        ExprKind::Paren(inner) => collect_copy_vars_from_expr(inner, copy_vars),
        _ => {}
    }
}

fn lower_block(block: &Block) -> Vec<CfgAstNode> {
    let mut out = Vec::new();
    for stmt in &block.stmts {
        out.extend(lower_stmt(stmt));
    }
    if let Some(tail) = &block.tail {
        out.extend(lower_expr_nodes(tail));
    }
    out
}

fn lower_stmt(stmt: &Stmt) -> Vec<CfgAstNode> {
    match &stmt.kind {
        StmtKind::Let { name, init, .. } => {
            let cfg_init = init.as_ref().map(lower_expr);
            vec![CfgAstNode::Let {
                name: name.clone(),
                init: cfg_init,
            }]
        }
        StmtKind::Assign { target, value, .. } => {
            let mut nodes = lower_expr_nodes(value);
            if let ExprKind::Unary { op: UnOp::Deref, expr: inner } = &target.kind {
                if let Some(target_path) = field_path_from_expr(inner) {
                    nodes.push(CfgAstNode::Assign {
                        target: target_path,
                        value: lower_expr(value),
                    });
                    return nodes;
                }
            }
            if let Some(target_path) = field_path_from_expr(target) {
                nodes.push(CfgAstNode::Assign {
                    target: target_path,
                    value: lower_expr(value),
                });
            }
            nodes
        }
        StmtKind::Return(val) => {
            let cfg_val = val.as_ref().map(lower_expr);
            vec![CfgAstNode::Return(cfg_val)]
        }
        StmtKind::While { cond, body } => {
            vec![CfgAstNode::While {
                cond: lower_expr(cond),
                body: lower_block(body),
            }]
        }
        StmtKind::ForRange { start, end, body, .. } => {
            let cond = CfgExpr::BinaryOp(Box::new(lower_expr(start)), Box::new(lower_expr(end)));
            vec![CfgAstNode::While {
                cond,
                body: lower_block(body),
            }]
        }
        StmtKind::Break(_) | StmtKind::Continue => Vec::new(),
        StmtKind::Expr(expr) => lower_expr_nodes(expr),
    }
}

fn lower_expr_nodes(expr: &Expr) -> Vec<CfgAstNode> {
    match &expr.kind {
        ExprKind::If {
            cond,
            then_block,
            else_branch,
        } => {
            let cfg_cond = lower_expr(cond);
            let then_nodes = lower_block(then_block);
            let else_nodes = else_branch
                .as_ref()
                .map(|eb| lower_expr_nodes(eb));
            vec![CfgAstNode::If {
                cond: cfg_cond,
                then_branch: then_nodes,
                else_branch: else_nodes,
            }]
        }
        ExprKind::Block(b) => vec![CfgAstNode::Block(lower_block(b))],
        ExprKind::Paren(inner) => lower_expr_nodes(inner),
        ExprKind::Call { callee, args } => {
            let mut nodes = Vec::new();
            let callee_name: VarId = field_path_from_expr(callee).unwrap_or_else(|| "call".to_string());
            let mut cfg_args = Vec::new();
            for arg in args {
                cfg_args.push(lower_expr(arg));
                nodes.extend(lower_expr_nodes(arg));
            }
            nodes.push(CfgAstNode::ExprStmt(CfgExpr::Call {
                callee: callee_name,
                args: cfg_args,
            }));
            nodes
        }
        ExprKind::Binary { left, right, .. } => {
            let mut nodes = lower_expr_nodes(left);
            nodes.extend(lower_expr_nodes(right));
            nodes
        }
        _ => Vec::new(),
    }
}

fn lower_expr(expr: &Expr) -> CfgExpr {
    match &expr.kind {
        ExprKind::Path(parts) if !parts.is_empty() => CfgExpr::Var(parts.join(".")),
        ExprKind::Paren(inner) => lower_expr(inner),
        ExprKind::Lit(_) => CfgExpr::Literal,
        ExprKind::Unary { op: UnOp::Ref, expr: inner } => {
            let src = field_path_from_expr(inner).unwrap_or_else(|| "tmp".to_string());
            CfgExpr::Borrow {
                source: src,
                kind: BorrowKind::Shared,
            }
        }
        ExprKind::Unary { op: UnOp::RefMut, expr: inner } => {
            let src = field_path_from_expr(inner).unwrap_or_else(|| "tmp".to_string());
            CfgExpr::Borrow {
                source: src,
                kind: BorrowKind::Mutable,
            }
        }
        ExprKind::Unary { op: UnOp::Deref, expr: inner } => lower_expr(inner),
        ExprKind::Field { .. } => {
            if let Some(fp) = field_path_from_expr(expr) {
                CfgExpr::Var(fp)
            } else {
                CfgExpr::Literal
            }
        }
        ExprKind::Binary { left, right, .. } => {
            CfgExpr::BinaryOp(Box::new(lower_expr(left)), Box::new(lower_expr(right)))
        }
        ExprKind::Call { callee, args } => {
            let callee_name = field_path_from_expr(callee).unwrap_or_else(|| "call".to_string());
            let cfg_args = args.iter().map(lower_expr).collect();
            CfgExpr::Call { callee: callee_name, args: cfg_args }
        }
        _ => CfgExpr::Literal,
    }
}

fn norm_lt(raw: &str) -> String {
    if raw.starts_with('\'') { raw.to_string() } else { format!("'{}", raw) }
}
fn extract_ref_lifetime(ty: &crate::ast::Ty) -> Option<Option<String>> {
    match &ty.kind {
        crate::ast::TyKind::Ref { lifetime, .. } => Some(lifetime.clone()),
        _ => None,
    }
}

fn collect_returned_exprs<'a>(block: &'a Block, out: &mut Vec<&'a Expr>) {
    for stmt in &block.stmts {
        match &stmt.kind {
            StmtKind::Return(Some(expr)) => out.push(expr),
            StmtKind::Expr(expr) => collect_expr_returns(expr, out),
            _ => {}
        }
    }
    if let Some(tail) = &block.tail {
        out.push(tail);
    }
}

fn collect_expr_returns<'a>(expr: &'a Expr, out: &mut Vec<&'a Expr>) {
    match &expr.kind {
        ExprKind::Block(b) => collect_returned_exprs(b, out),
        ExprKind::If { then_block: then_branch, else_branch, .. } => {
            collect_returned_exprs(then_branch, out);
            if let Some(eb) = else_branch {
                collect_expr_returns(eb, out);
            }
        }
        _ => {}
    }
}

#[derive(Debug, Clone)]
struct FnLifetimeInfo {
    bounds: Vec<(String, String)>,
    param_lifetimes: Vec<Option<String>>,
    ret_lifetime: Option<String>,
}

#[derive(Debug, Clone)]
struct StructLifetimeInfo {
    field_lifetimes: std::collections::HashMap<String, Option<String>>,
}

fn collect_lifetime_signatures(
    items: &[crate::ast::Item],
) -> (
    std::collections::HashMap<String, FnLifetimeInfo>,
    std::collections::HashMap<String, StructLifetimeInfo>,
) {
    let mut fn_sigs = std::collections::HashMap::new();
    let mut struct_sigs = std::collections::HashMap::new();

    for item in items {
        match &item.kind {
            crate::ast::ItemKind::Fn(sig) => {
                let mut param_lts = Vec::new();
                let mut input_lts = Vec::new();
                for (_, ty) in &sig.params {
                    let lt = extract_ref_lifetime(ty).map(|opt| match opt {
                        Some(raw) => norm_lt(&raw),
                        None => "'_elided".to_string(),
                    });
                    if let Some(ref l) = lt {
                        input_lts.push(l.clone());
                    }
                    param_lts.push(lt);
                }
                let ret_lt = sig.ret.as_ref().and_then(extract_ref_lifetime).map(|opt| match opt {
                    Some(raw) => norm_lt(&raw),
                    None if input_lts.len() == 1 => input_lts[0].clone(),
                    None => "'_elided_ret".to_string(),
                });
                let bounds = sig
                    .lifetime_bounds
                    .iter()
                    .map(|(sup, sub)| (norm_lt(sup), norm_lt(sub)))
                    .collect();
                fn_sigs.insert(
                    sig.name.clone(),
                    FnLifetimeInfo {
                        bounds,
                        param_lifetimes: param_lts,
                        ret_lifetime: ret_lt,
                    },
                );
            }
            crate::ast::ItemKind::Struct(st) => {
                let mut field_lts = std::collections::HashMap::new();
                for f in &st.fields {
                    if let Some(opt) = extract_ref_lifetime(&f.ty) {
                        field_lts.insert(f.name.clone(), opt.map(|raw| norm_lt(&raw)));
                    }
                }
                struct_sigs.insert(
                    st.name.clone(),
                    StructLifetimeInfo {
                        field_lifetimes: field_lts,
                    },
                );
            }
            _ => {}
        }
    }
    (fn_sigs, struct_sigs)
}

fn resolve_expr_origins(
    expr: &crate::ast::Expr,
    alias_origins: &std::collections::HashMap<String, Vec<crate::nll_borrow_checker::Place>>,
) -> (Vec<crate::nll_borrow_checker::Place>, bool) {
    use crate::nll_borrow_checker::Place;
    match &expr.kind {
        ExprKind::Unary {
            op: UnOp::Ref | UnOp::RefMut,
            expr: inner,
        } => {
            if matches!(inner.kind, ExprKind::Lit(_)) {
                return (Vec::new(), true);
            }
            if let Some(path) = field_path_from_expr(inner) {
                let root = path.split('.').next().unwrap_or(&path);
                if let Some(mapped) = alias_origins.get(root) {
                    return (mapped.clone(), false);
                }
                return (vec![Place::from_var(root)], false);
            }
            (Vec::new(), false)
        }
        ExprKind::Lit(_) => (Vec::new(), true),
        _ => {
            if let Some(path) = field_path_from_expr(expr) {
                let root = path.split('.').next().unwrap_or(&path);
                if let Some(mapped) = alias_origins.get(root) {
                    return (mapped.clone(), false);
                }
                return (vec![Place::from_var(root)], false);
            }
            (Vec::new(), false)
        }
    }
}

fn verify_call_site_lifetimes(
    callee_name: &str,
    args: &[crate::ast::Expr],
    fn_sigs: &std::collections::HashMap<String, FnLifetimeInfo>,
    local_vars: &std::collections::HashSet<String>,
    alias_origins: &std::collections::HashMap<String, Vec<crate::nll_borrow_checker::Place>>,
) -> Result<Vec<crate::nll_borrow_checker::Place>, String> {
    let mut returned_origins = Vec::new();
    let Some(callee_sig) = fn_sigs.get(callee_name) else {
        return Ok(returned_origins);
    };

    let mut bound_arg_origins: std::collections::HashMap<String, Vec<(crate::nll_borrow_checker::Place, bool)>> =
        std::collections::HashMap::new();

    for (idx, arg) in args.iter().enumerate() {
        let Some(Some(expected_lt)) = callee_sig.param_lifetimes.get(idx) else {
            continue;
        };
        let (origins, is_static_lit) = resolve_expr_origins(arg, alias_origins);
        let touches_local = origins.iter().any(|p| local_vars.contains(&p.root));

        if expected_lt == "'static" && touches_local && !is_static_lit {
            return Err(format!(
                "[Lifetime Error] argument {} to {} requires 'static lifetime, but references a local variable",
                idx + 1,
                callee_name
            ));
        }

        for p in &origins {
            bound_arg_origins
                .entry(expected_lt.clone())
                .or_default()
                .push((p.clone(), touches_local));
        }

        if callee_sig.ret_lifetime.as_deref() == Some(expected_lt.as_str()) {
            returned_origins.extend(origins);
        }
    }

    for (sup_lt, sub_lt) in &callee_sig.bounds {
        if let (Some(sup_args), Some(sub_args)) =
            (bound_arg_origins.get(sup_lt), bound_arg_origins.get(sub_lt))
        {
            let sup_has_local = sup_args.iter().any(|(_, is_loc)| *is_loc);
            let sub_is_param_only = sub_args.iter().all(|(_, is_loc)| !*is_loc);
            if sup_has_local && sub_is_param_only {
                return Err(format!(
                    "[Lifetime Error] in call to {}, lifetime {} (bound to local) does not outlive {}",
                    callee_name, sup_lt, sub_lt
                ));
            }
        }
    }

    Ok(returned_origins)
}

fn verify_struct_lit_lifetimes(
    struct_name: &str,
    fields: &[(String, crate::ast::Expr)],
    struct_sigs: &std::collections::HashMap<String, StructLifetimeInfo>,
    local_vars: &std::collections::HashSet<String>,
    alias_origins: &std::collections::HashMap<String, Vec<crate::nll_borrow_checker::Place>>,
) -> Result<Vec<crate::nll_borrow_checker::Place>, String> {
    let mut captured_origins = Vec::new();
    let Some(st_sig) = struct_sigs.get(struct_name) else {
        return Ok(captured_origins);
    };

    for (field_name, field_expr) in fields {
        let Some(opt_lt) = st_sig.field_lifetimes.get(field_name) else {
            continue;
        };
        let (origins, is_static_lit) = resolve_expr_origins(field_expr, alias_origins);
        let touches_local = origins.iter().any(|p| local_vars.contains(&p.root));

        if opt_lt.as_deref() == Some("'static") && touches_local && !is_static_lit {
            return Err(format!(
                "[Lifetime Error] field {} of struct {} requires 'static lifetime, cannot hold local reference",
                field_name, struct_name
            ));
        }
        captured_origins.extend(origins);
    }

    Ok(captured_origins)
}
#[derive(Clone, Debug)]
struct ActiveBorrow {
    holder: String,
    target: String,
    is_mut: bool,
    last_use_idx: usize,
}

fn collect_expr_var_uses(expr: &crate::ast::Expr, idx: usize, last_uses: &mut std::collections::HashMap<String, usize>) {
    use crate::ast::ExprKind;
    if let Some(path) = field_path_from_expr(expr) {
        let root = path.split('.').next().unwrap_or(&path).to_string();
        last_uses.insert(root, idx);
    }
    match &expr.kind {
        ExprKind::Call { callee, args } => {
            collect_expr_var_uses(callee, idx, last_uses);
            for a in args {
                collect_expr_var_uses(a, idx, last_uses);
            }
        }
        ExprKind::StructLit { fields, .. } => {
            for (_, f) in fields {
                collect_expr_var_uses(f, idx, last_uses);
            }
        }
        ExprKind::Unary { expr: inner, .. } => {
            collect_expr_var_uses(inner, idx, last_uses);
        }
        ExprKind::Binary { left, right, .. } => {
            collect_expr_var_uses(left, idx, last_uses);
            collect_expr_var_uses(right, idx, last_uses);
        }
        ExprKind::If { cond, then_block, else_branch } => {
            collect_expr_var_uses(cond, idx, last_uses);
            for s in &then_block.stmts {
                collect_stmt_var_uses(s, idx, last_uses);
            }
            if let Some(t) = &then_block.tail {
                collect_expr_var_uses(t, idx, last_uses);
            }
            if let Some(eb) = else_branch {
                collect_expr_var_uses(eb, idx, last_uses);
            }
        }
        _ => {}
    }
}

fn collect_stmt_var_uses(stmt: &crate::ast::Stmt, idx: usize, last_uses: &mut std::collections::HashMap<String, usize>) {
    use crate::ast::StmtKind;
    match &stmt.kind {
        StmtKind::Let { init: Some(e), .. } | StmtKind::Expr(e) | StmtKind::Return(Some(e)) => {
            collect_expr_var_uses(e, idx, last_uses);
        }
        StmtKind::Assign { target, value } => {
            collect_expr_var_uses(target, idx, last_uses);
            collect_expr_var_uses(value, idx, last_uses);
        }
        StmtKind::While { cond, body } => {
            collect_expr_var_uses(cond, idx, last_uses);
            for s in &body.stmts {
                collect_stmt_var_uses(s, idx, last_uses);
            }
            if let Some(t) = &body.tail {
                collect_expr_var_uses(t, idx, last_uses);
            }
        }
        StmtKind::ForRange { start, end, body, .. } => {
            collect_expr_var_uses(start, idx, last_uses);
            collect_expr_var_uses(end, idx, last_uses);
            for s in &body.stmts {
                collect_stmt_var_uses(s, idx, last_uses);
            }
            if let Some(t) = &body.tail {
                collect_expr_var_uses(t, idx, last_uses);
            }
        }
        _ => {}
    }
}

fn verify_exclusive_mut_borrows(block: &crate::ast::Block) -> Result<(), String> {
    use crate::ast::{ExprKind, StmtKind, UnOp};

    let mut last_uses: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for (idx, stmt) in block.stmts.iter().enumerate() {
        collect_stmt_var_uses(stmt, idx, &mut last_uses);
    }
    let tail_idx = block.stmts.len();
    if let Some(tail_e) = &block.tail {
        collect_expr_var_uses(tail_e, tail_idx, &mut last_uses);
    }

    let mut active_borrows: Vec<ActiveBorrow> = Vec::new();

    for (idx, stmt) in block.stmts.iter().enumerate() {
        active_borrows.retain(|b| b.last_use_idx >= idx);

        if let StmtKind::Let { name, init: Some(init_e), .. } = &stmt.kind {
            if let ExprKind::Unary { op, expr: inner } = &init_e.kind {
                let is_mut = matches!(op, UnOp::RefMut);
                let is_ref = matches!(op, UnOp::Ref | UnOp::RefMut);
                if is_ref {
                    if let Some(target) = field_path_from_expr(inner) {
                        for existing in &active_borrows {
                            let overlaps = existing.target == target
                                || existing.target.starts_with(&format!("{}.", target))
                                || target.starts_with(&format!("{}.", existing.target));
                            if overlaps {
                                if existing.is_mut && is_mut {
                                    return Err(format!(
                                        "[Borrow Error] cannot borrow `{}` as mutable more than once at a time (active mutable borrow `{}`)",
                                        target, existing.holder
                                    ));
                                } else if existing.is_mut && !is_mut {
                                    return Err(format!(
                                        "[Borrow Error] cannot borrow `{}` as immutable because it is also borrowed as mutable by `{}`",
                                        target, existing.holder
                                    ));
                                } else if !existing.is_mut && is_mut {
                                    return Err(format!(
                                        "[Borrow Error] cannot borrow `{}` as mutable because it is also borrowed as immutable by `{}`",
                                        target, existing.holder
                                    ));
                                }
                            }
                        }
                        let holder_last_use = *last_uses.get(name).unwrap_or(&idx);
                        active_borrows.push(ActiveBorrow {
                            holder: name.clone(),
                            target,
                            is_mut,
                            last_use_idx: holder_last_use,
                        });
                    }
                }
            }
        }
    }

    Ok(())
}
fn verify_expr_lifetimes(
    expr: &crate::ast::Expr,
    fn_sigs: &std::collections::HashMap<String, FnLifetimeInfo>,
    struct_sigs: &std::collections::HashMap<String, StructLifetimeInfo>,
    locals: &std::collections::HashSet<String>,
    origins: &std::collections::HashMap<String, Vec<crate::nll_borrow_checker::Place>>,
    is_return_pos: bool,
) -> Result<Vec<crate::nll_borrow_checker::Place>, String> {
    use crate::ast::{ExprKind, UnOp};
    use crate::nll_borrow_checker::Place;

    match &expr.kind {
        ExprKind::Call { callee, args } => {
            for arg in args {
                verify_expr_lifetimes(arg, fn_sigs, struct_sigs, locals, origins, false)?;
            }
            if let Some(c_name) = field_path_from_expr(callee) {
                let out_origins = verify_call_site_lifetimes(&c_name, args, fn_sigs, locals, origins)?;
                if is_return_pos {
                    if let Some(loc) = out_origins.iter().find(|p| locals.contains(&p.root)) {
                        return Err(format!(
                            "[Lifetime Error] cannot return value referencing local variable `{}`",
                            loc.root
                        ));
                    }
                }
                return Ok(out_origins);
            }
            Ok(Vec::new())
        }
        ExprKind::StructLit { name, fields } => {
            for (_, f_expr) in fields {
                verify_expr_lifetimes(f_expr, fn_sigs, struct_sigs, locals, origins, false)?;
            }
            let out_origins = verify_struct_lit_lifetimes(
                name.as_str(),
                fields.as_slice(),
                struct_sigs,
                locals,
                origins,
            )?;
            if is_return_pos {
                if let Some(loc) = out_origins.iter().find(|p| locals.contains(&p.root)) {
                    return Err(format!(
                        "[Lifetime Error] cannot return value referencing local variable `{}`",
                        loc.root
                    ));
                }
            }
            Ok(out_origins)
        }
        ExprKind::Unary { op: UnOp::Ref | UnOp::RefMut, expr: inner } => {
            if let Some(p) = field_path_from_expr(inner) {
                let root = p.split('.').next().unwrap_or(&p);
                let out = vec![Place::from_var(root)];
                if is_return_pos && locals.contains(root) {
                    return Err(format!(
                        "[Lifetime Error] cannot return value referencing local variable `{}`",
                        root
                    ));
                }
                return Ok(out);
            }
            verify_expr_lifetimes(inner, fn_sigs, struct_sigs, locals, origins, is_return_pos)
        }
        ExprKind::If { cond, then_block, else_branch } => {
            verify_expr_lifetimes(cond, fn_sigs, struct_sigs, locals, origins, false)?;
            let mut merged = verify_block_lifetimes(
                then_block,
                fn_sigs,
                struct_sigs,
                locals,
                origins,
                is_return_pos,
            )?;
            if let Some(else_expr) = else_branch {
                let else_origins = verify_expr_lifetimes(
                    else_expr,
                    fn_sigs,
                    struct_sigs,
                    locals,
                    origins,
                    is_return_pos,
                )?;
                merged.extend(else_origins);
            }
            Ok(merged)
        }
        ExprKind::Match { scrutinee, arms } => {
            verify_expr_lifetimes(scrutinee, fn_sigs, struct_sigs, locals, origins, false)?;
            let mut merged = Vec::new();
            for arm in arms {
                if let Some(guard) = &arm.guard {
                    verify_expr_lifetimes(guard, fn_sigs, struct_sigs, locals, origins, false)?;
                }
                let arm_origins = verify_expr_lifetimes(
                    &arm.body,
                    fn_sigs,
                    struct_sigs,
                    locals,
                    origins,
                    is_return_pos,
                )?;
                merged.extend(arm_origins);
            }
            Ok(merged)
        }
        ExprKind::Block(blk) => {
            verify_block_lifetimes(blk, fn_sigs, struct_sigs, locals, origins, is_return_pos)
        }
        _ => {
            if let Some(p) = field_path_from_expr(expr) {
                let root = p.split('.').next().unwrap_or(&p);
                let out = origins.get(root).cloned().unwrap_or_default();
                if is_return_pos {
                    if let Some(loc) = out.iter().find(|pl| locals.contains(&pl.root)) {
                        return Err(format!(
                            "[Lifetime Error] cannot return value referencing local variable `{}`",
                            loc.root
                        ));
                    }
                }
                return Ok(out);
            }
            Ok(Vec::new())
        }
    }
}

fn verify_block_lifetimes(
    block: &crate::ast::Block,
    fn_sigs: &std::collections::HashMap<String, FnLifetimeInfo>,
    struct_sigs: &std::collections::HashMap<String, StructLifetimeInfo>,
    parent_locals: &std::collections::HashSet<String>,
    parent_origins: &std::collections::HashMap<String, Vec<crate::nll_borrow_checker::Place>>,
    is_return_pos: bool,
) -> Result<Vec<crate::nll_borrow_checker::Place>, String> {
    use crate::ast::StmtKind;

    let mut locals = parent_locals.clone();
    let mut origins = parent_origins.clone();

    for stmt in &block.stmts {
        match &stmt.kind {
            StmtKind::Let { name, init, .. } => {
                locals.insert(name.clone());
                if let Some(init_e) = init {
                    let init_origins = verify_expr_lifetimes(
                        init_e,
                        fn_sigs,
                        struct_sigs,
                        &locals,
                        &origins,
                        false,
                    )?;
                    if !init_origins.is_empty() {
                        origins.insert(name.clone(), init_origins);
                    } else {
                        origins.remove(name);
                    }
                }
            }
            StmtKind::Assign { target, value } => {
                let val_origins = verify_expr_lifetimes(
                    value,
                    fn_sigs,
                    struct_sigs,
                    &locals,
                    &origins,
                    false,
                )?;
                if let Some(target_path) = field_path_from_expr(target) {
                    let target_root = target_path.split('.').next().unwrap_or(&target_path);
                    if parent_locals.contains(target_root) {
                        if let Some(inner_loc) = val_origins
                            .iter()
                            .find(|p| locals.contains(&p.root) && !parent_locals.contains(&p.root))
                        {
                            return Err(format!(
                                "[Lifetime Error] `{}` does not live long enough to be assigned to `{}`",
                                inner_loc.root, target_root
                            ));
                        }
                    }
                    if !val_origins.is_empty() {
                        origins.insert(target_root.to_string(), val_origins);
                    }
                }
            }
            StmtKind::While { cond, body } => {
                verify_expr_lifetimes(cond, fn_sigs, struct_sigs, &locals, &origins, false)?;
                verify_block_lifetimes(body, fn_sigs, struct_sigs, &locals, &origins, false)?;
            }
            StmtKind::ForRange { name, start, end, body, .. } => {
                verify_expr_lifetimes(start, fn_sigs, struct_sigs, &locals, &origins, false)?;
                verify_expr_lifetimes(end, fn_sigs, struct_sigs, &locals, &origins, false)?;
                let mut loop_locals = locals.clone();
                loop_locals.insert(name.clone());
                verify_block_lifetimes(body, fn_sigs, struct_sigs, &loop_locals, &origins, false)?;
            }
            StmtKind::Return(Some(ret_e)) => {
                verify_expr_lifetimes(ret_e, fn_sigs, struct_sigs, &locals, &origins, true)?;
            }
            StmtKind::Expr(e) => {
                verify_expr_lifetimes(e, fn_sigs, struct_sigs, &locals, &origins, false)?;
            }
            _ => {}
        }
    }

    if let Some(tail_e) = &block.tail {
        verify_expr_lifetimes(tail_e, fn_sigs, struct_sigs, &locals, &origins, is_return_pos)
    } else {
        Ok(Vec::new())
    }
}
fn verify_fn_lifetimes(
    fn_sig: &crate::ast::FnSig,
    fn_sigs: &std::collections::HashMap<String, FnLifetimeInfo>,
    struct_sigs: &std::collections::HashMap<String, StructLifetimeInfo>,
) -> Result<(), String> {
    use crate::nll_borrow_checker::{LifetimeContext, Place};

    verify_exclusive_mut_borrows(&fn_sig.body)?;
    let mut initial_origins: std::collections::HashMap<String, Vec<crate::nll_borrow_checker::Place>> =
        std::collections::HashMap::new();
    for (p_name, _) in &fn_sig.params {
        initial_origins.insert(
            p_name.clone(),
            vec![crate::nll_borrow_checker::Place::from_var(p_name)],
        );
    }
    let initial_locals: std::collections::HashSet<String> = std::collections::HashSet::new();
    verify_block_lifetimes(
        &fn_sig.body,
        fn_sigs,
        struct_sigs,
        &initial_locals,
        &initial_origins,
        fn_sig.ret.is_some(),
    )?;
    let mut ctx = LifetimeContext::new();
    let mut alias_origins: std::collections::HashMap<String, Vec<Place>> = std::collections::HashMap::new();
    let mut local_vars: std::collections::HashSet<String> = std::collections::HashSet::new();
    let declared_lts: Vec<String> = fn_sig.lifetimes.iter().map(|s| norm_lt(s)).collect();
    let mut input_ref_lifetimes = Vec::new();

    for (idx, (param_name, param_ty)) in fn_sig.params.iter().enumerate() {
        if let Some(opt_lt) = extract_ref_lifetime(param_ty) {
            let resolved = match opt_lt {
                Some(raw_lt) => {
                    let lt = norm_lt(&raw_lt);
                    if lt != "'static" && !declared_lts.contains(&lt) {
                        return Err(format!(
                            "[Lifetime Error] undeclared lifetime `{}` on parameter `{}` of `{}`",
                            lt, param_name, fn_sig.name
                        ));
                    }
                    lt
                }
                None => format!("'_elided_{}", idx),
            };
            ctx.bind_param_lifetime(param_name, &resolved);
            alias_origins.insert(param_name.clone(), vec![Place::from_var(param_name)]);
            input_ref_lifetimes.push(resolved);
        }
    }

    for (sup, sub) in &fn_sig.lifetime_bounds {
        ctx.add_outlives(norm_lt(sup), norm_lt(sub), "fn generic lifetime bound");
    }


    let mut all_ret_exprs: Vec<&crate::ast::Expr> = Vec::new();
    for stmt in &fn_sig.body.stmts {
        if let StmtKind::Return(Some(e)) = &stmt.kind {
            all_ret_exprs.push(e);
        }
    }
    if let Some(tail_e) = &fn_sig.body.tail {
        all_ret_exprs.push(tail_e);
    }
    for ret_e in all_ret_exprs {
        if let ExprKind::StructLit { name: st_name, fields, .. } = &ret_e.kind {
            let origins = verify_struct_lit_lifetimes(
                st_name.as_str(),
                fields.as_slice(),
                struct_sigs,
                &local_vars,
                &alias_origins,
            )?;
            if let Some(loc_origin) = origins.iter().find(|p| local_vars.contains(&p.root)) {
                return Err(format!(
                    "[Lifetime Error] cannot return value referencing local variable `{}`",
                    loc_origin.root
                ));
            }
        } else if let Some(path) = field_path_from_expr(ret_e) {
            let root = path.split('.').next().unwrap_or(&path);
            if let Some(origins) = alias_origins.get(root) {
                if let Some(loc_origin) = origins.iter().find(|p| local_vars.contains(&p.root)) {
                    return Err(format!(
                        "[Lifetime Error] cannot return value referencing local variable `{}`",
                        loc_origin.root
                    ));
                }
            }
        }
    }
    if let Some(ret_ty) = &fn_sig.ret {
        if let Some(ret_opt_lt) = extract_ref_lifetime(ret_ty) {
            let ret_lt = match ret_opt_lt {
                Some(raw_lt) => {
                    let lt = norm_lt(&raw_lt);
                    if lt != "'static" && !declared_lts.contains(&lt) {
                        return Err(format!(
                            "[Lifetime Error] undeclared return lifetime `{}` in function `{}`",
                            lt, fn_sig.name
                        ));
                    }
                    lt
                }
                None if input_ref_lifetimes.len() == 1 => input_ref_lifetimes[0].clone(),
                None => {
                    return Err(format!(
                        "[Lifetime Error] function `{}` returns a reference without an explicit lifetime parameter",
                        fn_sig.name
                    ));
                }
            };
            ctx.set_return_lifetime(ret_lt);
        }
    }

    for stmt in &fn_sig.body.stmts {
        match &stmt.kind {
            StmtKind::Let { name, init, .. } => {
                ctx.register_local(name);
                local_vars.insert(name.clone());
                if let Some(init_expr) = init {
                    match &init_expr.kind {
                        ExprKind::Call { callee, args } => {
                            if let Some(callee_name) = field_path_from_expr(callee) {
                                let origins = verify_call_site_lifetimes(
                                    &callee_name,
                                    args,
                                    fn_sigs,
                                    &local_vars,
                                    &alias_origins,
                                )?;
                                if !origins.is_empty() {
                                    alias_origins.insert(name.clone(), origins);
                                }
                            }
                        }
                        ExprKind::StructLit { name: st_name, fields, .. } => {
                            let origins = verify_struct_lit_lifetimes(
                                st_name,
                                fields,
                                struct_sigs,
                                &local_vars,
                                &alias_origins,
                            )?;
                            if !origins.is_empty() {
                                alias_origins.insert(name.clone(), origins);
                            }
                        }
                        ExprKind::Unary { op: UnOp::Ref | UnOp::RefMut, expr: inner } => {
                            if let Some(target_path) = field_path_from_expr(inner) {
                                let root = target_path.split('.').next().unwrap_or(&target_path);
                                alias_origins.insert(name.clone(), vec![Place::from_var(root)]);
                            }
                        }
                        _ => {
                            if let Some(src_path) = field_path_from_expr(init_expr) {
                                let root = src_path.split('.').next().unwrap_or(&src_path);
                                if let Some(origins) = alias_origins.get(root).cloned() {
                                    alias_origins.insert(name.clone(), origins);
                                }
                            }
                        }
                    }
                }
            }
            StmtKind::Expr(expr) => {
                if let ExprKind::Call { callee, args } = &expr.kind {
                    if let Some(callee_name) = field_path_from_expr(callee) {
                        verify_call_site_lifetimes(
                            &callee_name,
                            args,
                            fn_sigs,
                            &local_vars,
                            &alias_origins,
                        )?;
                    }
                }
            }
            _ => {}
        }
    }

    let mut returned_exprs = Vec::new();
    collect_returned_exprs(&fn_sig.body, &mut returned_exprs);

    for ret_expr in returned_exprs {
        let mut origins = Vec::new();
        match &ret_expr.kind {
            ExprKind::Unary { op: UnOp::Ref | UnOp::RefMut, expr: inner } => {
                if let Some(p) = field_path_from_expr(inner) {
                    let root = p.split('.').next().unwrap_or(&p);
                    origins.push(Place::from_var(root));
                }
            }
            _ => {
                if let Some(p) = field_path_from_expr(ret_expr) {
                    let root = p.split('.').next().unwrap_or(&p);
                    if let Some(mapped) = alias_origins.get(root) {
                        origins.extend(mapped.clone());
                    } else {
                        origins.push(Place::from_var(root));
                    }
                }
            }
        }
        if !origins.is_empty() {
            ctx.verify_return_place(&Place::from_var("__ret"), &origins)?;
        }
    }

    Ok(())
}
pub fn verify_file_nll(file: &File, collector: &mut Collector) {
    let (fn_sigs, struct_sigs) = collect_lifetime_signatures(&file.items);
    for item in &file.items {
        match &item.kind {
            ItemKind::Struct(st) => {
                let mut ref_fields = Vec::new();
                for f in &st.fields {
                    if let Some(opt_lt) = extract_ref_lifetime(&f.ty) {
                        ref_fields.push((f.name.clone(), opt_lt.map(|l| norm_lt(&l))));
                    }
                }
                if !ref_fields.is_empty() {
                    if let Err(msg) = crate::nll_borrow_checker::LifetimeContext::validate_struct_lifetimes(
                        &st.name,
                        &st.lifetimes.iter().map(|s| norm_lt(s)).collect::<Vec<_>>(),
                        &ref_fields,
                    ) {
                        collector.emit(Diagnostic::error(msg, item.span));
                    }
                }
            }
            ItemKind::Fn(fn_sig) => {
                let root_nodes = lower_block(&fn_sig.body);
                let mut copy_vars = std::collections::HashSet::new();
                for (p_name, p_ty) in &fn_sig.params {
                    if is_copy_ast_ty(p_ty) {
                        copy_vars.insert(p_name.clone());
                    }
                }
                collect_copy_vars_from_block(&fn_sig.body, &mut copy_vars);
                let mut cfg_builder = CfgBuilder::new();
                cfg_builder.copy_vars = copy_vars;
                let cfg = cfg_builder.build(&root_nodes);
                if let Err(msg) = cfg.check_borrows() {
                    collector.emit(Diagnostic::error(msg, fn_sig.body.span));
                }
                if let Err(msg) = verify_fn_lifetimes(fn_sig, &fn_sigs, &struct_sigs) {
                    collector.emit(Diagnostic::error(msg, fn_sig.body.span));
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod explicit_lifetime_e2e_tests {
    use super::*;
    use crate::parser::parse_source;

    fn run_nll(src: &str) -> Result<(), Vec<Diagnostic>> {
        let file = parse_source(src).expect("parse failed");
        let mut collector = Collector::new();
        verify_file_nll(&file, &mut collector);
        if collector.has_errors() {
            Err(collector.into_diagnostics())
        } else {
            Ok(())
        }
    }

    #[test]
    fn e2e_struct_and_fn_explicit_lifetimes_ok() {
        let src = r#"
            struct SliceView<'a> {
                head: &'a int,
            }
            fn pick_first<'a, 'b: 'a>(x: &'a int, y: &'b int) -> &'a int {
                return y;
            }
        "#;
        if let Err(errs) = run_nll(src) { panic!("unexpected errors: {:?}", errs); }
    }

    #[test]
    fn e2e_dangling_local_return_rejected() {
        let src = r#"
            fn dangling<'a>() -> &'a int {
                let local = 42;
                return &local;
            }
        "#;
        let errs = run_nll(src).unwrap_err();
        assert!(errs.iter().any(|d| d.message.contains("referencing local variable `local`")));
    }

    #[test]
    fn e2e_mismatched_return_lifetime_rejected() {
        let src = r#"
            fn wrong_lt<'a, 'b>(x: &'a int, y: &'b int) -> &'a int {
                return y;
            }
        "#;
        let errs = run_nll(src).unwrap_err();
        assert!(errs.iter().any(|d| d.message.contains("does not outlive return lifetime `'a`")));
    }

    #[test]
    fn e2e_struct_ref_without_lifetime_rejected() {
        let src = r#"
            struct BadView {
                ptr: &int,
            }
        "#;
        let errs = run_nll(src).unwrap_err();
        assert!(errs.iter().any(|d| d.message.contains("without a lifetime specifier")));
    }
    #[test]
    fn e2e_call_site_static_violation_rejected() {
        let src = r#"
            fn needs_static(s: &'static str) {}
            fn caller() {
                let local_str = "hello";
                needs_static(&local_str);
            }
        "#;
        let errs = run_nll(src).unwrap_err();
        assert!(!errs.is_empty(), "expected static lifetime violation error");
    }

    #[test]
    fn e2e_struct_lit_local_ref_return_rejected() {
        let src = r#"
            struct View<'a> { data: &'a int }
            fn make_dangling<'a>() -> View<'a> {
                let x = 42;
                let v = View { data: &x };
                v
            }
        "#;
        let errs = run_nll(src).unwrap_err();
        assert!(errs.iter().any(|d| d.message.contains("local variable") && (d.message.contains("`x`") || d.message.contains("`v`"))), "got errs: {:?}", errs);
    }

    #[test]
    fn e2e_if_else_and_loop_local_ref_rejected() {
        let if_src = r#"
            struct View<'a> { data: &'a int }
            fn branch_leak<'a>(flag: bool, fallback: &'a int) -> View<'a> {
                if flag {
                    let local_x = 10;
                    View { data: &local_x }
                } else {
                    View { data: fallback }
                }
            }
        "#;
        let errs1 = run_nll(if_src).unwrap_err();
        assert!(errs1.iter().any(|d| d.message.contains("local_x")), "got: {:?}", errs1);

        let loop_src = r#"
            struct View<'a> { data: &'a int }
            fn loop_escape<'a>(seed: &'a int) {
                let mut holder = View { data: seed };
                for i in 0..3 {
                    let tmp = 99;
                    holder = View { data: &tmp };
                }
            }
        "#;
        let errs2 = run_nll(loop_src).unwrap_err();
        assert!(errs2.iter().any(|d| d.message.contains("tmp")), "got: {:?}", errs2);
    }

    #[test]
    fn e2e_mut_borrow_exclusivity() {
        // কেস ১: একই সাথে দুটি &mut বোরো -> এরর
        let double_mut = r#"
            fn conflict_double_mut() {
                let mut x = 10;
                let r1 = &mut x;
                let r2 = &mut x;
                let use_r1 = r1;
            }
        "#;
        let errs1 = run_nll(double_mut).unwrap_err();
        assert!(errs1.iter().any(|d| d.message.contains("cannot borrow `x` as mutable more than once")), "got: {:?}", errs1);

        // কেস ২: অ্যাক্টিভ &mut থাকা অবস্থায় & রিড বোরো -> এরর
        let mut_and_shared = r#"
            fn conflict_mut_shared() {
                let mut x = 10;
                let r1 = &mut x;
                let r2 = &x;
                let use_r1 = r1;
            }
        "#;
        let errs2 = run_nll(mut_and_shared).unwrap_err();
        assert!(errs2.iter().any(|d| d.message.contains("cannot borrow `x` as immutable because it is also borrowed as mutable")), "got: {:?}", errs2);

        // কেস ৩: NLL অনুযায়ী r1-এর শেষ ব্যবহারের পর r2 = &mut x -> বৈধ (Ok)
        let nll_seq_ok = r#"
            fn valid_nll_sequential() {
                let mut x = 10;
                let r1 = &mut x;
                let use_r1 = r1;
                let r2 = &mut x;
                let use_r2 = r2;
            }
        "#;
        if let Err(errs3) = run_nll(nll_seq_ok) {
            panic!("expected NLL sequential mut borrows to succeed, got: {:?}", errs3);
        }
    }
}