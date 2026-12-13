use crate::diagnostics::Emitter;
use crate::ast::{Block, Expr, ExprKind, File, FnSig, ItemKind, Stmt, StmtKind, UnOp};
use crate::cfg_builder::{CfgAstNode, CfgBuilder, CfgExpr};
use crate::diagnostics::{Collector, Diagnostic};
use crate::nll_borrow_checker::BorrowKind;

/// Aster-এর আসল `Expr` নোডকে `CfgExpr`-এ রূপান্তর করে
fn lower_ast_expr(expr: &Expr) -> CfgExpr {
    match &expr.kind {
        ExprKind::Lit(_) => CfgExpr::Literal,
        ExprKind::Path(segments) => {
            if let Some(first) = segments.first() {
                CfgExpr::Var(first.clone())
            } else {
                CfgExpr::Literal
            }
        }
        ExprKind::Unary { op, expr: inner } => match op {
            UnOp::Ref => {
                if let ExprKind::Path(segs) = &inner.kind {
                    if let Some(src) = segs.first() {
                        return CfgExpr::Borrow {
                            source: src.clone(),
                            kind: BorrowKind::Shared,
                        };
                    }
                }
                lower_ast_expr(inner)
            }
            UnOp::RefMut => {
                if let ExprKind::Path(segs) = &inner.kind {
                    if let Some(src) = segs.first() {
                        return CfgExpr::Borrow {
                            source: src.clone(),
                            kind: BorrowKind::Mutable,
                        };
                    }
                }
                lower_ast_expr(inner)
            }
            _ => lower_ast_expr(inner),
        },
        ExprKind::Binary { left, right, .. } => {
            CfgExpr::BinaryOp(Box::new(lower_ast_expr(left)), Box::new(lower_ast_expr(right)))
        }
        ExprKind::Call { callee, args } => {
            let callee_name = match &callee.kind {
                ExprKind::Path(segs) => segs.last().cloned().unwrap_or_else(|| "__fn".into()),
                _ => "__fn".into(),
            };
            CfgExpr::Call {
                callee: callee_name,
                args: args.iter().map(lower_ast_expr).collect(),
            }
        }
        ExprKind::Paren(inner) | ExprKind::Try { inner } | ExprKind::Await { inner } | ExprKind::Cast { expr: inner, .. } => {
            lower_ast_expr(inner)
        }
        ExprKind::Field { object, .. } => lower_ast_expr(object),
        ExprKind::Index { object, index } => {
            CfgExpr::BinaryOp(Box::new(lower_ast_expr(object)), Box::new(lower_ast_expr(index)))
        }
        ExprKind::Tuple(items) | ExprKind::Array(items) => {
            if items.is_empty() {
                CfgExpr::Literal
            } else {
                let mut acc = lower_ast_expr(&items[0]);
                for it in &items[1..] {
                    acc = CfgExpr::BinaryOp(Box::new(acc), Box::new(lower_ast_expr(it)));
                }
                acc
            }
        }
        ExprKind::StructLit { fields, .. } => {
            if fields.is_empty() {
                CfgExpr::Literal
            } else {
                let mut acc = lower_ast_expr(&fields[0].1);
                for (_, val) in &fields[1..] {
                    acc = CfgExpr::BinaryOp(Box::new(acc), Box::new(lower_ast_expr(val)));
                }
                acc
            }
        }
        ExprKind::Block(_) | ExprKind::If { .. } | ExprKind::Match { .. } | ExprKind::Closure { .. } => {
            CfgExpr::Literal
        }
    }
}

/// মূল ভ্যারিয়েবল নাম বের করার হেল্পার (Assign টার্গেটের জন্য)
fn extract_place_root(expr: &Expr) -> Option<String> {
    match &expr.kind {
        ExprKind::Path(segs) => segs.first().cloned(),
        ExprKind::Field { object, .. } | ExprKind::Index { object, .. } => extract_place_root(object),
        ExprKind::Unary { op: UnOp::Deref, expr: inner } => extract_place_root(inner),
        _ => None,
    }
}

/// Aster-এর `Block` কে `Vec<CfgAstNode>`-এ রূপান্তর করে
pub fn lower_ast_block(block: &Block) -> Vec<CfgAstNode> {
    let mut nodes = Vec::new();
    for stmt in &block.stmts {
        lower_ast_stmt(stmt, &mut nodes);
    }
    if let Some(tail) = &block.tail {
        lower_expr_as_nodes(tail, &mut nodes);
    }
    nodes
}

