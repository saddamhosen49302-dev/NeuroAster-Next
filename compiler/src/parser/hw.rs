//! Parser for hardware (RTL) modules.

use super::Parser;
use crate::ast::{HwCounterKind, HwEdge, HwEdgeTrigKind, HwLatchKind, HwModule, HwPort, HwPortDir, HwStmt, HwTimerKind};
use crate::lexer::TokenKind;

impl Parser {
    pub(crate) fn parse_hw_module(&mut self) -> Option<HwModule> {
        let start = self.current_span();
        self.bump();
        let name = self.expect_ident()?;
        if !self.expect(TokenKind::LParen, "`(`") { return None; }
        let mut ports = Vec::new();
        if !self.at(TokenKind::RParen) {
            loop {
                let pstart = self.current_span();
                let dir = match self.current() {
                    TokenKind::Input => { self.bump(); HwPortDir::Input }
                    TokenKind::Output => { self.bump(); HwPortDir::Output }
                    TokenKind::Inout => { self.bump(); HwPortDir::Inout }
                    _ => { self.error("expected `input`/`output`/`inout`"); return None; }
                };
                let bits = self.parse_optional_bit_range()?;
                let pname = self.expect_ident()?;
                let pspan = pstart.merge(self.prev_span());
                ports.push(HwPort { dir, name: pname, bits, span: pspan });
                if !self.eat(TokenKind::Comma) { break; }
            }
        }
        if !self.expect(TokenKind::RParen, "`)`") { return None; }
        if !self.expect(TokenKind::LBrace, "`{`") { return None; }
        let body = self.parse_hw_stmts()?;
        if !self.expect(TokenKind::RBrace, "`}`") { return None; }
        let _ = self.eat(TokenKind::Endmodule);
        let span = start.merge(self.prev_span());
        Some(HwModule { name, ports, body, span })
    }

    fn parse_optional_bit_range(&mut self) -> Option<Option<(u32, u32)>> {
        if !self.at(TokenKind::LBracket) { return Some(None); }
        self.bump();
        let msb_s = match self.current() {
            TokenKind::IntLit(s) => s.clone(),
            _ => { self.error("expected MSB"); return None; }
        };
        self.bump();
        if !self.expect(TokenKind::Colon, "`:`") { return None; }
        let lsb_s = match self.current() {
            TokenKind::IntLit(s) => s.clone(),
            _ => { self.error("expected LSB"); return None; }
        };
        self.bump();
        if !self.expect(TokenKind::RBracket, "`]`") { return None; }
        Some(Some((parse_int_lit(&msb_s)?, parse_int_lit(&lsb_s)?)))
    }

