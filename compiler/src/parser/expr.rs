//! Expression parsing with Pratt precedence climbing.

use super::Parser;
use crate::ast::{BinOp, Expr, ExprKind, Lit, MatchArm, Pattern, UnOp, Ty};
use crate::lexer::{Span, TokenKind};

impl Parser {
    fn is_string_expr(&self, expr: &Expr) -> bool {
        match &expr.kind {
            ExprKind::Path(segs) => segs.len() == 1 && self.string_vars.contains(&segs[0]),
            ExprKind::Lit(Lit::Str(_)) => true,
            ExprKind::Call { callee, .. } => matches!(
                &callee.kind,
                ExprKind::Path(segs)
                    if segs.len() == 1
                        && matches!(
                            segs[0].as_str(),
                            "aster_str_trim"
                                | "aster_str_to_uppercase"
                                | "aster_str_to_lowercase"
                                | "aster_str_replace"
                                | "aster_str_substring"
                                | "aster_str_repeat"
                                | "aster_str_pad_left"
                                | "aster_str_pad_right"
                                | "aster_str_trim_start"
                                | "aster_str_trim_end"
                                | "aster_strcat"
                        )
            ),
            _ => false,
        }
    }


    pub(crate) fn parse_expr(&mut self, min_bp: u8) -> Expr {
        self.parse_expr_ctx(min_bp, true)
    }

    pub(crate) fn parse_expr_cond(&mut self, min_bp: u8) -> Expr {
        self.parse_expr_ctx(min_bp, false)
    }

    fn parse_expr_ctx(&mut self, min_bp: u8, allow_struct_lit: bool) -> Expr {
        let mut lhs = self.parse_unary(allow_struct_lit);

        loop {
            // Postfix cast: `expr as Ty`. Binding power 11 — tighter than
            // Mul (10) so `a * b as T` = `a * (b as T)`, but looser than
            // unary so `-x as T` = `(-x) as T` (matches Rust).
            if self.at(TokenKind::As) && min_bp <= 11 {
                self.bump();
                let ty = self.parse_ty();
                let span = lhs.span.merge(self.prev_span());
                lhs = Expr::new(ExprKind::Cast { expr: Box::new(lhs), ty }, span);
                continue;
            }
            let (op, bp) = match self.current() {
                TokenKind::OrOr => (BinOp::Or, 1),
                TokenKind::AndAnd => (BinOp::And, 2),
                TokenKind::Or => (BinOp::BitOr, 3),
                TokenKind::Xor => (BinOp::BitXor, 4),
                TokenKind::And => (BinOp::BitAnd, 5),
                TokenKind::Eq => (BinOp::Eq, 6),
                TokenKind::Neq => (BinOp::Ne, 6),
                TokenKind::Lt => (BinOp::Lt, 7),
                TokenKind::Le => (BinOp::Le, 7),
                TokenKind::Gt => (BinOp::Gt, 7),
                TokenKind::Ge => (BinOp::Ge, 7),
                TokenKind::LeftShift => (BinOp::Shl, 8),
                TokenKind::RightShift => (BinOp::Shr, 8),
                TokenKind::Plus => (BinOp::Add, 9),
                TokenKind::Minus => (BinOp::Sub, 9),
                TokenKind::Star => (BinOp::Mul, 10),
                TokenKind::Slash => (BinOp::Div, 10),
                TokenKind::Percent => (BinOp::Rem, 10),
                _ => break,
            };

            if bp < min_bp { break; }

            self.bump();
            let rhs = self.parse_expr_ctx(bp + 1, allow_struct_lit);
            let span = lhs.span.merge(rhs.span);
            lhs = Expr::new(ExprKind::Binary { op, left: Box::new(lhs), right: Box::new(rhs) }, span);
        }

        lhs
    }

    fn parse_unary(&mut self, allow_struct_lit: bool) -> Expr {
        let start = self.current_span();
        match self.current() {
            TokenKind::Or => self.parse_closure(allow_struct_lit),
            TokenKind::Minus => {
                self.bump();
                let inner = self.parse_unary(allow_struct_lit);
                Expr::new(ExprKind::Unary { op: UnOp::Neg, expr: Box::new(inner) }, start.merge(self.prev_span()))
            }
            TokenKind::Not => {
                self.bump();
                let inner = self.parse_unary(allow_struct_lit);
                Expr::new(ExprKind::Unary { op: UnOp::Not, expr: Box::new(inner) }, start.merge(self.prev_span()))
            }
            TokenKind::Tilde => {
                self.bump();
                let inner = self.parse_unary(allow_struct_lit);
                Expr::new(ExprKind::Unary { op: UnOp::BitNot, expr: Box::new(inner) }, start.merge(self.prev_span()))
            }
            TokenKind::Star => {
                self.bump();
                let inner = self.parse_unary(allow_struct_lit);
                Expr::new(ExprKind::Unary { op: UnOp::Deref, expr: Box::new(inner) }, start.merge(self.prev_span()))
            }
            TokenKind::And => {
                self.bump();
                let op = if self.eat(TokenKind::Mut) { UnOp::RefMut } else { UnOp::Ref };
                let inner = self.parse_unary(allow_struct_lit);
                Expr::new(ExprKind::Unary { op, expr: Box::new(inner) }, start.merge(self.prev_span()))
            }
            _ => self.parse_postfix(allow_struct_lit),
        }
    }

