//! Control-flow helpers used by the checker.

use crate::ast::{Block, Expr, ExprKind, Stmt, StmtKind};

/// True if any statement in the block performs a `return`.
pub(crate) fn block_has_return(block: &Block) -> bool {
    block.stmts.iter().any(stmt_has_return)
}

/// True if the statement (recursively) contains a `return`.
pub(crate) fn stmt_has_return(stmt: &Stmt) -> bool {
    match &stmt.kind {
        StmtKind::Return(_) => true,
        StmtKind::Expr(e) => expr_has_return(e),
        StmtKind::While { body, .. } => block_has_return(body),
        StmtKind::ForRange { body, .. } => block_has_return(body),
        _ => false,
    }
}

/// True if the expression (recursively) contains a `return`.
pub(crate) fn expr_has_return(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::If {
            then_block,
            else_branch,
            ..
        } => {
            if block_has_return(then_block) {
                return true;
            }
            if let Some(e) = else_branch {
                if expr_has_return(e) {
                    return true;
                }
            }
            false
        }
        ExprKind::Block(b) => block_has_return(b),
        // P5-p10-L3b: match diverges iff all arms diverge (each arm's body
        // contains a return; empty match not valid so guard !arms.is_empty()).
        ExprKind::Match { arms, .. } => {
            !arms.is_empty() && arms.iter().all(|a| expr_has_return(&a.body))
        }
        _ => false,
    }
}
