//! Recursive-descent parser.

mod decl;
mod expr;
mod hw;
mod stmt;
mod ty;

#[cfg(test)]
mod tests;

use crate::ast::{Block, ExternBlock, File, Item, ItemKind};
use crate::diagnostics::{Collector, Diagnostic, Emitter, Severity};
use crate::lexer::{Lexer, Span, Token, TokenKind};

/// Parse a full source file.
pub fn parse_source(source: &str) -> Result<File, Vec<Diagnostic>> {
    let mut p = Parser::new(source);
    let file = p.parse_file();
    if p.collector.has_errors() {
        Err(p.collector.into_diagnostics())
    } else {
        Ok(file)
    }
}

/// The parser state.
pub struct Parser {
    lexer: Lexer,
    current: Token,
    prev_span: Span,
    collector: Collector,
    for_counter: usize,
    array_lengths: std::collections::HashMap<String, usize>,
    struct_var_candidates: std::collections::HashSet<String>,
    string_vars: std::collections::HashSet<String>,
}

impl Parser {
    /// Build a parser over `source`.
    pub fn new(source: &str) -> Self {
        let mut lexer = Lexer::new(source);
        let current = lexer.next_token();
        Self {
            lexer,
            current,
            prev_span: Span::dummy(),
            collector: Collector::new(),
            for_counter: 0,
            array_lengths: std::collections::HashMap::new(),
            struct_var_candidates: std::collections::HashSet::new(),
            string_vars: std::collections::HashSet::new(),
        }
    }

    pub(crate) fn current(&self) -> &TokenKind {
        &self.current.kind
    }

    pub(crate) fn current_span(&self) -> Span {
        self.current.span
    }

    pub(crate) fn prev_span(&self) -> Span {
        self.prev_span
    }

    pub(crate) fn bump(&mut self) {
        self.prev_span = self.current.span;
        self.current = self.lexer.next_token();
    }

    pub(crate) fn at(&self, kind: TokenKind) -> bool {
        std::mem::discriminant(self.current()) == std::mem::discriminant(&kind)
    }

    pub(crate) fn at_ident(&self) -> bool {
        matches!(self.current(), TokenKind::Ident(_) | TokenKind::SelfTok)
    }

    pub(crate) fn eat(&mut self, kind: TokenKind) -> bool {
        if self.at(kind) {
            self.bump();
            true
        } else {
            false
        }
    }

    pub(crate) fn expect(&mut self, kind: TokenKind, what: &str) -> bool {
        if self.eat(kind) {
            return true;
        }
        let found = format!("{:?}", self.current());
        self.error(format!("expected {}, found {}", what, found));
        false
    }

    pub(crate) fn expect_ident(&mut self) -> Option<String> {
        if let TokenKind::Ident(s) = self.current() {
            let s = s.clone();
            self.bump();
            Some(s)
        } else {
            let found = format!("{:?}", self.current());
            self.error(format!("expected identifier, found {}", found));
            None
        }
    }

    pub(crate) fn take_ident_span(&mut self) -> (String, Span) {
        let span = self.current_span();
        match self.current() {
            TokenKind::Ident(s) => {
                let s = s.clone();
                self.bump();
                (s, span)
            }
            TokenKind::SelfTok => {
                self.bump();
                ("self".to_string(), span)
            }
            _ => {
                self.error("expected identifier");
                (String::new(), span)
            }
        }
    }

    pub(crate) fn error(&mut self, message: impl Into<String>) {
        let diag = Diagnostic::new(Severity::Error, message, self.current_span());
        self.collector.emit(diag);
    }

    fn parse_file(&mut self) -> File {
        let start = self.current_span();
        let mut items = Vec::new();
        while !matches!(self.current(), TokenKind::Eof) {
            if let Some(item) = self.parse_item() {
                items.push(item);
            } else if !matches!(self.current(), TokenKind::Eof) {
                self.bump();
            }
        }
        let end = self.current_span();
        File {
            items,
            span: start.merge(end),
        }
    }