    fn parse_postfix(&mut self, allow_struct_lit: bool) -> Expr {
        let mut expr = self.parse_primary(allow_struct_lit);

        loop {
            match self.current() {
                TokenKind::Dot => {
                    self.bump();
                    // P3b-p3 + P5-async-MVP: `.await` postfix produces
                    // ExprKind::Await node. Codegen emits `aster_await_<T>`
                    // helper (identity for MVP; real suspension at P5).
                    if self.at(TokenKind::Await) {
                        self.bump(); // consume `await`
                        let await_span = expr.span.merge(self.prev_span());
                        expr = Expr::new(
                            ExprKind::Await { inner: Box::new(expr) },
                            await_span,
                        );
                        continue;
                    }
                    let (name, _) = self.take_ident_span();
                    // Track #4: `.starts_with(pre)` / `.ends_with(suf)` on string expr
                    if (name == "starts_with" || name == "ends_with")
                        && self.at(TokenKind::LParen)
                        && self.is_string_expr(&expr)
                    {
                        let helper = if name == "starts_with" {
                            "aster_str_starts_with"
                        } else {
                            "aster_str_ends_with"
                        };
                        self.bump();
                        let arg = self.parse_expr(0);
                        self.expect(TokenKind::RParen, "`)`");
                        let span = expr.span.merge(self.prev_span());
                        let var_expr = expr.clone();
                        expr = Expr::new(
                            ExprKind::Call {
                                callee: Box::new(Expr::new(
                                    ExprKind::Path(vec![helper.into()]),
                                    span,
                                )),
                                args: vec![var_expr, arg],
                            },
                            span,
                        );
                        continue;
                    }
                    // Track #4: `.index_of(sub)` on string expr -> aster_str_index_of(s, sub)
                    if name == "index_of" && self.at(TokenKind::LParen) && self.is_string_expr(&expr) {
                        self.bump();
                        let arg = self.parse_expr(0);
                        self.expect(TokenKind::RParen, "`)`");
                        let span = expr.span.merge(self.prev_span());
                        let var_expr = expr.clone();
                        expr = Expr::new(
                            ExprKind::Call {
                                callee: Box::new(Expr::new(
                                    ExprKind::Path(vec!["aster_str_index_of".into()]),
                                    span,
                                )),
                                args: vec![var_expr, arg],
                            },
                            span,
                        );
                        continue;
                    }
                    // Track #4: `.is_empty()` on string expr -> aster_str_is_empty(s)
                    if name == "is_empty" && self.at(TokenKind::LParen) && self.is_string_expr(&expr) {
                        self.bump();
                        self.expect(TokenKind::RParen, "`)`");
                        let span = expr.span.merge(self.prev_span());
                        let var_expr = expr.clone();
                        expr = Expr::new(
                            ExprKind::Call {
                                callee: Box::new(Expr::new(
                                    ExprKind::Path(vec!["aster_str_is_empty".into()]),
                                    span,
                                )),
                                args: vec![var_expr],
                            },
                            span,
                        );
                        continue;
                    }
                    // Track #4: `.contains(sub)` on string expr -> aster_str_contains(s, sub)
                    if name == "contains" && self.at(TokenKind::LParen) && self.is_string_expr(&expr) {
                        self.bump();
                        let arg = self.parse_expr(0);
                        self.expect(TokenKind::RParen, "`)`");
                        let span = expr.span.merge(self.prev_span());
                        let var_expr = expr.clone();
                        expr = Expr::new(
                            ExprKind::Call {
                                callee: Box::new(Expr::new(
                                    ExprKind::Path(vec!["aster_str_contains".into()]),
                                    span,
                                )),
                                args: vec![var_expr, arg],
                            },
                            span,
                        );
                        continue;
                    }
                    // Track #4: `.to_uppercase()` / `.to_lowercase()` on string expr
                    if (name == "to_uppercase" || name == "to_lowercase")
                        && self.at(TokenKind::LParen)
                        && self.is_string_expr(&expr)
                    {
                        let helper = if name == "to_uppercase" {
                            "aster_str_to_uppercase"
                        } else {
                            "aster_str_to_lowercase"
                        };
                        self.bump();
                        self.expect(TokenKind::RParen, "`)`");
                        let span = expr.span.merge(self.prev_span());
                        let var_expr = expr.clone();
                        expr = Expr::new(
                            ExprKind::Call {
                                callee: Box::new(Expr::new(
                                    ExprKind::Path(vec![helper.into()]),
                                    span,
                                )),
                                args: vec![var_expr],
                            },
                            span,
                        );
                        continue;
                    }
                    // Track #4: `.replace(from, to)` on string expr -> aster_str_replace(s, from, to)
                    if name == "replace" && self.at(TokenKind::LParen) && self.is_string_expr(&expr) {
                        self.bump();
                        let from_arg = self.parse_expr(0);
                        self.expect(TokenKind::Comma, "`,`");
                        let to_arg = self.parse_expr(0);
                        self.expect(TokenKind::RParen, "`)`");
                        let span = expr.span.merge(self.prev_span());
                        let var_expr = expr.clone();
                        expr = Expr::new(
                            ExprKind::Call {
                                callee: Box::new(Expr::new(
                                    ExprKind::Path(vec!["aster_str_replace".into()]),
                                    span,
                                )),
                                args: vec![var_expr, from_arg, to_arg],
                            },
                            span,
                        );
                        continue;
                    }
                    // Track #4: `.repeat(count)` on string expr -> aster_str_repeat(s, count)
                    if name == "repeat" && self.at(TokenKind::LParen) && self.is_string_expr(&expr) {
                        self.bump();
                        let count_arg = self.parse_expr(0);
                        self.expect(TokenKind::RParen, "`)`");
                        let span = expr.span.merge(self.prev_span());
                        let var_expr = expr.clone();
                        expr = Expr::new(
                            ExprKind::Call {
                                callee: Box::new(Expr::new(
                                    ExprKind::Path(vec!["aster_str_repeat".into()]),
                                    span,
                                )),
                                args: vec![var_expr, count_arg],
                            },
                            span,
                        );
                        continue;
                    }
                    // Track #4: `.pad_left(width, ch)` on string expr -> aster_str_pad_left(s, width, ch)
                    if name == "pad_left" && self.at(TokenKind::LParen) && self.is_string_expr(&expr) {
                        self.bump();
                        let width_arg = self.parse_expr(0);
                        self.expect(TokenKind::Comma, "`,`");
                        let ch_arg = self.parse_expr(0);
                        self.expect(TokenKind::RParen, "`)`");
                        let span = expr.span.merge(self.prev_span());
                        let var_expr = expr.clone();
                        expr = Expr::new(
                            ExprKind::Call {
                                callee: Box::new(Expr::new(
                                    ExprKind::Path(vec!["aster_str_pad_left".into()]),
                                    span,
                                )),
                                args: vec![var_expr, width_arg, ch_arg],
                            },
                            span,
                        );
                        continue;
                    }
                    // Track #4: `.pad_right(width, ch)` on string expr -> aster_str_pad_right(s, width, ch)
                    if name == "pad_right" && self.at(TokenKind::LParen) && self.is_string_expr(&expr) {
                        self.bump();
                        let width_arg = self.parse_expr(0);
                        self.expect(TokenKind::Comma, "`,`");
                        let ch_arg = self.parse_expr(0);
                        self.expect(TokenKind::RParen, "`)`");
                        let span = expr.span.merge(self.prev_span());
                        let var_expr = expr.clone();
                        expr = Expr::new(
                            ExprKind::Call {
                                callee: Box::new(Expr::new(
                                    ExprKind::Path(vec!["aster_str_pad_right".into()]),
                                    span,
                                )),
                                args: vec![var_expr, width_arg, ch_arg],
                            },
                            span,
                        );
                        continue;
                    }
                    // Track #4: `.trim_start()` / `.trim_end()` on string expr
                    if (name == "trim_start" || name == "trim_end") && self.at(TokenKind::LParen) && self.is_string_expr(&expr) {
                        self.bump();
                        self.expect(TokenKind::RParen, "`)`");
                        let span = expr.span.merge(self.prev_span());
                        let var_expr = expr.clone();
                        let helper = if name == "trim_start" { "aster_str_trim_start" } else { "aster_str_trim_end" };
                        expr = Expr::new(
                            ExprKind::Call {
                                callee: Box::new(Expr::new(
                                    ExprKind::Path(vec![helper.into()]),
                                    span,
                                )),
                                args: vec![var_expr],
                            },
                            span,
                        );
                        continue;
                    }
                    // Track #4: `.substring(start, end)` on string expr -> aster_str_substring(s, start, end)
                    if name == "substring" && self.at(TokenKind::LParen) && self.is_string_expr(&expr) {
                        self.bump();
                        let start_arg = self.parse_expr(0);
                        self.expect(TokenKind::Comma, "`,`");
                        let end_arg = self.parse_expr(0);
                        self.expect(TokenKind::RParen, "`)`");
                        let span = expr.span.merge(self.prev_span());
                        let var_expr = expr.clone();
                        expr = Expr::new(
                            ExprKind::Call {
                                callee: Box::new(Expr::new(
                                    ExprKind::Path(vec!["aster_str_substring".into()]),
                                    span,
                                )),
                                args: vec![var_expr, start_arg, end_arg],
                            },
                            span,
                        );
                        continue;
                    }
                    // Track #4: `.char_at(idx)` on string expr -> aster_str_char_at(s, idx)
                    if name == "char_at" && self.at(TokenKind::LParen) && self.is_string_expr(&expr) {
                        self.bump();
                        let idx_arg = self.parse_expr(0);
                        self.expect(TokenKind::RParen, "`)`");
                        let span = expr.span.merge(self.prev_span());
                        let var_expr = expr.clone();
                        expr = Expr::new(
                            ExprKind::Call {
                                callee: Box::new(Expr::new(
                                    ExprKind::Path(vec!["aster_str_char_at".into()]),
                                    span,
                                )),
                                args: vec![var_expr, idx_arg],
                            },
                            span,
                        );
                        continue;
                    }
                    // Track #4: `.trim()` on string expr -> aster_str_trim(s)
                    if name == "trim" && self.at(TokenKind::LParen) && self.is_string_expr(&expr) {
                        self.bump();
                        self.expect(TokenKind::RParen, "`)`");
                        let span = expr.span.merge(self.prev_span());
                        let var_expr = expr.clone();
                        expr = Expr::new(
                            ExprKind::Call {
                                callee: Box::new(Expr::new(
                                    ExprKind::Path(vec!["aster_str_trim".into()]),
                                    span,
                                )),
                                args: vec![var_expr],
                            },
                            span,
                        );
                        continue;
                    }
                    // Track #4: .split(sep) on string expr -> aster_str_split(s, sep)
                    if name == "split" && self.at(TokenKind::LParen) && self.is_string_expr(&expr) {
                        self.bump();
                        let sep_expr = self.parse_expr(0);
                        self.expect(TokenKind::RParen, ")");
                        let span = expr.span.merge(self.prev_span());
                        expr = Expr::new(
                            ExprKind::Call {
                                callee: Box::new(Expr::new(
                                    ExprKind::Path(vec!["aster_str_split".into()]),
                                    span,
                                )),
                                args: vec![expr, sep_expr],
                            },
                            span,
                        );
                        continue;
                    }
                    // Track #4: `.len()` on string expr -> strlen(s)
                    if name == "len" && self.at(TokenKind::LParen) && self.is_string_expr(&expr) {
                        self.bump();
                        self.expect(TokenKind::RParen, "`)`");
                        let span = expr.span.merge(self.prev_span());
                        let var_expr = expr.clone();
                        expr = Expr::new(
                            ExprKind::Call {
                                callee: Box::new(Expr::new(
                                    ExprKind::Path(vec!["strlen".into()]),
                                    span,
                                )),
                                args: vec![var_expr],
                            },
                            span,
                        );
                        continue;
                    }
                    // Slice 2: `.min()` / `.max()` on a tracked const-array
                    // Unrolls to nested min()/max() calls using the existing
                    // 2-arg builtin (sema-checked, all backends).
                    if (name == "min" || name == "max") && self.at(TokenKind::LParen) {
                        if let ExprKind::Path(segs) = &expr.kind {
                            if segs.len() == 1 {
                                if let Some(&count) = self.array_lengths.get(&segs[0]) {
                                    self.bump(); // consume `(`
                                    self.expect(TokenKind::RParen, "`)`");
                                    let span = expr.span.merge(self.prev_span());
                                    let arr_var = segs[0].clone();
                                    let fn_name = name.clone();
                                    if count == 0 {
                                        // Undefined for empty; emit 0 as neutral default
                                        expr = Expr::new(ExprKind::Lit(Lit::Int("0".into())), span);
                                    } else if count == 1 {
                                        expr = Expr::new(
                                            ExprKind::Index {
                                                object: Box::new(Expr::new(ExprKind::Path(vec![arr_var.clone()]), span)),
                                                index: Box::new(Expr::new(ExprKind::Lit(Lit::Int("0".into())), span)),
                                            },
                                            span,
                                        );
                                    } else {
                                        // Linear nested: min(v[0], min(v[1], min(v[2], ...)))
                                        let mut acc = Expr::new(
                                            ExprKind::Index {
                                                object: Box::new(Expr::new(ExprKind::Path(vec![arr_var.clone()]), span)),
                                                index: Box::new(Expr::new(ExprKind::Lit(Lit::Int((count - 1).to_string())), span)),
                                            },
                                            span,
                                        );
                                        for i in (0..count - 1).rev() {
                                            let elem = Expr::new(
                                                ExprKind::Index {
                                                    object: Box::new(Expr::new(ExprKind::Path(vec![arr_var.clone()]), span)),
                                                    index: Box::new(Expr::new(ExprKind::Lit(Lit::Int(i.to_string())), span)),
                                                },
                                                span,
                                            );
                                            acc = Expr::new(
                                                ExprKind::Call {
                                                    callee: Box::new(Expr::new(ExprKind::Path(vec![fn_name.clone()]), span)),
                                                    args: vec![elem, acc],
                                                },
                                                span,
                                            );
                                        }
                                        expr = acc;
                                    }
                                    continue;
                                }
                            }
                        }
                    }
                    // Slice 3: `.product()`, `.first()`, `.last()` on const-arrays
                    if (name == "product" || name == "first" || name == "last") && self.at(TokenKind::LParen) {
                        if let ExprKind::Path(segs) = &expr.kind {
                            if segs.len() == 1 {
                                if let Some(&count) = self.array_lengths.get(&segs[0]) {
                                    self.bump();
                                    self.expect(TokenKind::RParen, "`)`");
                                    let span = expr.span.merge(self.prev_span());
                                    let arr_var = segs[0].clone();
                                    if name == "first" {
                                        if count == 0 {
                                            self.error("`.first()` on empty array is undefined");
                                            continue;
                                        }
                                        expr = Expr::new(ExprKind::Index {
                                            object: Box::new(Expr::new(ExprKind::Path(vec![arr_var]), span)),
                                            index: Box::new(Expr::new(ExprKind::Lit(Lit::Int("0".into())), span)),
                                        }, span);
                                        continue;
                                    }
                                    if name == "last" {
                                        if count == 0 {
                                            self.error("`.last()` on empty array is undefined");
                                            continue;
                                        }
                                        expr = Expr::new(ExprKind::Index {
                                            object: Box::new(Expr::new(ExprKind::Path(vec![arr_var]), span)),
                                            index: Box::new(Expr::new(ExprKind::Lit(Lit::Int((count-1).to_string())), span)),
                                        }, span);
                                        continue;
                                    }
                                    // name == "product"
                                    if count == 0 {
                                        expr = Expr::new(ExprKind::Lit(Lit::Int("1".into())), span);
                                    } else {
                                        let mut acc = Expr::new(ExprKind::Index {
                                            object: Box::new(Expr::new(ExprKind::Path(vec![arr_var.clone()]), span)),
                                            index: Box::new(Expr::new(ExprKind::Lit(Lit::Int("0".into())), span)),
                                        }, span);
                                        for i in 1..count {
                                            let elem = Expr::new(ExprKind::Index {
                                                object: Box::new(Expr::new(ExprKind::Path(vec![arr_var.clone()]), span)),
                                                index: Box::new(Expr::new(ExprKind::Lit(Lit::Int(i.to_string())), span)),
                                            }, span);
                                            acc = Expr::new(ExprKind::Binary {
                                                op: BinOp::Mul,
                                                left: Box::new(acc),
                                                right: Box::new(elem),
                                            }, span);
                                        }
                                        expr = acc;
                                    }
                                    continue;
                                }
                            }
                        }
                    }
                    // Slice 1: `.sum()` on a tracked const-array
                    // Desugars to (v[0] + v[1] + ... + v[N-1]) at parse time.
                    // No closures, no loops, no block expressions — works on
                    // every backend that handles Index + BinOp::Add.
                    if name == "sum" && self.at(TokenKind::LParen) {
                        if let ExprKind::Path(segs) = &expr.kind {
                            if segs.len() == 1 {
                                if let Some(&count) = self.array_lengths.get(&segs[0]) {
                                    self.bump(); // consume `(`
                                    self.expect(TokenKind::RParen, "`)`");
                                    let span = expr.span.merge(self.prev_span());
                                    let arr_var = segs[0].clone();
                                    if count == 0 {
                                        expr = Expr::new(ExprKind::Lit(Lit::Int("0".into())), span);
                                    } else {
                                        let mut acc = Expr::new(
                                            ExprKind::Index {
                                                object: Box::new(Expr::new(ExprKind::Path(vec![arr_var.clone()]), span)),
                                                index: Box::new(Expr::new(ExprKind::Lit(Lit::Int("0".into())), span)),
                                            },
                                            span,
                                        );
                                        for i in 1..count {
                                            let elem = Expr::new(
                                                ExprKind::Index {
                                                    object: Box::new(Expr::new(ExprKind::Path(vec![arr_var.clone()]), span)),
                                                    index: Box::new(Expr::new(ExprKind::Lit(Lit::Int(i.to_string())), span)),
                                                },
                                                span,
                                            );
                                            acc = Expr::new(
                                                ExprKind::Binary {
                                                    op: BinOp::Add,
                                                    left: Box::new(acc),
                                                    right: Box::new(elem),
                                                },
                                                span,
                                            );
                                        }
                                        expr = acc;
                                    }
                                    continue;
                                }
                            }
                        }
                    }
                    // Slice A: `.len()` on a tracked const-array (Slice 2)
                    // rewrites to `Lit::Int(count)` at parse time. No backend
                    // change needed.
                    if (name == "any" || name == "all") && self.at(TokenKind::LParen) {
                        if let ExprKind::Path(segs) = &expr.kind {
                            if segs.len() == 1 {
                                if let Some(&count) = self.array_lengths.get(&segs[0]) {
                                    self.bump(); // consume `(`
                                    let closure_expr = self.parse_expr(0);
                                    self.expect(TokenKind::RParen, "`)`");
                                    let span = expr.span.merge(self.prev_span());
                                    let arr_var = segs[0].clone();
                                    let make_elem = |i: usize, s: crate::lexer::Span, v: &str| {
                                        Expr::new(ExprKind::Index {
                                            object: Box::new(Expr::new(ExprKind::Path(vec![v.to_string()]), s)),
                                            index: Box::new(Expr::new(ExprKind::Lit(Lit::Int(i.to_string())), s)),
                                        }, s)
                                    };
                                    if count == 0 {
                                        let val = name == "all";
                                        expr = Expr::new(ExprKind::Lit(Lit::Bool(val)), span);
                                    } else {
                                        // A-lite: substitute closure param inline. Output AST
                                        // contains NO Closure nodes, so every backend that handles
                                        // BinOp::Eq/Or/And can compile it — including WASM/PLC-ST.
                                        let (param_name, body_expr) = match &closure_expr.kind {
                                            ExprKind::Closure { params, body, .. } if params.len() == 1 => {
                                                (params[0].0.clone(), (**body).clone())
                                            }
                                            _ => {
                                                self.error(".any() / .all() requires a closure with exactly 1 parameter");
                                                continue;
                                            }
                                        };
                                        let make_cmp = |i: usize| {
                                            let elem = make_elem(i, span, &arr_var);
                                            subst_closure_param(&body_expr, &param_name, &elem)
                                        };
                                        let mut acc = make_cmp(0);
                                        let binop = if name == "any" { BinOp::Or } else { BinOp::And };
                                        for i in 1..count {
                                            let cmp = make_cmp(i);
                                            acc = Expr::new(ExprKind::Binary {
                                                op: binop,
                                                left: Box::new(acc),
                                                right: Box::new(cmp),
                                            }, span);
                                        }
                                        expr = acc;
                                    }
                                    continue;
                                }
                            }
                        }
                    }
                    if (name == "contains" || name == "index_of") && self.at(TokenKind::LParen) {
                        if let ExprKind::Path(segs) = &expr.kind {
                            if segs.len() == 1 {
                                if let Some(&count) = self.array_lengths.get(&segs[0]) {
                                    self.bump(); // consume `(`
                                    let needle = self.parse_expr(0);
                                    self.expect(TokenKind::RParen, "`)`");
                                    let span = expr.span.merge(self.prev_span());
                                    let arr_var = segs[0].clone();
                                    let make_elem = |i: usize, s: crate::lexer::Span, v: &str| {
                                        Expr::new(ExprKind::Index {
                                            object: Box::new(Expr::new(ExprKind::Path(vec![v.to_string()]), s)),
                                            index: Box::new(Expr::new(ExprKind::Lit(Lit::Int(i.to_string())), s)),
                                        }, s)
                                    };
                                    if name == "contains" {
                                        if count == 0 {
                                            expr = Expr::new(ExprKind::Lit(Lit::Bool(false)), span);
                                        } else {
                                            let mut acc = Expr::new(ExprKind::Binary {
                                                op: BinOp::Eq,
                                                left: Box::new(make_elem(0, span, &arr_var)),
                                                right: Box::new(needle.clone()),
                                            }, span);
                                            for i in 1..count {
                                                let cmp = Expr::new(ExprKind::Binary {
                                                    op: BinOp::Eq,
                                                    left: Box::new(make_elem(i, span, &arr_var)),
                                                    right: Box::new(needle.clone()),
                                                }, span);
                                                acc = Expr::new(ExprKind::Binary {
                                                    op: BinOp::Or,
                                                    left: Box::new(acc),
                                                    right: Box::new(cmp),
                                                }, span);
                                            }
                                            expr = acc;
                                        }
                                    } else {
                                        // index_of: nested if-expr chain
                                        let neg_one = Expr::new(ExprKind::Lit(Lit::Int("-1".into())), span);
                                        if count == 0 {
                                            expr = neg_one;
                                        } else {
                                            let mut acc = neg_one;
                                            for i in (0..count).rev() {
                                                let cmp = Expr::new(ExprKind::Binary {
                                                    op: BinOp::Eq,
                                                    left: Box::new(make_elem(i, span, &arr_var)),
                                                    right: Box::new(needle.clone()),
                                                }, span);
                                                let then_block = crate::ast::Block {
                                                    stmts: vec![],
                                                    tail: Some(Box::new(Expr::new(ExprKind::Lit(Lit::Int(i.to_string())), span))),
                                                    span,
                                                };
                                                let else_block = crate::ast::Block {
                                                    stmts: vec![],
                                                    tail: Some(Box::new(acc)),
                                                    span,
                                                };
                                                acc = Expr::new(ExprKind::If {
                                                    cond: Box::new(cmp),
                                                    then_block,
                                                    else_branch: Some(Box::new(Expr::new(ExprKind::Block(else_block), span))),
                                                }, span);
                                            }
                                            expr = acc;
                                        }
                                    }
                                    continue;
                                }
                            }
                        }
                    }
                    if name == "is_empty" && self.at(TokenKind::LParen) {
                        if let ExprKind::Path(segs) = &expr.kind {
                            if segs.len() == 1 {
                                if let Some(&count) = self.array_lengths.get(&segs[0]) {
                                    self.bump();
                                    self.expect(TokenKind::RParen, "`)`");
                                    let span = expr.span.merge(self.prev_span());
                                    expr = Expr::new(
                                        ExprKind::Lit(Lit::Bool(count == 0)),
                                        span,
                                    );
                                    continue;
                                }
                            }
                        }
                    }
                    if (name == "len" || name == "count") && self.at(TokenKind::LParen) {
                        if let ExprKind::Path(segs) = &expr.kind {
                            if segs.len() == 1 {
                                if let Some(&count) = self.array_lengths.get(&segs[0]) {
                                    self.bump(); // consume `(`
                                    self.expect(TokenKind::RParen, "`)`");
                                    let span = expr.span.merge(self.prev_span());
                                    expr = Expr::new(
                                        ExprKind::Lit(Lit::Int(count.to_string())),
                                        span,
                                    );
                                    continue;
                                }
                            }
                        }
                    }
                    let span = expr.span.merge(self.prev_span());
                    expr = Expr::new(ExprKind::Field { object: Box::new(expr), name }, span);
                }
                TokenKind::LBracket => {
                    self.bump();
                    let index = self.parse_expr(0);
                    self.expect(TokenKind::RBracket, "`]`");
                    let span = expr.span.merge(self.prev_span());
                    expr = Expr::new(ExprKind::Index { object: Box::new(expr), index: Box::new(index) }, span);
                }
                TokenKind::LParen => {
                    self.bump();
                    let mut args = Vec::new();
                    if !self.at(TokenKind::RParen) {
                        loop {
                            args.push(self.parse_expr(0));
                            if !self.eat(TokenKind::Comma) { break; }
                            if self.at(TokenKind::RParen) { break; }
                        }
                    }
                    self.expect(TokenKind::RParen, "`)`");
                    let span = expr.span.merge(self.prev_span());
                    expr = Expr::new(ExprKind::Call { callee: Box::new(expr), args }, span);
                }
                TokenKind::Question => {
                    self.bump();
                    let span = expr.span.merge(self.prev_span());
                    expr = Expr::new(ExprKind::Try { inner: Box::new(expr) }, span);
                }
                _ => break,
            }
        }

        expr
    }

