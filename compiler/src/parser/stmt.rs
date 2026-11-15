//! Block and statement parsing.

use super::Parser;
use crate::ast::{Block, Expr, ExprKind, Lit, Stmt, StmtKind};
use crate::lexer::{Span, TokenKind};

impl Parser {
    pub(crate) fn parse_block(&mut self) -> Block {
        let start = self.current_span();
        let mut stmts = Vec::new();
        let mut tail = None;

        if !self.expect(TokenKind::LBrace, "`{`") {
            return Block {
                stmts,
                tail,
                span: start,
            };
        }

        loop {
            if self.at(TokenKind::RBrace) || matches!(self.current(), TokenKind::Eof) {
                break;
            }

            let stmt_start = self.current_span();
            let kind_opt = self.parse_one_stmt_kind();
            let kind = match kind_opt {
                StmtResult::Stmt(k) => Some(k),
                StmtResult::Stmts(ks) => {
                    let span: Span = stmt_start.merge(self.prev_span());
                    for k in ks {
                        stmts.push(Stmt { kind: k, span });
                    }
                    None
                }
                StmtResult::Tail(e) => {
                    tail = Some(Box::new(e));
                    break;
                }
                StmtResult::Skipped => None,
            };
            if let Some(kind) = kind {
                let span: Span = stmt_start.merge(self.prev_span());
                stmts.push(Stmt { kind, span });
            }
        }

        self.expect(TokenKind::RBrace, "`}`");
        Block {
            stmts,
            tail,
            span: start.merge(self.prev_span()),
        }
    }

    fn parse_destructure_fields(&mut self) -> Vec<DestructureNode> {
        let mut nodes = Vec::new();
        if self.at(TokenKind::RBrace) {
            return nodes;
        }
        loop {
            if self.at(TokenKind::DotDot) {
                self.bump();
                nodes.push(DestructureNode::Rest);
            } else {
                let fname = self.expect_ident().unwrap_or_default();
                if self.at(TokenKind::Colon) {
                    self.bump();
                    let _nested_name = self.expect_ident().unwrap_or_default();
                    if !self.at(TokenKind::LBrace) {
                        self.error("expected `{` in nested destructure");
                        break;
                    }
                    self.bump();
                    let sub = self.parse_destructure_fields();
                    self.expect(TokenKind::RBrace, "`}`");
                    nodes.push(DestructureNode::Nested {
                        field_name: fname,
                        sub,
                    });
                } else {
                    nodes.push(DestructureNode::Simple {
                        field_name: fname.clone(),
                        bind_name: fname,
                    });
                }
            }
            if !self.eat(TokenKind::Comma) {
                break;
            }
            if self.at(TokenKind::RBrace) {
                break;
            }
        }
        nodes
    }