    fn parse_extern_block(&mut self) -> Option<Item> {
        let start = self.current_span();
        self.bump(); // consume `extern`
        let abi: String = match self.current() {
            TokenKind::StringLit(s) => s.clone(),
            _ => {
                self.error("expected string literal ABI after `extern` (e.g., \"C\")");
                return None;
            }
        };
        if abi != "C" {
            self.error(format!("unsupported ABI \"{}\": only \"C\" recognized", abi));
            return None;
        }
        self.bump(); // consume ABI string
        if !self.expect(TokenKind::LBrace, "`{`") { return None; }
        let mut fns = Vec::new();
        while !self.at(TokenKind::RBrace) && !matches!(self.current(), TokenKind::Eof) {
            {
                let sig = self.parse_extern_fn_sig()?;
                fns.push(sig)
            }
        }
        if !self.expect(TokenKind::RBrace, "`}`") { return None; }
        let span = start.merge(self.prev_span());
        Some(Item {
            kind: ItemKind::ExternBlock(ExternBlock { abi, fns, span }),
            is_pub: false,
            source_module: None,
            span,
        })
    }

    fn parse_extern_fn_sig(&mut self) -> Option<crate::ast::FnSig> {
        if !self.eat(TokenKind::Fn) && !self.eat(TokenKind::FnBangla) {
            self.error("expected `fn` inside `extern \"C\"` block");
            return None;
        }
        let name = self.expect_ident()?;
        if !self.expect(TokenKind::LParen, "`(`") { return None; }
        let mut params: Vec<(String, crate::ast::Ty)> = Vec::new();
        if !self.at(TokenKind::RParen) {
            loop {
                let pname = self.expect_ident()?;
                if !self.expect(TokenKind::Colon, "`:`") { return None; }
                let pty = self.parse_ty();
                params.push((pname, pty));
                if self.eat(TokenKind::Comma) { continue; }
                break;
            }
        }
        if !self.expect(TokenKind::RParen, "`)`") { return None; }
        let ret = if self.eat(TokenKind::Arrow) { Some(self.parse_ty()) } else { None };
        if !self.expect(TokenKind::Semicolon, "`;`") { return None; }
        let span = self.prev_span();
        Some(crate::ast::FnSig {
            name,
            lifetimes: Vec::new(),
            lifetime_bounds: Vec::new(),
            generic_params: Vec::new(),
            params,
            ret,
            body: Block { stmts: Vec::new(), tail: None, span },
            is_async: false,
            pou_kind: None,
        })
    }

    #[allow(dead_code)]
    fn parse_extern_block_stub(&mut self) -> Option<Item> {
        let start = self.current_span();
        self.bump(); // consume `extern`
        let abi: String = match self.current() {
            TokenKind::StringLit(s) => s.clone(),
            _ => {
                self.error("expected string literal ABI after `extern` (e.g., \"C\")");
                return None;
            }
        };
        if abi != "C" {
            self.error(format!("unsupported ABI \"{}\": only \"C\" recognized", abi));
            return None;
        }
        self.bump(); // consume the ABI string literal
        if !self.expect(TokenKind::LBrace, "`{`") { return None; }
        let mut depth = 1;
        while depth > 0 && !matches!(self.current(), TokenKind::Eof) {
            match self.current() {
                TokenKind::LBrace => depth += 1,
                TokenKind::RBrace => {
                    depth -= 1;
                    if depth == 0 { break; }
                }
                _ => {}
            }
            self.bump();
        }
        if !matches!(self.current(), TokenKind::RBrace) {
            self.error("expected `}` to close `extern \"C\"` block");
            return None;
        }
        self.error("`extern \"C\" { ... }` block parsed successfully; FFI codegen not yet implemented (Phase 6)");
        self.bump(); // consume `}`
        // Return a harmless placeholder so parse loop does not cascade.
        // FFI codegen will ignore empty `use` declarations safely.
        Some(Item {
            kind: ItemKind::Use(vec![]),
            is_pub: false,
            source_module: None,
            span: start.merge(self.prev_span()),
        })
    }