    fn parse_primary(&mut self, allow_struct_lit: bool) -> Expr {
        let start = self.current_span();
        match self.current() {
            TokenKind::IntLit(_) => {
                if let TokenKind::IntLit(s) = self.current() {
                    let s = s.clone(); self.bump();
                    Expr::new(ExprKind::Lit(Lit::Int(s)), start)
                } else { unreachable!("outer match arm guaranteed IntLit, current() returned different variant") }
            }
            TokenKind::FloatLit(_) => {
                if let TokenKind::FloatLit(s) = self.current() {
                    let s = s.clone(); self.bump();
                    Expr::new(ExprKind::Lit(Lit::Float(s)), start)
                } else { unreachable!("outer match arm guaranteed FloatLit, current() returned different variant") }
            }
            TokenKind::StringLit(_) => {
                if let TokenKind::StringLit(s) = self.current() {
                    let s = s.clone(); self.bump();
                    Expr::new(ExprKind::Lit(Lit::Str(s)), start)
                } else { unreachable!("outer match arm guaranteed StringLit, current() returned different variant") }
            }
            TokenKind::BoolLit(_) => {
                if let TokenKind::BoolLit(b) = self.current() {
                    let b = *b; self.bump();
                    Expr::new(ExprKind::Lit(Lit::Bool(b)), start)
                } else { unreachable!("outer match arm guaranteed BoolLit, current() returned different variant") }
            }
            TokenKind::CharLit(_) => {
                if let TokenKind::CharLit(c) = self.current() {
                    let c = *c; self.bump();
                    Expr::new(ExprKind::Lit(Lit::Char(c)), start)
                } else { unreachable!("outer match arm guaranteed CharLit, current() returned different variant") }
            }
            TokenKind::LParen => {
                self.bump();
                if self.eat(TokenKind::RParen) {
                    return Expr::new(ExprKind::Lit(Lit::Unit), start.merge(self.prev_span()));
                }
                let first = self.parse_expr(0);
                let mut items = vec![first];
                while self.eat(TokenKind::Comma) {
                    if self.at(TokenKind::RParen) { break; }
                    items.push(self.parse_expr(0));
                }
                self.expect(TokenKind::RParen, "`)`");
                let span = start.merge(self.prev_span());
                if items.len() == 1 {
                    Expr::new(ExprKind::Paren(Box::new(items.remove(0))), span)
                } else {
                    Expr::new(ExprKind::Tuple(items), span)
                }
            }
            TokenKind::LBracket => {
                self.bump();
                let mut elems = Vec::new();
                if !self.at(TokenKind::RBracket) {
                    loop {
                        elems.push(self.parse_expr(0));
                        if !self.eat(TokenKind::Comma) { break; }
                        if self.at(TokenKind::RBracket) { break; }
                    }
                }
                self.expect(TokenKind::RBracket, "`]`");
                Expr::new(ExprKind::Array(elems), start.merge(self.prev_span()))
            }
            TokenKind::If => self.parse_if_expr(),
            TokenKind::Match => self.parse_match_expr(),
            TokenKind::LBrace => {
                let block = self.parse_block();
                Expr::new(ExprKind::Block(block), start.merge(self.prev_span()))
            }
            TokenKind::PrintBangla => {
                self.bump();
                Expr::new(ExprKind::Path(vec!["print".to_string()]), start)
            }
            TokenKind::Async => {
                self.bump(); // consume `async`
                match self.current() {
                    TokenKind::LBrace => {
                        // `async { ... }` — async block (sync no-op for MVP)
                        let block = self.parse_block();
                        Expr::new(ExprKind::Block(block), start.merge(self.prev_span()))
                    }
                    TokenKind::Or => self.parse_closure(allow_struct_lit),
                    TokenKind::OrOr => {
                        // `async || { ... }` — zero-arg async closure (sync no-op)
                        self.bump(); // consume `||`
                        let body = if self.at(TokenKind::LBrace) {
                            let blk = self.parse_block();
                            Expr::new(ExprKind::Block(blk), start.merge(self.prev_span()))
                        } else {
                            self.parse_expr(0)
                        };
                        Expr::new(
                            ExprKind::Closure {
                                params: Vec::new(),
                                ret: None,
                                body: Box::new(body),
                            },
                            start.merge(self.prev_span()),
                        )
                    }
                    _ => {
                        self.error("expected `{`, `|`, or `||` after `async`");
                        if !matches!(self.current(), TokenKind::Eof) { self.bump(); }
                        Expr::new(ExprKind::Lit(Lit::Unit), start)
                    }
                }
            }
            _ if self.at_ident() => {
                if let TokenKind::Ident(ident_name) = self.current().clone() {
                    if ident_name == "format" {
                        self.bump();
                        if self.at(TokenKind::Not) {
                            self.bump();
                            if self.at(TokenKind::LParen) {
                                self.expect(TokenKind::LParen, "`(`");
                                let fmt_expr = self.parse_expr(0);
                                let mut fmt_args = Vec::new();
                                while self.eat(TokenKind::Comma) {
                                    if self.at(TokenKind::RParen) { break; }
                                    fmt_args.push(self.parse_expr(0));
                                }
                                self.expect(TokenKind::RParen, "`)`");
                                let span = start.merge(self.prev_span());
                                if let ExprKind::Lit(Lit::Str(ref tmpl)) = fmt_expr.kind {
                                    return parse_format_macro(tmpl, fmt_args, span);
                                }
                                let mut all = vec![fmt_expr];
                                all.extend(fmt_args);
                                return parse_format_macro("{}", all, span);
                            }
                        }
                        let span = start.merge(self.prev_span());
                        if allow_struct_lit && self.at(TokenKind::LBrace) {
                            return self.parse_struct_lit_body(ident_name.clone(), span);
                        } else {
                            return Expr::new(ExprKind::Path(vec![ident_name]), span);
                        }
                    }
                }
                let (path, span) = self.parse_path();
                if allow_struct_lit && path.len() == 1 && self.at(TokenKind::LBrace) {
                    self.parse_struct_lit_body(path[0].clone(), span)
                } else {
                    Expr::new(ExprKind::Path(path), span)
                }
            }
            _ => {
                let found = format!("{:?}", self.current());
                self.error(format!("unexpected token in expression: {}", found));
                if !matches!(self.current(), TokenKind::Eof) { self.bump(); }
                Expr::new(ExprKind::Lit(Lit::Unit), start)
            }
        }
    }

