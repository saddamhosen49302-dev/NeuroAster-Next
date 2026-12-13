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

pub fn verify_file_nll(file: &File, collector: &mut Collector) {
    for item in &file.items {
        if let ItemKind::Fn(fn_sig) = &item.kind {
            let root_nodes = lower_block(&fn_sig.body);
            let cfg = CfgBuilder::new().build(&root_nodes);
            if let Err(msg) = cfg.check_borrows() {
                collector.emit(Diagnostic::error(msg, fn_sig.body.span));
            }
        }
    }
}