fn lower_expr_as_nodes(expr: &Expr, out: &mut Vec<CfgAstNode>) {
    match &expr.kind {
        ExprKind::If { cond, then_block, else_branch } => {
            let else_nodes = else_branch.as_ref().map(|eb| {
                let mut v = Vec::new();
                lower_expr_as_nodes(eb, &mut v);
                v
            });
            out.push(CfgAstNode::If {
                cond: lower_ast_expr(cond),
                then_branch: lower_ast_block(then_block),
                else_branch: else_nodes,
            });
        }
        ExprKind::Match { scrutinee, arms } => {
            out.push(CfgAstNode::ExprStmt(lower_ast_expr(scrutinee)));
            for arm in arms {
                let mut arm_nodes = Vec::new();
                lower_expr_as_nodes(&arm.body, &mut arm_nodes);
                out.push(CfgAstNode::Block(arm_nodes));
            }
        }
        ExprKind::Block(blk) => {
            out.push(CfgAstNode::Block(lower_ast_block(blk)));
        }
        _ => {
            out.push(CfgAstNode::ExprStmt(lower_ast_expr(expr)));
        }
    }
}

fn lower_ast_stmt(stmt: &Stmt, out: &mut Vec<CfgAstNode>) {
    match &stmt.kind {
        StmtKind::Let { name, init, .. } => {
            out.push(CfgAstNode::Let {
                name: name.clone(),
                init: init.as_ref().map(lower_ast_expr),
            });
        }
        StmtKind::Assign { target, value } => {
            if let Some(root_var) = extract_place_root(target) {
                out.push(CfgAstNode::Assign {
                    target: root_var,
                    value: lower_ast_expr(value),
                });
            } else {
                out.push(CfgAstNode::ExprStmt(lower_ast_expr(value)));
            }
        }
        StmtKind::Expr(expr) => {
            lower_expr_as_nodes(expr, out);
        }
        StmtKind::Return(opt_expr) => {
            out.push(CfgAstNode::Return(opt_expr.as_ref().map(lower_ast_expr)));
        }
        StmtKind::While { cond, body } => {
            out.push(CfgAstNode::While {
                cond: lower_ast_expr(cond),
                body: lower_ast_block(body),
            });
        }
        StmtKind::ForRange { name, start, end, body } => {
            out.push(CfgAstNode::Let {
                name: name.clone(),
                init: Some(lower_ast_expr(start)),
            });
            let mut loop_body = Vec::new();
            loop_body.push(CfgAstNode::ExprStmt(CfgExpr::Var(name.clone())));
            loop_body.extend(lower_ast_block(body));
            out.push(CfgAstNode::While {
                cond: lower_ast_expr(end),
                body: loop_body,
            });
        }
        StmtKind::Break(_) | StmtKind::Continue => {}
    }
}

/// একটি ফাংশনের ওপর NLL Borrow Check রান করে
fn verify_fn_nll(sig: &FnSig, collector: &mut Collector) {
    let mut nodes = Vec::new();
    for (param_name, _) in &sig.params {
        nodes.push(CfgAstNode::Let {
            name: param_name.clone(),
            init: None,
        });
    }
    nodes.extend(lower_ast_block(&sig.body));

    let cfg = CfgBuilder::new().build(&nodes);
    if let Err(err_msg) = cfg.check_borrows() {
        collector.emit(Diagnostic::error(
            format!("NLL Borrow Check failed in `{}`: {}", sig.name, err_msg),
            sig.body.span,
        ));
    }
}

/// পুরো Aster `File`-এর সব ফাংশন ও মেথডে NLL ভ্যালিডেশন চালায়
pub fn verify_file_nll(file: &File, collector: &mut Collector) {
    for item in &file.items {
        match &item.kind {
            ItemKind::Fn(sig) => verify_fn_nll(sig, collector),
            ItemKind::Impl(imp) => {
                for method in &imp.methods {
                    verify_fn_nll(method, collector);
                }
            }
            ItemKind::ModInline(_, sub_items) => {
                let sub_file = File {
                    items: sub_items.clone(),
                    span: item.span,
                };
                verify_file_nll(&sub_file, collector);
            }
            _ => {}
        }
    }
}