    fn parse_struct_lit_body(&mut self, name: String, start: Span) -> Expr {
        self.expect(TokenKind::LBrace, "`{`");
        let mut fields = Vec::new();
        if !self.at(TokenKind::RBrace) {
            loop {
                let (fname, _) = self.take_ident_span();
                self.expect(TokenKind::Colon, "`:`");
                let fval = self.parse_expr(0);
                fields.push((fname, fval));
                if !self.eat(TokenKind::Comma) { break; }
                if self.at(TokenKind::RBrace) { break; }
            }
        }
        self.expect(TokenKind::RBrace, "`}`");
        Expr::new(ExprKind::StructLit { name, fields }, start.merge(self.prev_span()))
    }

    fn parse_if_expr(&mut self) -> Expr {
        let start = self.current_span();
        self.bump();
        let cond = self.parse_expr_cond(0);
        let then_block = self.parse_block();
        let else_branch = if self.eat(TokenKind::Else) {
            if self.at(TokenKind::If) {
                Some(Box::new(self.parse_if_expr()))
            } else {
                let es = self.current_span();
                let block = self.parse_block();
                Some(Box::new(Expr::new(ExprKind::Block(block), es.merge(self.prev_span()))))
            }
        } else { None };
        Expr::new(ExprKind::If { cond: Box::new(cond), then_block, else_branch }, start.merge(self.prev_span()))
    }

