//! Declaration parsing: `fn`, `struct`, `enum`, `use`.

use super::Parser;
use crate::ast::{EnumDef, Field, FnSig, Item, ItemKind, StructDef, Variant};
use crate::lexer::{Span, TokenKind};

impl Parser {
    pub(crate) fn parse_fn(&mut self) -> Option<Item> {
        self.array_lengths.clear();
        self.struct_var_candidates.clear();
        self.string_vars.clear();
        let start = self.current_span();
        self.bump();
        // Allow `loop` keyword as fn name (Arduino convention: `fn loop()`)
        let name = if matches!(self.current(), TokenKind::Loop) {
            self.bump();
            "loop".to_string()
        } else {
            self.expect_ident()?
        };

        // RL-1b: optional lifetime params: `fn f<'a, 'b>(...)`
        // RL-1b + Traits-1C: generic params <...>
        let mut lifetimes: Vec<String> = Vec::new();
        let mut lifetime_bounds: Vec<(String, String)> = Vec::new();
        let mut generic_params: Vec<crate::ast::GenericParam> = Vec::new();
        if matches!(self.current(), TokenKind::Lt) {
            self.bump();
            loop {
                match self.current().clone() {
                    TokenKind::Lifetime(s) => {
                        self.bump();
                        if self.eat(TokenKind::Colon) {
                            if let TokenKind::Lifetime(bound) = self.current().clone() {
                                self.bump();
                                lifetime_bounds.push((s.clone(), bound));
                            } else {
                                self.error("expected lifetime name after colon in bound");
                            }
                        }
                        lifetimes.push(s);
                    }
                    TokenKind::Ident(name) => {
                        self.bump();
                        let mut trait_bounds: Vec<String> = Vec::new();
                        if self.eat(TokenKind::Colon) {
                            loop {
                                // P3c-p1: `for<'a, 'b>` HRTB prefix (syntactic accept)
                                if self.at(TokenKind::For) {
                                    self.bump();
                                    if self.eat(TokenKind::Lt) {
                                        while !self.at(TokenKind::Gt) && !self.at(TokenKind::Eof) {
                                            self.bump();
                                        }
                                        self.eat(TokenKind::Gt);
                                    }
                                }
                                // P3c-p1: optional HRTB `for<'a, ...>` binder before trait bound
                                if matches!(self.current(), TokenKind::For) {
                                    self.bump();
                                    if self.eat(TokenKind::Lt) {
                                        while !self.at(TokenKind::Gt) && !self.at(TokenKind::Eof) {
                                            if matches!(self.current(), TokenKind::Lifetime(_)) {
                                                self.bump();
                                            } else {
                                                self.error("expected lifetime parameter in `for<...>`");
                                                break;
                                            }
                                            if !self.eat(TokenKind::Comma) {
                                                break;
                                            }
                                        }
                                        self.eat(TokenKind::Gt);
                                    }
                                }
                                if let TokenKind::Ident(b) = self.current().clone() {
                                    self.bump();
                                    // P3c-p1: `Fn(params) -> ret` signature — consume syntactically
                                    if matches!(b.as_str(), "Fn" | "FnMut" | "FnOnce") && self.at(TokenKind::LParen) {
                                        self.bump();
                                        let mut depth = 1usize;
                                        while depth > 0 && !self.at(TokenKind::Eof) {
                                            match self.current() {
                                                TokenKind::LParen => depth += 1,
                                                TokenKind::RParen => depth -= 1,
                                                _ => {}
                                            }
                                            if depth > 0 { self.bump(); }
                                        }
                                        self.eat(TokenKind::RParen);
                                        if self.at(TokenKind::Arrow) {
                                            self.bump();
                                            let _ = self.parse_ty();
                                        }
                                    }
                                    trait_bounds.push(b);
                                } else {
                                    self.error("expected trait bound name");
                                    break;
                                }
                                if !self.eat(TokenKind::Plus) {
                                    break;
                                }
                            }
                        }
                        generic_params.push(crate::ast::GenericParam {
                            name,
                            trait_bounds,
                        });
                    }
                    _ => {
                        self.error("expected lifetime or generic parameter name");
                        break;
                    }
                }
                if !self.eat(TokenKind::Comma) {
                    break;
                }
            }
            if !self.eat(TokenKind::Gt) {
                self.error("expected greater-than to close generic params");
            }
        }

        self.expect(TokenKind::LParen, "`(`");
        let mut params = Vec::new();
        if !self.at(TokenKind::RParen) {
            loop {
                let pname = self.expect_ident()?;
                self.expect(TokenKind::Colon, "`:`");
                let pty = self.parse_ty();
                if matches!(&pty.kind, crate::ast::ty::TyKind::Path(segs) if segs.len() == 1 && (segs[0] == "string" || segs[0] == "str")) {
                    self.string_vars.insert(pname.clone());
                }
                params.push((pname, pty));
                if !self.eat(TokenKind::Comma) {
                    break;
                }
                if self.at(TokenKind::RParen) {
                    break;
                }
            }
        }
        self.expect(TokenKind::RParen, "`)`");

        let ret = if self.eat(TokenKind::Arrow) {
            Some(self.parse_ty())
        } else {
            None
        };

        let body = self.parse_block();
        let span = start.merge(self.prev_span());

        Some(Item {
            source_module: None,
            is_pub: false,
            kind: ItemKind::Fn(FnSig {
                name,
                lifetimes,
                lifetime_bounds,
                generic_params,
                params,
                ret,
                body,
                is_async: false,
                pou_kind: None,
            }),
            span,
        })
    }

