//! Type parsing.

use super::Parser;
use crate::ast::{Ty, TyKind};
use crate::lexer::TokenKind;

impl Parser {
    pub(crate) fn parse_ty(&mut self) -> Ty {
        let start = self.current_span();

        if self.at(TokenKind::LParen) {
            self.bump();
            if self.eat(TokenKind::RParen) {
                return Ty::new(TyKind::Unit, start.merge(self.prev_span()));
            }
            let first = self.parse_ty();
            let mut types = vec![first];
            while self.eat(TokenKind::Comma) {
                if self.at(TokenKind::RParen) {
                    break;
                }
                types.push(self.parse_ty());
            }
            self.expect(TokenKind::RParen, "`)`");
            return Ty::new(TyKind::Tuple(types), start.merge(self.prev_span()));
        }

        if self.at(TokenKind::LBracket) {
            self.bump();
            let inner = self.parse_ty();
            // Optional `; N` for fixed-size array `[T; N]`
            let size: Option<usize> = if self.eat(TokenKind::Semicolon) {
                let mut n: usize = 0;
                let mut any = false;
                if let TokenKind::IntLit(s) = self.current() {
                    if let Ok(v) = s.parse::<usize>() { n = v; any = true; }
                    self.bump();
                }
                if !any { self.error("expected integer array size"); }
                Some(n)
            } else { None };
            self.expect(TokenKind::RBracket, "`]`");
            return Ty::new(
                TyKind::Array(Box::new(inner), size),
                start.merge(self.prev_span()),
            );
        }

        if self.at(TokenKind::Star) {
            self.bump();
            // `*const T` and `*T` / `*mut T`
            let is_const = self.eat(TokenKind::Const);
            let _ = self.eat(TokenKind::Mut);
            let inner = self.parse_ty();
            let kind = if is_const {
                TyKind::ConstPtr(Box::new(inner))
            } else {
                TyKind::Ptr(Box::new(inner))
            };
            return Ty::new(kind, start.merge(self.prev_span()));
        }

        if self.at(TokenKind::And) {
            self.bump();
            // D-4x: `&'a mut T` — lifetime BEFORE mut (Rust syntax)
            let lifetime = if let TokenKind::Lifetime(name) = self.current().clone() {
                self.bump();
                Some(name)
            } else {
                None
            };
            let mutable = self.eat(TokenKind::Mut);
            let inner = self.parse_ty();
            return Ty::new(
                TyKind::Ref {
                    mutable,
                    lifetime,
                    inner: Box::new(inner),
                },
                start.merge(self.prev_span()),
            );
        }

        if self.at(TokenKind::Fn) {
            self.bump();
            self.expect(TokenKind::LParen, "`(`");
            let mut params = Vec::new();
            if !self.at(TokenKind::RParen) {
                loop {
                    params.push(self.parse_ty());
                    if !self.eat(TokenKind::Comma) {
                        break;
                    }
                    if self.at(TokenKind::RParen) {
                        break;
                    }
                }
            }
            self.expect(TokenKind::RParen, "`)`");
            self.expect(TokenKind::Arrow, "`->`");
            let ret = self.parse_ty();
            return Ty::new(
                TyKind::Fn {
                    params,
                    ret: Box::new(ret),
                },
                start.merge(self.prev_span()),
            );
        }

        let (mut segs, span) = self.parse_path();
        if segs.len() == 1 && (segs[0] == "Tensor" || segs[0] == "টেনসর") && matches!(self.current(), TokenKind::Lt) {
            self.bump(); // consume `<`
            let elem = self.parse_ty();
            let mut shape = Vec::new();
            if self.eat(TokenKind::Comma) && self.eat(TokenKind::LBracket) {
                while !self.at(TokenKind::RBracket) && !self.at(TokenKind::Eof) {
                    if let TokenKind::IntLit(s) = self.current() {
                        if let Ok(d) = s.parse::<usize>() {
                            shape.push(d);
                        }
                        self.bump();
                    } else {
                        self.error("expected integer dimension in Tensor shape");
                        self.bump();
                    }
                    if !self.eat(TokenKind::Comma) {
                        break;
                    }
                }
                self.expect(TokenKind::RBracket, "`]`");
            }
            let end_span = self.current_span();
            if !self.eat(TokenKind::Gt) {
                self.error("expected `>` to close Tensor type arguments");
            }
            return Ty::new(
                TyKind::Tensor {
                    elem: Box::new(elem),
                    shape,
                },
                span.merge(end_span),
            );
        }
        // Struct lifetimes (MVP): parse and discard `<...>` -- e.g., `Parser<'a>`
        if matches!(self.current(), TokenKind::Lt) {
            self.bump();
            loop {
                match self.current().clone() {
                    TokenKind::Lifetime(_) => {
                        self.bump();
                    }
                    TokenKind::Gt => { break; }
                    _ => {
                        let arg = self.parse_ty();
                        if let TyKind::Path(a) = &arg.kind {
                            segs.extend(a.iter().cloned());
                        } else {
                            self.error("only path-like generic args supported");
                        }
                    }
                }
                if !self.eat(TokenKind::Comma) {
                    break;
                }
            }
            if !self.eat(TokenKind::Gt) {
                self.error("expected `>` to close struct lifetime args");
            }
        }
        Ty::new(TyKind::Path(segs), span)
    }
}