    fn parse_match_expr(&mut self) -> Expr {
        let start = self.current_span();
        self.bump();
        let scrutinee = self.parse_expr_cond(0);
        if !self.expect(TokenKind::LBrace, "`{`") {
            return Expr::new(ExprKind::Lit(Lit::Unit), start);
        }
        let mut arms = Vec::new();
        while !self.at(TokenKind::RBrace) && !matches!(self.current(), TokenKind::Eof) {
            let arm_start = self.current_span();
            let pattern = self.parse_pattern();
            let guard = if self.eat(TokenKind::If) {
                Some(self.parse_expr(0))
            } else { None };
            if !self.expect(TokenKind::FatArrow, "`=>`") { break; }
            // P5-p10-L1: match-arm `return e` — wrap in synthetic block.
            // (Also `return` alone before `,` or `}`.)
            let body = if self.at(TokenKind::Return) || self.at(TokenKind::ReturnBangla) {
                let rstart = self.current_span();
                self.bump();
                let e = if self.at(TokenKind::Comma) || self.at(TokenKind::RBrace) {
                    None
                } else {
                    Some(self.parse_expr(0))
                };
                let ret_span = rstart.merge(self.prev_span());
                let ret_stmt = crate::ast::Stmt {
                    kind: crate::ast::StmtKind::Return(e),
                    span: ret_span,
                };
                let block = crate::ast::Block {
                    stmts: vec![ret_stmt],
                    tail: None,
                    span: ret_span,
                };
                Expr::new(ExprKind::Block(block), ret_span)
            } else {
                self.parse_expr(0)
            };
            arms.push(MatchArm {
                pattern,
                guard,
                body,
                span: arm_start.merge(self.prev_span()),
            });
            self.eat(TokenKind::Comma);
        }
        if !self.expect(TokenKind::RBrace, "`}`") {
            return Expr::new(ExprKind::Lit(Lit::Unit), start);
        }
        Expr::new(
            ExprKind::Match { scrutinee: Box::new(scrutinee), arms },
            start.merge(self.prev_span()),
        )
    }