    pub(crate) fn parse_struct(&mut self) -> Option<Item> {
        let start = self.current_span();
        self.bump();
        let name = self.expect_ident()?;

        // Struct lifetimes: collect `<'a, 'b>`
        let mut struct_lifetimes: Vec<String> = Vec::new();
        let mut struct_generics: Vec<crate::ast::GenericParam> = Vec::new();
        if matches!(self.current(), TokenKind::Lt) {
            self.bump();
            loop {
                match self.current().clone() {
                    TokenKind::Lifetime(name) => {
                        self.bump();
                        struct_lifetimes.push(name);
                    }
                    TokenKind::Ident(ident) => {
                        self.bump();
                        struct_generics.push(crate::ast::GenericParam { name: ident, trait_bounds: Vec::new() });
                    }
                    _ => {
                        self.error("expected lifetime or generic name");
                        break;
                    }
                }
                if !self.eat(TokenKind::Comma) {
                    break;
                }
            }
            if !self.eat(TokenKind::Gt) {
                self.error("expected `>` to close lifetime params");
            }
        }

        self.expect(TokenKind::LBrace, "`{`");
        let mut fields = Vec::new();
        while !self.at(TokenKind::RBrace) && !matches!(self.current(), TokenKind::Eof) {
            let fstart = self.current_span();
            let fname = self.expect_ident()?;
            self.expect(TokenKind::Colon, "`:`");
            let fty = self.parse_ty();
            let fspan: Span = fstart.merge(self.prev_span());
            fields.push(Field {
                name: fname,
                ty: fty,
                span: fspan,
            });
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        self.expect(TokenKind::RBrace, "`}`");

        Some(Item {
            source_module: None,
            is_pub: false,
            kind: ItemKind::Struct(StructDef { name, lifetimes: struct_lifetimes, generic_params: struct_generics, fields }),
            span: start.merge(self.prev_span()),
        })
    }

    pub(crate) fn parse_enum(&mut self) -> Option<Item> {
        let start = self.current_span();
        self.bump();
        let name = self.expect_ident()?;

        // Enum generic params: <T, E> or <'a, T>. Mirrors parse_struct.
        let mut enum_lifetimes: Vec<String> = Vec::new();
        let mut enum_generics: Vec<crate::ast::GenericParam> = Vec::new();
        if matches!(self.current(), TokenKind::Lt) {
            self.bump();
            loop {
                match self.current().clone() {
                    TokenKind::Lifetime(name) => {
                        self.bump();
                        enum_lifetimes.push(name);
                    }
                    TokenKind::Ident(ident) => {
                        self.bump();
                        enum_generics.push(crate::ast::GenericParam {
                            name: ident,
                            trait_bounds: Vec::new(),
                        });
                    }
                    _ => {
                        self.error("expected lifetime or generic name in enum");
                        break;
                    }
                }
                if !self.eat(TokenKind::Comma) {
                    break;
                }
            }
            if !self.eat(TokenKind::Gt) {
                self.error("expected `>` to close enum generic params");
            }
        }

        self.expect(TokenKind::LBrace, "`{`");
        let mut variants = Vec::new();
        while !self.at(TokenKind::RBrace) && !matches!(self.current(), TokenKind::Eof) {
            let vstart = self.current_span();
            let vname = self.expect_ident()?;
            let mut payload = Vec::new();
            if self.eat(TokenKind::LParen) {
                if !self.at(TokenKind::RParen) {
                    loop {
                        payload.push(self.parse_ty());
                        if !self.eat(TokenKind::Comma) {
                            break;
                        }
                        if self.at(TokenKind::RParen) {
                            break;
                        }
                    }
                }
                self.expect(TokenKind::RParen, "`)`");
            }
            let vspan = vstart.merge(self.prev_span());
            variants.push(Variant {
                name: vname,
                payload,
                span: vspan,
            });
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        self.expect(TokenKind::RBrace, "`}`");

        Some(Item {
            source_module: None,
            is_pub: false,
            kind: ItemKind::Enum(EnumDef { name, lifetimes: enum_lifetimes, generic_params: enum_generics, variants }),
            span: start.merge(self.prev_span()),
        })
    }

    pub(crate) fn parse_use(&mut self) -> Option<Item> {
        let start = self.current_span();
        self.bump();
        let (mut path, _) = self.parse_path();
        // Phase 3d: wildcard `use foo::*;` — append "*" as path segment
        if matches!(self.current(), TokenKind::Star) {
            self.bump();
            path.push("*".to_string());
        }
        self.expect(TokenKind::Semicolon, "`;`");
        Some(Item {
            source_module: None,
            is_pub: false,
            kind: ItemKind::Use(path),
            span: start.merge(self.prev_span()),
        })
    }

    pub(crate) fn parse_mod(&mut self) -> Option<Item> {
        let start = self.current_span();
        self.bump();
        let name = self.expect_ident()?;
        // Phase 4: `mod foo { ... }` inline
        if self.at(TokenKind::LBrace) {
            self.bump(); // consume `{`
            let mut items = Vec::new();
            while !self.at(TokenKind::RBrace) && !matches!(self.current(), TokenKind::Eof) {
                if let Some(item) = self.parse_item() {
                    // Reject nested inline in MVP
                    if matches!(item.kind, ItemKind::ModInline(..)) {
                        self.error("nested `mod ... { }` inline not yet supported");
                        continue;
                    }
                    items.push(item);
                } else {
                    self.bump();
                }
            }
            self.expect(TokenKind::RBrace, "`}`");
            return Some(Item {
                source_module: None,
                is_pub: false,
                kind: ItemKind::ModInline(name, items),
                span: start.merge(self.prev_span()),
            });
        }
        self.expect(TokenKind::Semicolon, "`;`");
        Some(Item {
            source_module: None,
            is_pub: false,
            kind: ItemKind::Mod(name),
            span: start.merge(self.prev_span()),
        })
    }
}

impl Parser {
    pub(crate) fn parse_impl(&mut self) -> Option<crate::ast::Item> {
        let start = self.current_span();
        self.bump(); // consume `impl`
        // P3c-p3a: parse full type (not just ident) to support
        // `impl Trait for Wrap<'_> { .. }` and `impl Wrap<'_> { .. }`.
        // Extract last path segment as base name; generic args discarded (MVP).
        let first_ty = self.parse_ty();
        let first_name = match &first_ty.kind {
            crate::ast::TyKind::Path(segs) if !segs.is_empty() => {
                // Fix: `impl Box<T>` from parse_ty is Path(["Box","T"])।
                // segs.last() would be "T" (generic param) not "Box"। If
                // last segment is a single uppercase letter, treat first
                // as base name। Handles impl Box<T>, impl Result<T,E>,
                // impl Vec<T>। Module-qualified impls keep last-segment
                // behavior (they don't end with single-letter uppercase).
                let last = segs.last().expect("last() guard: caller verified non-empty");
                let looks_like_generic_param = last.len() == 1
                    && last.chars().next().map(|c| c.is_ascii_uppercase()).unwrap_or(false);
                if looks_like_generic_param && segs.len() >= 2 {
                    segs[0].clone()
                } else {
                    last.clone()
                }
            }
            _ => {
                self.error("impl: expected path type after `impl`");
                String::new()
            }
        };
        let (trait_name, type_name) = if matches!(self.current(), super::super::lexer::TokenKind::For) {
            self.bump();
            // P3c-p3a: same for type after `for`.
            let tn_ty = self.parse_ty();
            let tn = match &tn_ty.kind {
                crate::ast::TyKind::Path(segs) if !segs.is_empty() => {
                    // Same fix as above for `impl Trait for Box<T>`।
                    let last = segs.last().expect("last() guard: caller verified non-empty");
                    let looks_like_generic_param = last.len() == 1
                        && last.chars().next().map(|c| c.is_ascii_uppercase()).unwrap_or(false);
                    if looks_like_generic_param && segs.len() >= 2 {
                        segs[0].clone()
                    } else {
                        last.clone()
                    }
                }
                _ => {
                    self.error("impl: expected path type after `for`");
                    String::new()
                }
            };
            (Some(first_name), tn)
        } else {
            (None, first_name)
        };
        if !self.expect(super::super::lexer::TokenKind::LBrace, "`{`") {
            return None;
        }
        let mut methods = Vec::new();
        while !self.at(super::super::lexer::TokenKind::RBrace)
            && !matches!(self.current(), super::super::lexer::TokenKind::Eof)
        {
            // P3b-p4: `impl X { async fn foo() {} }` — async prefix (sync semantics MVP)
            if matches!(self.current(), super::super::lexer::TokenKind::Async) {
                self.bump(); // consume `async`
                if matches!(
                    self.current(),
                    super::super::lexer::TokenKind::Fn | super::super::lexer::TokenKind::FnBangla
                ) {
                    self.bump();
                    let mut m = self.parse_impl_method(&type_name)?;
                    m.is_async = true;
                    methods.push(m);
                } else {
                    self.error("expected `fn` after `async` in impl block");
                    break;
                }
            } else if matches!(
                self.current(),
                super::super::lexer::TokenKind::Fn | super::super::lexer::TokenKind::FnBangla
            ) {
                self.bump();
                {
                    let m = self.parse_impl_method(&type_name)?;
                    methods.push(m);
                }
            } else {
                self.error("expected `fn` in impl block");
                break;
            }
        }
        if !self.expect(super::super::lexer::TokenKind::RBrace, "`}`") {
            return None;
        }
        let span = start.merge(self.prev_span());
        Some(crate::ast::Item {
            source_module: None,
            is_pub: false,
            kind: crate::ast::ItemKind::Impl(crate::ast::ImplBlock {
                type_name,
                trait_name,
                methods,
                span,
            }),
            span,
        })
    }

    fn parse_impl_method(&mut self, impl_type: &str) -> Option<crate::ast::FnSig> {
        let name = self.expect_ident()?;
        // Optional lifetimes (reuse fn-style)
        let mut lifetimes: Vec<String> = Vec::new();
        let mut generic_params: Vec<crate::ast::GenericParam> = Vec::new();
        if matches!(self.current(), super::super::lexer::TokenKind::Lt) {
            self.bump();
            loop {
                match self.current().clone() {
                    super::super::lexer::TokenKind::Lifetime(s) => {
                        self.bump();
                        lifetimes.push(s);
                    }
                    super::super::lexer::TokenKind::Ident(name) => {
                        self.bump();
                        let mut trait_bounds: Vec<String> = Vec::new();
                        if self.eat(super::super::lexer::TokenKind::Colon) {
                            loop {
                                // P3c-p2: `for<'a, 'b>` HRTB prefix (syntactic accept)
                                if self.at(super::super::lexer::TokenKind::For) {
                                    self.bump();
                                    if self.eat(super::super::lexer::TokenKind::Lt) {
                                        while !self.at(super::super::lexer::TokenKind::Gt)
                                            && !self.at(super::super::lexer::TokenKind::Eof) {
                                            self.bump();
                                        }
                                        self.eat(super::super::lexer::TokenKind::Gt);
                                    }
                                }
                                if let super::super::lexer::TokenKind::Ident(b) = self.current().clone() {
                                    self.bump();
                                    // P3c-p2: `Fn(params) -> ret` signature — consume syntactically
                                    if b == "Fn" && self.at(super::super::lexer::TokenKind::LParen) {
                                        self.bump();
                                        let mut depth = 1usize;
                                        while depth > 0 && !self.at(super::super::lexer::TokenKind::Eof) {
                                            match self.current() {
                                                super::super::lexer::TokenKind::LParen => depth += 1,
                                                super::super::lexer::TokenKind::RParen => depth -= 1,
                                                _ => {}
                                            }
                                            if depth > 0 { self.bump(); }
                                        }
                                        self.eat(super::super::lexer::TokenKind::RParen);
                                        if self.at(super::super::lexer::TokenKind::Arrow) {
                                            self.bump();
                                            let _ = self.parse_ty();
                                        }
                                    }
                                    trait_bounds.push(b);
                                } else {
                                    self.error("expected trait bound name");
                                    break;
                                }
                                if !self.eat(super::super::lexer::TokenKind::Plus) {
                                    break;
                                }
                            }
                        }
                        generic_params.push(crate::ast::GenericParam {
                            name,
                            trait_bounds,
                        });
                    }
                    _ => {
                        self.error("expected lifetime or generic param name");
                        break;
                    }
                }
                if !self.eat(super::super::lexer::TokenKind::Comma) {
                    break;
                }
            }
            if !self.eat(super::super::lexer::TokenKind::Gt) {
                self.error("expected greater-than to close generic params");
            }
        }
        if !self.expect(super::super::lexer::TokenKind::LParen, "`(`") {
            return None;
        }
        let mut params: Vec<(String, crate::ast::Ty)> = Vec::new();
        if !self.at(super::super::lexer::TokenKind::RParen) {
            // First param: try `self` (SelfTok)
            if matches!(self.current(), super::super::lexer::TokenKind::And) {
                let ref_start = self.current_span();
                self.bump();
                let mut_ref = self.eat(super::super::lexer::TokenKind::Mut);
                if matches!(self.current(), super::super::lexer::TokenKind::SelfTok) {
                    self.bump();
                    let inner_ty = crate::ast::Ty::new(
                        crate::ast::TyKind::Path(vec![impl_type.to_string()]),
                        ref_start,
                    );
                    let self_ty = crate::ast::Ty::new(
                        crate::ast::TyKind::Ref {
                            mutable: mut_ref,
                            lifetime: None,
                            inner: Box::new(inner_ty),
                        },
                        ref_start.merge(self.prev_span()),
                    );
                    params.push(("self".to_string(), self_ty));
                } else {
                    self.error("expected self after reference");
                }
                let more = self.eat(super::super::lexer::TokenKind::Comma)
                    && !self.at(super::super::lexer::TokenKind::RParen);
                if more {
                    loop {
                        let pname = self.expect_ident()?;
                        if !self.expect(super::super::lexer::TokenKind::Colon, "expected colon") {
                            return None;
                        }
                        let pty = self.parse_ty();
                        params.push((pname, pty));
                        if !self.eat(super::super::lexer::TokenKind::Comma) {
                            break;
                        }
                        if self.at(super::super::lexer::TokenKind::RParen) {
                            break;
                        }
                    }
                }
            } else if matches!(self.current(), super::super::lexer::TokenKind::SelfTok) {
                let self_start = self.current_span();
                self.bump();
                let self_ty = if self.eat(super::super::lexer::TokenKind::Colon) {
                    self.parse_ty()
                } else {
                    let sp = self_start.merge(self.prev_span());
                    crate::ast::Ty::new(
                        crate::ast::TyKind::Path(vec![impl_type.to_string()]),
                        sp,
                    )
                };
                params.push(("self".to_string(), self_ty));
                if !self.eat(super::super::lexer::TokenKind::Comma)
                    || self.at(super::super::lexer::TokenKind::RParen)
                {
                    // done
                } else {
                    loop {
                        let pname = self.expect_ident()?;
                        if !self.expect(super::super::lexer::TokenKind::Colon, "`:`") {
                            return None;
                        }
                        let pty = self.parse_ty();
                        params.push((pname, pty));
                        if !self.eat(super::super::lexer::TokenKind::Comma) {
                            break;
                        }
                        if self.at(super::super::lexer::TokenKind::RParen) {
                            break;
                        }
                    }
                }
            } else {
                // No self — regular params (associated fn)
                loop {
                    let pname = self.expect_ident()?;
                    if !self.expect(super::super::lexer::TokenKind::Colon, "`:`") {
                        return None;
                    }
                    let pty = self.parse_ty();
                    params.push((pname, pty));
                    if !self.eat(super::super::lexer::TokenKind::Comma) {
                        break;
                    }
                    if self.at(super::super::lexer::TokenKind::RParen) {
                        break;
                    }
                }
            }
        }
        if !self.expect(super::super::lexer::TokenKind::RParen, "`)`") {
            return None;
        }
        let ret = if self.eat(super::super::lexer::TokenKind::Arrow) {
            Some(self.parse_ty())
        } else {
            None
        };
        let body = self.parse_block();
        Some(crate::ast::FnSig {
            name,
            lifetimes,
            lifetime_bounds: Vec::new(),
            generic_params,
            params,
            ret,
            body,
            is_async: false,
            pou_kind: None,
        })
    }
}
// ---- Traits-1B: trait definition parsing ----
impl Parser {
    pub(crate) fn parse_trait(&mut self) -> Option<crate::ast::Item> {
        let start = self.current_span();
        self.bump(); // consume `trait`
        let name = self.expect_ident()?;
        if !self.expect(crate::lexer::TokenKind::LBrace, "`{`") {
            return None;
        }
        let mut methods = Vec::new();
        while !self.at(crate::lexer::TokenKind::RBrace)
            && !matches!(self.current(), crate::lexer::TokenKind::Eof)
        {
            // P3b-p6: `trait X { async fn foo(); }` — async trait methods (sync semantics)
            if matches!(self.current(), crate::lexer::TokenKind::Async) {
                self.bump(); // consume `async`
                if matches!(
                    self.current(),
                    crate::lexer::TokenKind::Fn | crate::lexer::TokenKind::FnBangla
                ) {
                    self.bump();
                    let mut m = self.parse_trait_method_sig()?;
                    m.is_async = true;
                    methods.push(m);
                } else {
                    self.error("expected `fn` after `async` in trait");
                    break;
                }
            } else if matches!(
                self.current(),
                crate::lexer::TokenKind::Fn | crate::lexer::TokenKind::FnBangla
            ) {
                self.bump();
                {
                    let m = self.parse_trait_method_sig()?;
                    methods.push(m)
                }
            } else {
                self.error("expected `fn` in trait");
                break;
            }
        }
        if !self.expect(crate::lexer::TokenKind::RBrace, "`}`") {
            return None;
        }
        let span = start.merge(self.prev_span());
        Some(crate::ast::Item {
            source_module: None,
            is_pub: false,
            kind: crate::ast::ItemKind::Trait(crate::ast::TraitDef {
                name,
                methods,
                span,
            }),
            span,
        })
    }

    fn parse_trait_method_sig(&mut self) -> Option<crate::ast::FnSig> {
        let name = self.expect_ident()?;
        if !self.expect(crate::lexer::TokenKind::LParen, "`(`") {
            return None;
        }
        let mut params: Vec<(String, crate::ast::Ty)> = Vec::new();
        if !self.at(crate::lexer::TokenKind::RParen) {
            // P3b-p6b: `&self` / `&mut self` receiver (Rust standard for trait methods)
            if matches!(self.current(), crate::lexer::TokenKind::And) {
                self.bump(); // consume `&`
                let mut_ref = self.eat(crate::lexer::TokenKind::Mut);
                if !matches!(self.current(), crate::lexer::TokenKind::SelfTok) {
                    self.error("expected `self` after `&` in trait method");
                    return None;
                }
                let self_start = self.current_span();
                self.bump(); // consume `self`
                let inner_ty = crate::ast::Ty::new(
                    crate::ast::TyKind::Path(vec!["Self".to_string()]),
                    self_start.merge(self.prev_span()),
                );
                let self_ty = crate::ast::Ty::new(
                    crate::ast::TyKind::Ref {
                        mutable: mut_ref,
                        lifetime: None,
                        inner: Box::new(inner_ty),
                    },
                    self_start.merge(self.prev_span()),
                );
                params.push(("self".to_string(), self_ty));
                let has_more = self.eat(crate::lexer::TokenKind::Comma)
                    && !self.at(crate::lexer::TokenKind::RParen);
                if has_more {
                    loop {
                        let pname = self.expect_ident()?;
                        if !self.expect(crate::lexer::TokenKind::Colon, "`:`") {
                            return None;
                        }
                        let pty = self.parse_ty();
                        params.push((pname, pty));
                        if !self.eat(crate::lexer::TokenKind::Comma) {
                            break;
                        }
                        if self.at(crate::lexer::TokenKind::RParen) {
                            break;
                        }
                    }
                }
            } else if matches!(self.current(), crate::lexer::TokenKind::SelfTok) {
                let self_start = self.current_span();
                self.bump();
                let self_ty = if self.eat(crate::lexer::TokenKind::Colon) {
                    self.parse_ty()
                } else {
                    let sp = self_start.merge(self.prev_span());
                    crate::ast::Ty::new(
                        crate::ast::TyKind::Path(vec!["Self".to_string()]),
                        sp,
                    )
                };
                params.push(("self".to_string(), self_ty));
                let has_more = self.eat(crate::lexer::TokenKind::Comma)
                    && !self.at(crate::lexer::TokenKind::RParen);
                if has_more {
                    loop {
                        let pname = self.expect_ident()?;
                        if !self.expect(crate::lexer::TokenKind::Colon, "`:`") {
                            return None;
                        }
                        let pty = self.parse_ty();
                        params.push((pname, pty));
                        if !self.eat(crate::lexer::TokenKind::Comma) {
                            break;
                        }
                        if self.at(crate::lexer::TokenKind::RParen) {
                            break;
                        }
                    }
                }
            } else {
                loop {
                    let pname = self.expect_ident()?;
                    if !self.expect(crate::lexer::TokenKind::Colon, "`:`") {
                        return None;
                    }
                    let pty = self.parse_ty();
                    params.push((pname, pty));
                    if !self.eat(crate::lexer::TokenKind::Comma) {
                        break;
                    }
                    if self.at(crate::lexer::TokenKind::RParen) {
                        break;
                    }
                }
            }
        }
        if !self.expect(crate::lexer::TokenKind::RParen, "`)`") {
            return None;
        }
        let ret = if self.eat(crate::lexer::TokenKind::Arrow) {
            Some(self.parse_ty())
        } else {
            None
        };
        // Method signature: no body, ends with `;`
        if !self.expect(crate::lexer::TokenKind::Semicolon, "`;`") {
            return None;
        }
        // Empty body (block with no stmts)
        let empty_block = crate::ast::Block {
            stmts: Vec::new(),
            tail: None,
            span: self.prev_span(),
        };
        Some(crate::ast::FnSig {
            name,
            lifetimes: Vec::new(),
            lifetime_bounds: Vec::new(),
            generic_params: Vec::new(),
            params,
            ret,
            body: empty_block,
            is_async: false,
            pou_kind: None,
        })
    }
}