    fn parse_one_stmt_kind(&mut self) -> StmtResult {
        match self.current() {
            TokenKind::Let | TokenKind::LetBangla => {
                self.bump();
                let mutable = self.eat(TokenKind::Mut);
                // Array destructure: let (a, b) = src; -> let a = src[0]; let b = src[1];
                if self.at(TokenKind::LParen) {
                    self.bump();
                    let mut binds: Vec<String> = Vec::new();
                    loop {
                        if self.at(TokenKind::RParen) { break; }
                        let (id, _) = self.take_ident_span();
                        if id.is_empty() {
                            self.error("expected identifier in array destructure");
                            return StmtResult::Skipped;
                        }
                        binds.push(id);
                        if !self.eat(TokenKind::Comma) { break; }
                    }
                    self.expect(TokenKind::RParen, ")");
                    self.expect(TokenKind::Assign, "=");
                    let source = self.parse_expr(0);
                    self.expect(TokenKind::Semicolon, ";");
                    let mut kinds = Vec::new();
                    for (idx, bind) in binds.iter().enumerate() {
                        let access = Expr::new(
                            ExprKind::Index {
                                object: Box::new(source.clone()),
                                index: Box::new(Expr::new(
                                    ExprKind::Lit(Lit::Int(idx.to_string())),
                                    source.span,
                                )),
                            },
                            source.span,
                        );
                        kinds.push(StmtKind::Let {
                            mutable: false,
                            name: bind.clone(),
                            ty: None,
                            init: Some(access),
                        });
                    }
                    return StmtResult::Stmts(kinds);
                }
                let (name, _) = self.take_ident_span();
                // Step 7b/7c: destructure `let Struct { f1, nested: N { f2 }, .. } = src;`
                if self.at(TokenKind::LBrace) && !name.is_empty() {
                    self.bump(); // consume `{`
                    let nodes = self.parse_destructure_fields();
                    self.expect(TokenKind::RBrace, "`}`");
                    self.expect(TokenKind::Assign, "`=`");
                    let source = self.parse_expr(0);
                    self.expect(TokenKind::Semicolon, "`;`");
                    let mut kinds = Vec::new();
                    flatten_destructure(&nodes, &[], &source, &mut kinds);
                    return StmtResult::Stmts(kinds);
                }
                // Normal let
                let ty = if self.eat(TokenKind::Colon) {
                    Some(self.parse_ty())
                } else {
                    None
                };
                let init = if self.eat(TokenKind::Assign) {
                    Some(self.parse_expr(0))
                } else {
                    None
                };
                self.expect(TokenKind::Semicolon, "`;`");
                StmtResult::Stmt(StmtKind::Let {
                    mutable,
                    name,
                    ty,
                    init,
                })
            }
            TokenKind::While | TokenKind::WhileBangla => {
                self.bump();
                let cond = self.parse_expr_cond(0);
                let body = self.parse_block();
                StmtResult::Stmt(StmtKind::While { cond, body })
            }
            TokenKind::For | TokenKind::ForBangla => {
                self.bump();
                let name = self.expect_ident().unwrap_or_default();
                self.expect(TokenKind::In, "`in`");
                let start = self.parse_expr(0);
                self.expect(TokenKind::DotDot, "`..`");
                let end = self.parse_expr(0);
                let body = self.parse_block();
                StmtResult::Stmt(StmtKind::ForRange {
                    name,
                    start,
                    end,
                    body,
                })
            }
            TokenKind::Return | TokenKind::ReturnBangla => {
                self.bump();
                let e = if self.at(TokenKind::Semicolon) {
                    None
                } else {
                    Some(self.parse_expr(0))
                };
                self.expect(TokenKind::Semicolon, "`;`");
                StmtResult::Stmt(StmtKind::Return(e))
            }
            TokenKind::Break | TokenKind::BreakBangla => {
                self.bump();
                let e = if self.at(TokenKind::Semicolon) {
                    None
                } else {
                    Some(self.parse_expr(0))
                };
                self.expect(TokenKind::Semicolon, "`;`");
                StmtResult::Stmt(StmtKind::Break(e))
            }
            TokenKind::Continue | TokenKind::ContinueBangla => {
                self.bump();
                self.expect(TokenKind::Semicolon, "`;`");
                StmtResult::Stmt(StmtKind::Continue)
            }
            _ => {
                let expr = self.parse_expr(0);
                // Compound assign desugar: x += y -> x = x + y
                let compound_op: Option<crate::ast::BinOp> = match self.current() {
                    TokenKind::AddAssign => Some(crate::ast::BinOp::Add),
                    TokenKind::SubAssign => Some(crate::ast::BinOp::Sub),
                    TokenKind::MulAssign => Some(crate::ast::BinOp::Mul),
                    TokenKind::DivAssign => Some(crate::ast::BinOp::Div),
                    TokenKind::ModAssign => Some(crate::ast::BinOp::Rem),
                    _ => None,
                };
                if let Some(op) = compound_op {
                    self.bump();
                    let rhs = self.parse_expr(0);
                    self.expect(TokenKind::Semicolon, "`;`");
                    let span = expr.span.merge(rhs.span);
                    let lhs_clone = expr.clone();
                    let value = crate::ast::Expr::new(
                        crate::ast::ExprKind::Binary {
                            op,
                            left: Box::new(lhs_clone),
                            right: Box::new(rhs),
                        },
                        span,
                    );
                    StmtResult::Stmt(StmtKind::Assign { target: expr, value })
                } else if self.eat(TokenKind::Assign) {
                    let value = self.parse_expr(0);
                    self.expect(TokenKind::Semicolon, "`;`");
                    StmtResult::Stmt(StmtKind::Assign {
                        target: expr,
                        value,
                    })
                } else if self.eat(TokenKind::Semicolon) {
                    StmtResult::Stmt(StmtKind::Expr(expr))
                } else if self.at(TokenKind::RBrace) {
                    StmtResult::Tail(expr)
                } else if is_block_like(&expr) {
                    StmtResult::Stmt(StmtKind::Expr(expr))
                } else {
                    self.error("expected `;` or `}`");
                    if !matches!(self.current(), TokenKind::Eof) {
                        self.bump();
                    }
                    StmtResult::Skipped
                }
            }
        }
    }
}

#[derive(Debug)]
enum DestructureNode {
    Simple {
        field_name: String,
        bind_name: String,
    },
    Nested {
        field_name: String,
        sub: Vec<DestructureNode>,
    },
    Rest,
}

fn build_field_chain(source: &Expr, path: &[String]) -> Expr {
    let mut expr = source.clone();
    for name in path {
        let span = expr.span;
        expr = Expr::new(
            ExprKind::Field {
                object: Box::new(expr),
                name: name.clone(),
            },
            span,
        );
    }
    expr
}

fn flatten_destructure(
    nodes: &[DestructureNode],
    prefix: &[String],
    source: &Expr,
    out: &mut Vec<StmtKind>,
) {
    for node in nodes {
        match node {
            DestructureNode::Simple {
                field_name,
                bind_name,
            } => {
                let mut path: Vec<String> = prefix.to_vec();
                path.push(field_name.clone());
                let access = build_field_chain(source, &path);
                out.push(StmtKind::Let {
                    mutable: false,
                    name: bind_name.clone(),
                    ty: None,
                    init: Some(access),
                });
            }
            DestructureNode::Nested { field_name, sub } => {
                let mut new_prefix = prefix.to_vec();
                new_prefix.push(field_name.clone());
                flatten_destructure(sub, &new_prefix, source, out);
            }
            DestructureNode::Rest => {}
        }
    }
}

fn is_block_like(e: &Expr) -> bool {
    matches!(e.kind, ExprKind::If { .. } | ExprKind::Block(_))
}

enum StmtResult {
    Stmt(StmtKind),
    Stmts(Vec<StmtKind>),
    Tail(Expr),
    Skipped,
}