    fn parse_pattern(&mut self) -> Pattern {
        match self.current().clone() {
            TokenKind::Underscore => {
                self.bump();
                Pattern::Wildcard
            }
            TokenKind::IntLit(s) => { self.bump(); Pattern::Lit(Lit::Int(s)) }
            TokenKind::FloatLit(s) => { self.bump(); Pattern::Lit(Lit::Float(s)) }
            TokenKind::StringLit(s) => { self.bump(); Pattern::Lit(Lit::Str(s)) }
            TokenKind::BoolLit(b) => { self.bump(); Pattern::Lit(Lit::Bool(b)) }
            TokenKind::CharLit(c) => { self.bump(); Pattern::Lit(Lit::Char(c)) }
            _ if self.at_ident() => {
                let (path, _span) = self.parse_path();
                if path.len() == 2 {
                    let payload_binds = if self.eat(TokenKind::LParen) {
                        let mut binds = Vec::new();
                        if !self.at(TokenKind::RParen) {
                            loop {
                                if self.at_ident() {
                                    let (bind, _) = self.take_ident_span();
                                    binds.push(bind);
                                } else if self.at(TokenKind::Underscore) {
                                    // `_` payload slot: sentinel so arity
                                    // check (ptys.len() == binds.len()) holds.
                                    // substitute_binding never sees `_` in body.
                                    self.bump();
                                    binds.push("_".to_string());
                                } else {
                                    self.error("expected pattern binding identifier or `_`");
                                    break;
                                }
                                if !self.eat(TokenKind::Comma) { break; }
                            }
                        }
                        self.expect(TokenKind::RParen, "`)`");
                        binds
                    } else {
                        Vec::new()
                    };
                    Pattern::EnumVariant {
                        enum_name: path[0].clone(),
                        variant_name: path[1].clone(),
                        payload_binds,
                    }
                } else if path.len() == 1 {
                    Pattern::Bind(path[0].clone())
                } else {
                    self.error("invalid pattern path");
                    Pattern::Wildcard
                }
            }
            _ => {
                self.error("expected pattern (literal, identifier, or `_`)");
                Pattern::Wildcard
            }
        }
    }

