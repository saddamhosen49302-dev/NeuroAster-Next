//! Block and statement parsing.

use super::Parser;
use crate::ast::{BinOp, Block, Expr, ExprKind, Lit, Stmt, StmtKind};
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
                if let Some(Expr { kind: ExprKind::Array(elems), .. }) = &init {
                    self.array_lengths.insert(name.clone(), elems.len());
                }
                let is_str_init = match init.as_ref().map(|e| &e.kind) {
                    Some(ExprKind::Lit(Lit::Str(_))) => true,
                    Some(ExprKind::Call { callee, .. }) => matches!(
                        &callee.kind,
                        ExprKind::Path(segs) if segs.len() == 1 && matches!(
                            segs[0].as_str(),
                            "aster_str_trim" | "aster_str_trim_start" | "aster_str_trim_end" | "aster_str_to_uppercase" | "aster_str_to_lowercase" | "aster_str_replace" | "aster_str_substring" | "aster_str_repeat" | "aster_str_pad_left" | "aster_str_pad_right"
                        )
                    ),
                    _ => false,
                };
                if is_str_init {
                    self.string_vars.insert(name.clone());
                }
                // Slice B: track struct var candidates for Vec-style for-in
                if ty.is_some() || matches!(init.as_ref().map(|e| &e.kind), Some(ExprKind::StructLit { .. })) {
                    self.struct_var_candidates.insert(name.clone());
                }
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
                let iter_expr = self.parse_expr_cond(0);

                // Range iteration (desugar to while + counter):
                //   for i in START..END { body }
                //     ↓
                //   let mut __for_range_N = START;
                //   while __for_range_N < END {
                //       let i = __for_range_N;
                //       body
                //       __for_range_N = __for_range_N + 1;
                //   }
                // This makes range iteration work on every backend that
                // supports while+let+assign (was previously ForRange-only-on-C).
                if self.eat(TokenKind::DotDot) {
                    let end = self.parse_expr_cond(0);
                    let body = self.parse_block();
                    let span = iter_expr.span;

                    let id = self.for_counter;
                    self.for_counter += 1;
                    let ctr_name = format!("__for_range_{}", id);

                    // let mut __for_range_N = START;
                    let init_stmt = StmtKind::Let {
                        mutable: true,
                        name: ctr_name.clone(),
                        ty: None,
                        init: Some(iter_expr),
                    };

                    // cond: __for_range_N < END
                    let cond = Expr::new(
                        ExprKind::Binary {
                            op: BinOp::Lt,
                            left: Box::new(Expr::new(
                                ExprKind::Path(vec![ctr_name.clone()]),
                                span,
                            )),
                            right: Box::new(end),
                        },
                        span,
                    );

                    // while body:
                    //   let i = __for_range_N;
                    //   <body stmts>
                    //   __for_range_N = __for_range_N + 1;
                    let mut while_stmts: Vec<Stmt> = Vec::new();
                    while_stmts.push(Stmt {
                        kind: StmtKind::Let {
                            mutable: false,
                            name: name.clone(),
                            ty: None,
                            init: Some(Expr::new(
                                ExprKind::Path(vec![ctr_name.clone()]),
                                span,
                            )),
                        },
                        span,
                    });
                    while_stmts.extend(body.stmts.iter().cloned());
                    while_stmts.push(Stmt {
                        kind: StmtKind::Assign {
                            target: Expr::new(ExprKind::Path(vec![ctr_name.clone()]), span),
                            value: Expr::new(
                                ExprKind::Binary {
                                    op: BinOp::Add,
                                    left: Box::new(Expr::new(
                                        ExprKind::Path(vec![ctr_name.clone()]),
                                        span,
                                    )),
                                    right: Box::new(Expr::new(
                                        ExprKind::Lit(Lit::Int("1".into())),
                                        span,
                                    )),
                                },
                                span,
                            ),
                        },
                        span,
                    });

                    let while_body = Block {
                        stmts: while_stmts,
                        tail: body.tail,
                        span: body.span,
                    };

                    return StmtResult::Stmts(vec![
                        init_stmt,
                        StmtKind::While {
                            cond,
                            body: while_body,
                        },
                    ]);
                }

                // Collection iteration (Slice 1): for x in [1, 2, 3] { ... }
                if self.at(TokenKind::LBrace) {
                    let body = self.parse_block();
                    // (array_len, index_source, is_vec)
                    let (array_len, index_source, is_vec): (usize, Option<String>, bool) = match &iter_expr.kind {
                        ExprKind::Array(elems) => (elems.len(), None, false),
                        ExprKind::Path(segs) if segs.len() == 1 => {
                            match self.array_lengths.get(&segs[0]).copied() {
                                Some(n) => (n, Some(segs[0].clone()), false),
                                None if self.struct_var_candidates.contains(&segs[0]) => {
                                    // Vec<T> style: use .length() and .get(i) at codegen
                                    (0, Some(segs[0].clone()), true)
                                }
                                None => {
                                    self.error(format!("for x in `{}`: variable not tracked; use `let {} = [literal]` for arrays, or `let {}: Vec<T> = ...` for struct iteration", segs[0], segs[0], segs[0]));
                                    return StmtResult::Skipped;
                                }
                            }
                        }
                        _ => {
                            self.error("for x in <expr> only supports inline array literals [1,2,3], `let v = [...]`, or Vec<T> struct variables");
                            return StmtResult::Skipped;
                        }
                    };
                    let span = iter_expr.span;
                    let id = self.for_counter;
                    self.for_counter += 1;
                    let idx_name = format!("__for_idx_{}", id);
                    let arr_name = format!("__for_arr_{}", id);

                    // For inline array literal: need temp binding (C backend rejects inline index).
                    // For variable case: use directly (avoid move).
                    let arr_stmt_opt: Option<StmtKind> = match &index_source {
                        None => Some(StmtKind::Let {
                            mutable: false,
                            name: arr_name.clone(),
                            ty: None,
                            init: Some(iter_expr.clone()),
                        }),
                        Some(_) => None,
                    };
                    let arr_ref = match &index_source {
                        None => Expr::new(ExprKind::Path(vec![arr_name.clone()]), span),
                        Some(var) => Expr::new(ExprKind::Path(vec![var.clone()]), span),
                    };

                    // let mut __for_idx_N = 0;
                    let init_stmt = StmtKind::Let {
                        mutable: true,
                        name: idx_name.clone(),
                        ty: None,
                        init: Some(Expr::new(
                            ExprKind::Lit(Lit::Int("0".into())),
                            span,
                        )),
                    };

                    // cond: __for_idx_N < N
                    let cond_rhs = if is_vec {
                        // v.length()
                        Expr::new(
                            ExprKind::Call {
                                callee: Box::new(Expr::new(
                                    ExprKind::Field {
                                        object: Box::new(arr_ref.clone()),
                                        name: "length".into(),
                                    },
                                    span,
                                )),
                                args: vec![],
                            },
                            span,
                        )
                    } else {
                        Expr::new(ExprKind::Lit(Lit::Int(array_len.to_string())), span)
                    };
                    let cond = Expr::new(
                        ExprKind::Binary {
                            op: BinOp::Lt,
                            left: Box::new(Expr::new(
                                ExprKind::Path(vec![idx_name.clone()]),
                                span,
                            )),
                            right: Box::new(cond_rhs),
                        },
                        span,
                    );

                    // while body (Vec<Stmt>, NOT Vec<StmtKind>):
                    //   let x = iter_expr[idx];
                    //   <original body stmts>
                    //   idx = idx + 1;
                    let iter_item_expr = if is_vec {
                        // v.get(idx)
                        Expr::new(
                            ExprKind::Call {
                                callee: Box::new(Expr::new(
                                    ExprKind::Field {
                                        object: Box::new(arr_ref.clone()),
                                        name: "get".into(),
                                    },
                                    span,
                                )),
                                args: vec![Expr::new(ExprKind::Path(vec![idx_name.clone()]), span)],
                            },
                            span,
                        )
                    } else {
                        // v[idx]
                        Expr::new(
                            ExprKind::Index {
                                object: Box::new(arr_ref.clone()),
                                index: Box::new(Expr::new(
                                    ExprKind::Path(vec![idx_name.clone()]),
                                    span,
                                )),
                            },
                            span,
                        )
                    };
                    let mut while_stmts: Vec<Stmt> = Vec::new();
                    while_stmts.push(Stmt {
                        kind: StmtKind::Let {
                            mutable: false,
                            name: name.clone(),
                            ty: None,
                            init: Some(iter_item_expr),
                        },
                        span,
                    });
                    while_stmts.extend(body.stmts.iter().cloned());
                    while_stmts.push(Stmt {
                        kind: StmtKind::Assign {
                            target: Expr::new(ExprKind::Path(vec![idx_name.clone()]), span),
                            value: Expr::new(
                                ExprKind::Binary {
                                    op: BinOp::Add,
                                    left: Box::new(Expr::new(
                                        ExprKind::Path(vec![idx_name.clone()]),
                                        span,
                                    )),
                                    right: Box::new(Expr::new(
                                        ExprKind::Lit(Lit::Int("1".into())),
                                        span,
                                    )),
                                },
                                span,
                            ),
                        },
                        span,
                    });

                    let while_body = Block {
                        stmts: while_stmts,
                        tail: body.tail,
                        span: body.span,
                    };

                    let mut out_stmts = Vec::new();
                    if let Some(arr_stmt) = arr_stmt_opt {
                        out_stmts.push(arr_stmt);
                    }
                    out_stmts.push(init_stmt);
                    out_stmts.push(StmtKind::While {
                        cond,
                        body: while_body,
                    });
                    return StmtResult::Stmts(out_stmts);
                }

                self.error("expected `..` or `{` after `for ... in ...`");
                StmtResult::Skipped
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