    fn parse_static_mut(&mut self, reg_addr: Option<(i64, u8)>, plc_io: Option<String>) -> Option<Item> {
        let start = self.current_span();
        self.bump();   // consume `static`
        if !self.eat(TokenKind::Mut) {
            self.error("expected `mut` after `static` (Aster requires `static mut`)");
            return None;
        }
        let name = match self.current().clone() {
            TokenKind::Ident(s) => { self.bump(); s }
            _ => {
                self.error("expected identifier after `static mut`");
                return None;
            }
        };
        if !self.expect(TokenKind::Colon, "`:`") { return None; }
        let ty = self.parse_ty();
        let (init, final_reg_addr) = if let Some(spec) = reg_addr {
            if !self.expect(TokenKind::Semicolon, "`;`") { return None; }
            (None, Some(spec))
        } else if plc_io.is_some() {
            // I/O binding: allow optional init
            if self.eat(TokenKind::Semicolon) {
                (None, None)
            } else {
                if !self.expect(TokenKind::Assign, "`=`") { return None; }
                let e = self.parse_expr(0);
                if !self.expect(TokenKind::Semicolon, "`;`") { return None; }
                (Some(e), None)
            }
        } else {
            if !self.expect(TokenKind::Assign, "`=`") { return None; }
            let e = self.parse_expr(0);
            if !self.expect(TokenKind::Semicolon, "`;`") { return None; }
            (Some(e), None)
        };
        let span = start.merge(self.prev_span());
        Some(Item {
            kind: ItemKind::StaticMut { name, ty, init, reg_addr: final_reg_addr, plc_io },
            span,
            is_pub: false,
            source_module: None,
        })
    }
    fn parse_item(&mut self) -> Option<Item> {
        // Phase 3 shot 2: consume optional `pub` prefix
        // NEW: parse optional attributes — #[isr(VEC)] or #[reg8/16/32/64(ADDR)]
        let mut isr_vector: Option<String> = None;
        let mut reg_spec: Option<(i64, u8)> = None;
        let mut plc_io_spec: Option<String> = None;
        let mut pou_kind_attr: Option<&'static str> = None;
        if matches!(self.current(), TokenKind::Hash) {
            self.bump();
            if !self.expect(TokenKind::LBracket, "`[`") { return None; }
            let attr = match self.current().clone() {
                TokenKind::Ident(s) => { self.bump(); s }
                _ => { self.error("expected attribute name after `#[`"); return None; }
            };
            if attr == "function_block" || attr == "function" || attr == "plc_program" {
                pou_kind_attr = Some(match attr.as_str() {
                    "function_block" => "function_block",
                    "function" => "function",
                    _ => "plc_program",
                });
                if !self.expect(TokenKind::RBracket, "`]`") { return None; }
            } else {
                if !self.expect(TokenKind::LParen, "`(`") { return None; }
                match attr.as_str() {
                "plc_io" => {
                    let io_str = match self.current().clone() {
                        TokenKind::StringLit(s) => { self.bump(); s }
                        _ => { self.error("expected string literal in `#[plc_io(\"...\")]`"); return None; }
                    };
                    plc_io_spec = Some(io_str);
                }
                "isr" => {
                    let vec = match self.current().clone() {
                        TokenKind::Ident(s) => { self.bump(); s }
                        _ => { self.error("expected vector name in `#[isr(...)]`"); return None; }
                    };
                    isr_vector = Some(vec);
                }
                "reg8" | "reg16" | "reg32" | "reg64" | "io8" | "io16" => {
                    let width: u8 = match attr.as_str() {
                        "reg8" => 8, "reg16" => 16, "reg32" => 32, "reg64" => 64,
                        "io8" => 8, "io16" => 16,
                        _ => unreachable!(),
                    };
                    let addr: i64 = match self.current().clone() {
                        TokenKind::IntLit(s) => {
                            self.bump();
                            let v: Option<i64> = if s.starts_with("0x") || s.starts_with("0X") {
                                i64::from_str_radix(&s[2..], 16).ok()
                            } else if s.starts_with("0b") || s.starts_with("0B") {
                                i64::from_str_radix(&s[2..], 2).ok()
                            } else if s.starts_with("0o") || s.starts_with("0O") {
                                i64::from_str_radix(&s[2..], 8).ok()
                            } else {
                                s.parse::<i64>().ok()
                            };
                            match v { Some(n) => n, None => { self.error(format!("invalid integer `{}`", s)); return None; } }
                        }
                        _ => { self.error("expected integer address in `#[regN(...)]`"); return None; }
                    };
                    let is_io = attr.starts_with("io");
                    let data_addr = if is_io { addr + 0x20 } else { addr };
                    reg_spec = Some((data_addr, width));
                }
                _ => {
                    self.error(format!("unknown attribute `#[{}]`", attr));
                    return None;
                }
            }
            if !self.expect(TokenKind::RParen, "`)`") { return None; }
            if !self.expect(TokenKind::RBracket, "`]`") { return None; }
            }
        }
        let is_pub = self.eat(TokenKind::Pub);
        let mut item = match self.current() {
            TokenKind::Async => {
                self.bump(); // consume `async`
                match self.current() {
                    TokenKind::Fn | TokenKind::FnBangla => {
                        let mut parsed = self.parse_fn()?;
                        if let crate::ast::ItemKind::Fn(ref mut sig) = parsed.kind {
                            sig.is_async = true;
                        }
                        Some(parsed)
                    }
                    _ => {
                        self.bump();
                        self.error("expected `fn` after `async`");
                        return None;
                    }
                }
            }
            TokenKind::Fn | TokenKind::FnBangla => self.parse_fn(),
            TokenKind::Struct | TokenKind::StructBangla => self.parse_struct(),
            TokenKind::Static => {
                let spec = reg_spec.take();
                let io = plc_io_spec.take();
                self.parse_static_mut(spec, io)
            }
            TokenKind::Const => {
                let start = self.current_span();
                self.bump();
                let name = self.expect_ident()?;
                if !self.expect(TokenKind::Colon, "`:`") { return None; }
                let ty = self.parse_ty();
                if !self.expect(TokenKind::Assign, "`=`") { return None; }
                let init = self.parse_expr(0);
                let end = self.prev_span();
                let _ = self.eat(TokenKind::Semicolon);
                Some(Item {
                    kind: ItemKind::Const { name, ty, init },
                    is_pub,
                    source_module: None,
                    span: start.merge(end),
                })
            }
            TokenKind::Enum | TokenKind::EnumBangla => self.parse_enum(),
            TokenKind::Use | TokenKind::UseBangla => self.parse_use(),
            TokenKind::Mod | TokenKind::ModBangla => self.parse_mod(),
            TokenKind::Impl => self.parse_impl(),
            TokenKind::Trait => self.parse_trait(),
            TokenKind::Module => self.parse_hw_module().map(|hw| {
                let span = hw.span;
                Item {
                    source_module: None,
                    is_pub: false,
                    kind: ItemKind::Hw(hw),
                    span,
                }
            }),
            TokenKind::Extern => self.parse_extern_block(),
            other => {
                let msg = format!("expected item, found {:?}", other);
                self.error(msg);
                return None;
            }
        }?;

        // Apply POU kind attribute — set on sig.pou_kind, no rename
        if let Some(kind_marker) = pou_kind_attr {
            if let crate::ast::ItemKind::Fn(ref mut sig) = item.kind {
                sig.pou_kind = Some(kind_marker.to_string());
            } else {
                self.error("#[function_block]/#[function]/#[plc_program] can only be applied to `fn`");
                return None;
            }
        }

        if reg_spec.is_some() {
            self.error("#[regN] can only be applied to `static mut`");
            return None;
        }

        // NEW: apply #[isr(VECTOR)] rename — ATmega328P vector map
        if let Some(vec) = isr_vector {
            let target: &str = match vec.as_str() {
                "INT0"         => "__vector_1",
                "INT1"         => "__vector_2",
                "PCINT0"       => "__vector_3",
                "PCINT1"       => "__vector_4",
                "PCINT2"       => "__vector_5",
                "WDT"          => "__vector_6",
                "TIMER2_COMPA" => "__vector_7",
                "TIMER2_COMPB" => "__vector_8",
                "TIMER2_OVF"   => "__vector_9",
                "TIMER1_CAPT"  => "__vector_10",
                "TIMER1_COMPA" => "__vector_11",
                "TIMER1_COMPB" => "__vector_12",
                "TIMER1_OVF"   => "__vector_13",
                "TIMER0_COMPA" => "__vector_14",
                "TIMER0_COMPB" => "__vector_15",
                "TIMER0_OVF"   => "__vector_16",
                "SPI_STC"      => "__vector_17",
                "USART_RX"     => "__vector_18",
                "USART_UDRE"   => "__vector_19",
                "USART_TX"     => "__vector_20",
                "ADC"          => "__vector_21",
                "EE_READY"     => "__vector_22",
                "ANALOG_COMP"  => "__vector_23",
                "TWI"          => "__vector_24",
                "SPM_READY"    => "__vector_25",
                n if n.ends_with("_IRQHandler") => n,   // ARM passthrough
                _ => {
                    self.error(format!("unknown ATmega328P vector `{}` for #[isr]", vec));
                    return None;
                }
            };
            if let crate::ast::ItemKind::Fn(ref mut sig) = item.kind {
                sig.name = target.to_string();
            } else {
                self.error("#[isr] can only be applied to `fn`");
                return None;
            }
        }
        if is_pub {
            item.is_pub = true;
        }
        Some(item)
    }
}