    pub(crate) fn parse_path(&mut self) -> (Vec<String>, Span) {
        let start = self.current_span();
        let mut segs = Vec::new();
        if self.at_ident() {
            let (s, _) = self.take_ident_span();
            segs.push(s);
        } else {
            self.error("expected path");
            return (segs, start);
        }
        while self.at(TokenKind::PathSep) {
            self.bump();
            if self.at_ident() {
                let (s, _) = self.take_ident_span();
                segs.push(s);
            } else if matches!(self.current(), TokenKind::Star) {
                // Phase 3d: `use foo::*;` — accept `*` as terminal path segment
                self.bump();
                segs.push("*".to_string());
                break;
            } else {
                self.error("expected identifier after `::`");
                break;
            }
        }
        (segs, start.merge(self.prev_span()))
    }
    /// Closure: `|x: int| expr` or `|x: int| -> int { stmts }`.
    /// MVP: params must be type-annotated; captures deferred.
    fn parse_closure(&mut self, allow_struct_lit: bool) -> Expr {
        let start = self.current_span();
        self.bump(); // consume opening `|`
        let mut params: Vec<(String, Ty)> = Vec::new();
        while !self.at(TokenKind::Or) && !matches!(self.current(), TokenKind::Eof) {
            let pname = match self.expect_ident() {
                Some(n) => n,
                None => {
                    return Expr::new(ExprKind::Path(vec!["__closure_error".into()]), start);
                }
            };
            if !self.eat(TokenKind::Colon) {
                self.error("closure parameter requires type annotation (MVP: `|x: int| ...`)");
                return Expr::new(ExprKind::Path(vec!["__closure_error".into()]), start);
            }
            let pty = self.parse_ty();
            params.push((pname, pty));
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        if !self.eat(TokenKind::Or) {
            self.error("expected `|` to close closure parameter list");
            return Expr::new(ExprKind::Path(vec!["__closure_error".into()]), start);
        }
        let ret = if self.eat(TokenKind::Arrow) {
            Some(self.parse_ty())
        } else {
            None
        };
        let body = if self.at(TokenKind::LBrace) {
            let block = self.parse_block();
            let bspan = start.merge(self.prev_span());
            Expr::new(ExprKind::Block(block), bspan)
        } else {
            self.parse_expr_ctx(0, allow_struct_lit)
        };
        Expr::new(
            ExprKind::Closure {
                params,
                ret,
                body: Box::new(body),
            },
            start.merge(self.prev_span()),
        )
    }
}

pub(crate) fn parse_format_macro(template: &str, args: Vec<Expr>, span: Span) -> Expr {
    let mut parts: Vec<Expr> = Vec::new();
    let mut arg_idx = 0usize;
    let mut literal_buf = String::new();
    let mut chars = template.chars().peekable();

    while let Some(ch) = chars.next() {
        if ch == '{' && chars.peek() == Some(&'}') {
            chars.next();
            if !literal_buf.is_empty() {
                parts.push(Expr::new(
                    ExprKind::Lit(Lit::Str(std::mem::take(&mut literal_buf))),
                    span,
                ));
            }
            if arg_idx < args.len() {
                let raw_arg = args[arg_idx].clone();
                // Wrap non-string literals in int_to_string / float_to_string / bool_to_string
                let wrapped = match &raw_arg.kind {
                    ExprKind::Lit(Lit::Str(_)) => raw_arg,
                    ExprKind::Lit(Lit::Int(_)) => Expr::new(
                        ExprKind::Call {
                            callee: Box::new(Expr::new(ExprKind::Path(vec!["int_to_string".into()]), span)),
                            args: vec![raw_arg],
                        },
                        span,
                    ),
                    ExprKind::Lit(Lit::Float(_)) => Expr::new(
                        ExprKind::Call {
                            callee: Box::new(Expr::new(ExprKind::Path(vec!["float_to_string".into()]), span)),
                            args: vec![raw_arg],
                        },
                        span,
                    ),
                    ExprKind::Lit(Lit::Bool(_)) => Expr::new(
                        ExprKind::Call {
                            callee: Box::new(Expr::new(ExprKind::Path(vec!["bool_to_string".into()]), span)),
                            args: vec![raw_arg],
                        },
                        span,
                    ),
                    _ => raw_arg,  // Path/Call/Binary — assume string-typed, sema will error if not
                };
                parts.push(wrapped);
                arg_idx += 1;
            } else {
                parts.push(Expr::new(ExprKind::Lit(Lit::Str("{}".into())), span));
            }
        } else {
            literal_buf.push(ch);
        }
    }

    while arg_idx < args.len() {
        parts.push(args[arg_idx].clone());
        arg_idx += 1;
    }

    if !literal_buf.is_empty() {
        parts.push(Expr::new(ExprKind::Lit(Lit::Str(literal_buf)), span));
    }

    if parts.is_empty() {
        return Expr::new(ExprKind::Lit(Lit::Str(String::new())), span);
    }

    let mut acc = parts.remove(0);
    for p in parts {
        acc = Expr::new(
            ExprKind::Binary {
                op: BinOp::Add,
                left: Box::new(acc),
                right: Box::new(p),
            },
            span,
        );
    }
    acc
}

// Substitute closure parameter with an expression (for .any/.all inlining).
// Handles the common cases: Path, Binary, Unary, Paren, Call, Cast, Lit, Index.
fn subst_closure_param(e: &Expr, param: &str, sub: &Expr) -> Expr {
    match &e.kind {
        ExprKind::Path(segs) if segs.len() == 1 && segs[0] == param => sub.clone(),
        ExprKind::Binary { op, left, right } => Expr::new(
            ExprKind::Binary {
                op: *op,
                left: Box::new(subst_closure_param(left, param, sub)),
                right: Box::new(subst_closure_param(right, param, sub)),
            },
            e.span,
        ),
        ExprKind::Unary { op, expr: inner } => Expr::new(
            ExprKind::Unary {
                op: *op,
                expr: Box::new(subst_closure_param(inner, param, sub)),
            },
            e.span,
        ),
        ExprKind::Paren(inner) => Expr::new(
            ExprKind::Paren(Box::new(subst_closure_param(inner, param, sub))),
            e.span,
        ),
        ExprKind::Call { callee, args } => Expr::new(
            ExprKind::Call {
                callee: Box::new(subst_closure_param(callee, param, sub)),
                args: args.iter().map(|a| subst_closure_param(a, param, sub)).collect(),
            },
            e.span,
        ),
        ExprKind::Cast { expr: inner, ty } => Expr::new(
            ExprKind::Cast {
                expr: Box::new(subst_closure_param(inner, param, sub)),
                ty: ty.clone(),
            },
            e.span,
        ),
        ExprKind::Index { object, index } => Expr::new(
            ExprKind::Index {
                object: Box::new(subst_closure_param(object, param, sub)),
                index: Box::new(subst_closure_param(index, param, sub)),
            },
            e.span,
        ),
        _ => e.clone(),
    }
}