    fn parse_hw_stmts(&mut self) -> Option<Vec<HwStmt>> {
        let mut stmts = Vec::new();
        while !self.at(TokenKind::RBrace) && !matches!(self.current(), TokenKind::Eof) {
            match self.current() {
                TokenKind::HwAssign => {
                    let astart = self.current_span();
                    self.bump();
                    let target = self.expect_ident()?;
                    if !self.expect(TokenKind::Assign, "`=`") { return None; }
                    let value = self.parse_expr(0);
                    if !self.expect(TokenKind::Semicolon, "`;`") { return None; }
                    let span = astart.merge(self.prev_span());
                    stmts.push(HwStmt::Assign { target, value, span });
                }
                TokenKind::Always => {
                    let astart = self.current_span();
                    self.bump();
                    if !self.expect(TokenKind::At, "`@`") { return None; }
                    if !self.expect(TokenKind::LParen, "`(`") { return None; }
                    let edge = match self.current() {
                        TokenKind::Posedge => { self.bump(); HwEdge::Posedge }
                        TokenKind::Negedge => { self.bump(); HwEdge::Negedge }
                        _ => { self.error("expected `posedge`/`negedge`"); return None; }
                    };
                    let clk = self.expect_ident()?;
                    let is_or = matches!(self.current(), TokenKind::Ident(s) if s.as_str() == "or");
                    let reset_info: Option<(HwEdge, String)> = if is_or {
                        self.bump();
                        let re = match self.current() {
                            TokenKind::Posedge => { self.bump(); HwEdge::Posedge }
                            TokenKind::Negedge => { self.bump(); HwEdge::Negedge }
                            _ => { self.error("expected `posedge`/`negedge` after `or`"); return None; }
                        };
                        let rc = self.expect_ident()?;
                        Some((re, rc))
                    } else { None };
                    if !self.expect(TokenKind::RParen, "`)`") { return None; }
                    if !self.expect(TokenKind::LBrace, "`{`") { return None; }
                    let inner = self.parse_hw_stmts()?;
                    if !self.expect(TokenKind::RBrace, "`}`") { return None; }
                    let span = astart.merge(self.prev_span());
                    stmts.push(match reset_info {
                        Some((re, rc)) => HwStmt::AlwaysReset { edge, clk, reset_edge: re, reset_clk: rc, body: inner, span },
                        None => HwStmt::Always { edge, clk, body: inner, span },
                    });
                }
                TokenKind::Match => {
                    let mstart = self.current_span();
                    self.bump();
                    let scrutinee = self.parse_expr_cond(0);
                    if !self.expect(TokenKind::LBrace, "`{`") { return None; }
                    let mut arms: Vec<crate::ast::HwMatchArm> = Vec::new();
                    let mut default: Option<Vec<HwStmt>> = None;
                    while !self.at(TokenKind::RBrace) && !matches!(self.current(), TokenKind::Eof) {
                        let arm_start = self.current_span();
                        if self.at(TokenKind::Underscore) {
                            self.bump();
                            if !self.expect(TokenKind::FatArrow, "`=>`") { return None; }
                            if !self.expect(TokenKind::LBrace, "`{`") { return None; }
                            let body = self.parse_hw_stmts()?;
                            if !self.expect(TokenKind::RBrace, "`}`") { return None; }
                            default = Some(body);
                        } else {
                            let pat = self.parse_expr_cond(0);
                            if !self.expect(TokenKind::FatArrow, "`=>`") { return None; }
                            if !self.expect(TokenKind::LBrace, "`{`") { return None; }
                            let body = self.parse_hw_stmts()?;
                            if !self.expect(TokenKind::RBrace, "`}`") { return None; }
                            let span = arm_start.merge(self.prev_span());
                            arms.push(crate::ast::HwMatchArm { pattern: pat, body, span });
                        }
                        self.eat(TokenKind::Comma);
                    }
                    if !self.expect(TokenKind::RBrace, "`}`") { return None; }
                    let span = mstart.merge(self.prev_span());
                    stmts.push(HwStmt::Match { scrutinee, arms, default, span });
                }
                TokenKind::If => {
                    let astart = self.current_span();
                    self.bump();
                    let cond = self.parse_expr_cond(0);
                    if !self.expect(TokenKind::LBrace, "`{`") { return None; }
                    let then_body = self.parse_hw_stmts()?;
                    if !self.expect(TokenKind::RBrace, "`}`") { return None; }
                    let else_body = if self.eat(TokenKind::Else) {
                        if !self.expect(TokenKind::LBrace, "`{`") { return None; }
                        let body = self.parse_hw_stmts()?;
                        if !self.expect(TokenKind::RBrace, "`}`") { return None; }
                        Some(body)
                    } else { None };
                    let span = astart.merge(self.prev_span());
                    stmts.push(HwStmt::If { cond, then_body, else_body, span });
                }
                _ if self.at_ident() => {
                    let (kw, kwstart) = self.take_ident_span();
                    match kw.as_str() {
                        "ton" | "tof" => {
                            let kind = if kw == "ton" { HwTimerKind::Ton } else { HwTimerKind::Tof };
                            let name = self.expect_ident()?;
                            if !self.expect(TokenKind::LParen, "`(`") { return None; }
                            if !self.at(TokenKind::In) {
                                self.error("expected `in`");
                                return None;
                            }
                            self.bump();
                            if !self.expect(TokenKind::Assign, "`=`") { return None; }
                            let in_expr = self.parse_expr(0);
                            if !self.expect(TokenKind::Comma, "`,`") { return None; }
                            let pt_name = self.expect_ident()?;
                            if pt_name != "pt" { self.error("expected `pt`"); return None; }
                            if !self.expect(TokenKind::Assign, "`=`") { return None; }
                            let pt_expr = self.parse_expr(0);
                            if !self.expect(TokenKind::RParen, "`)`") { return None; }
                            if !self.expect(TokenKind::Semicolon, "`;`") { return None; }
                            let span = kwstart.merge(self.prev_span());
                            stmts.push(HwStmt::Timer { kind, name, in_expr, pt_expr, span });
                        }
                        "ctu" | "ctd" => {
                            let kind = if kw == "ctu" { HwCounterKind::Ctu } else { HwCounterKind::Ctd };
                            let name = self.expect_ident()?;
                            if !self.expect(TokenKind::LParen, "`(`") { return None; }
                            let in_kw = if kw == "ctu" { "cu" } else { "cd" };
                            let in_name = self.expect_ident()?;
                            if in_name != in_kw {
                                self.error(format!("expected `{}`", in_kw));
                                return None;
                            }
                            if !self.expect(TokenKind::Assign, "`=`") { return None; }
                            let in_expr = self.parse_expr(0);
                            if !self.expect(TokenKind::Comma, "`,`") { return None; }
                            let rst_kw = if kw == "ctu" { "r" } else { "ld" };
                            let rst_name = self.expect_ident()?;
                            if rst_name != rst_kw {
                                self.error(format!("expected `{}`", rst_kw));
                                return None;
                            }
                            if !self.expect(TokenKind::Assign, "`=`") { return None; }
                            let reset_expr = self.parse_expr(0);
                            if !self.expect(TokenKind::Comma, "`,`") { return None; }
                            let pv_name = self.expect_ident()?;
                            if pv_name != "pv" { self.error("expected `pv`"); return None; }
                            if !self.expect(TokenKind::Assign, "`=`") { return None; }
                            let pv_expr = self.parse_expr(0);
                            if !self.expect(TokenKind::RParen, "`)`") { return None; }
                            if !self.expect(TokenKind::Semicolon, "`;`") { return None; }
                            let span = kwstart.merge(self.prev_span());
                            stmts.push(HwStmt::Counter { kind, name, in_expr, reset_expr, pv_expr, span });
                        }
                        "r_trig" | "f_trig" => {
                            let kind = if kw == "r_trig" { HwEdgeTrigKind::RTrig } else { HwEdgeTrigKind::FTrig };
                            let name = self.expect_ident()?;
                            if !self.expect(TokenKind::LParen, "`(`") { return None; }
                            let clk_name = self.expect_ident()?;
                            if clk_name != "clk" { self.error("expected `clk`"); return None; }
                            if !self.expect(TokenKind::Assign, "`=`") { return None; }
                            let clk_expr = self.parse_expr(0);
                            if !self.expect(TokenKind::RParen, "`)`") { return None; }
                            if !self.expect(TokenKind::Semicolon, "`;`") { return None; }
                            let span = kwstart.merge(self.prev_span());
                            stmts.push(HwStmt::EdgeTrig { kind, name, clk_expr, span });
                        }
                        "sr" | "rs" => {
                            let kind = if kw == "sr" { HwLatchKind::Sr } else { HwLatchKind::Rs };
                            let name = self.expect_ident()?;
                            if !self.expect(TokenKind::LParen, "`(`") { return None; }
                            let set_kw = if kw == "sr" { "s1" } else { "s" };
                            let rst_kw = if kw == "sr" { "r" } else { "r1" };
                            let s_name = self.expect_ident()?;
                            if s_name != set_kw { self.error(format!("expected `{}`", set_kw)); return None; }
                            if !self.expect(TokenKind::Assign, "`=`") { return None; }
                            let set_expr = self.parse_expr(0);
                            if !self.expect(TokenKind::Comma, "`,`") { return None; }
                            let r_name = self.expect_ident()?;
                            if r_name != rst_kw { self.error(format!("expected `{}`", rst_kw)); return None; }
                            if !self.expect(TokenKind::Assign, "`=`") { return None; }
                            let reset_expr = self.parse_expr(0);
                            if !self.expect(TokenKind::RParen, "`)`") { return None; }
                            if !self.expect(TokenKind::Semicolon, "`;`") { return None; }
                            let span = kwstart.merge(self.prev_span());
                            stmts.push(HwStmt::Latch { kind, name, set_expr, reset_expr, span });
                        }
                        "pid" => {
                            let name = self.expect_ident()?;
                            if !self.expect(TokenKind::LParen, "`(`") { return None; }
                            let sp_name = self.expect_ident()?;
                            if sp_name != "sp" { self.error("expected `sp`"); return None; }
                            if !self.expect(TokenKind::Assign, "`=`") { return None; }
                            let sp_expr = self.parse_expr(0);
                            if !self.expect(TokenKind::Comma, "`,`") { return None; }
                            let pv_name = self.expect_ident()?;
                            if pv_name != "pv" { self.error("expected `pv`"); return None; }
                            if !self.expect(TokenKind::Assign, "`=`") { return None; }
                            let pv_expr = self.parse_expr(0);
                            if !self.expect(TokenKind::Comma, "`,`") { return None; }
                            let kp_name = self.expect_ident()?;
                            if kp_name != "kp" { self.error("expected `kp`"); return None; }
                            if !self.expect(TokenKind::Assign, "`=`") { return None; }
                            let kp_expr = self.parse_expr(0);
                            if !self.expect(TokenKind::Comma, "`,`") { return None; }
                            let ki_name = self.expect_ident()?;
                            if ki_name != "ki" { self.error("expected `ki`"); return None; }
                            if !self.expect(TokenKind::Assign, "`=`") { return None; }
                            let ki_expr = self.parse_expr(0);
                            if !self.expect(TokenKind::Comma, "`,`") { return None; }
                            let kd_name = self.expect_ident()?;
                            if kd_name != "kd" { self.error("expected `kd`"); return None; }
                            if !self.expect(TokenKind::Assign, "`=`") { return None; }
                            let kd_expr = self.parse_expr(0);
                            if !self.expect(TokenKind::RParen, "`)`") { return None; }
                            if !self.expect(TokenKind::Semicolon, "`;`") { return None; }
                            let span = kwstart.merge(self.prev_span());
                            stmts.push(HwStmt::Pid { name, sp_expr, pv_expr, kp_expr, ki_expr, kd_expr, span });
                        }
                        _ => {
                            self.error("expected `assign`, `always`, `if`, `ton`, `tof`, `ctu`, `ctd`, `r_trig`, `f_trig`, `sr`, `rs`, or `pid`");
                            return None;
                        }
                    }
                }
                _ => {
                    self.error("expected `assign`, `always`, `if`, `ton`, or `tof`");
                    return None;
                }
            }
        }
        Some(stmts)
    }
}

fn parse_int_lit(s: &str) -> Option<u32> {
    let t = s.replace('_', "");
    if let Some(r) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        u32::from_str_radix(r, 16).ok()
    } else if let Some(r) = t.strip_prefix("0b").or_else(|| t.strip_prefix("0B")) {
        u32::from_str_radix(r, 2).ok()
    } else if let Some(r) = t.strip_prefix("0o").or_else(|| t.strip_prefix("0O")) {
        u32::from_str_radix(r, 8).ok()
    } else {
        t.parse().ok()
    }
}