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
                let cfg = CfgBuilder::new().build(&root_nodes);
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
}