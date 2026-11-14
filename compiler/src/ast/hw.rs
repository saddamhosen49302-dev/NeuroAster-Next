//! Hardware (RTL) AST nodes.
#![allow(missing_docs)]

use super::Expr;
use crate::lexer::Span;

#[derive(Debug, Clone, PartialEq)]
pub struct HwModule {
    pub name: String,
    pub ports: Vec<HwPort>,
    pub body: Vec<HwStmt>,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HwPortDir { Input, Output, Inout }

#[derive(Debug, Clone, PartialEq)]
pub struct HwPort {
    pub dir: HwPortDir,
    pub name: String,
    pub bits: Option<(u32, u32)>,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HwEdge { Posedge, Negedge }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HwTimerKind { Ton, Tof }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HwCounterKind { Ctu, Ctd }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HwEdgeTrigKind { RTrig, FTrig }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HwLatchKind { Sr, Rs }

#[derive(Debug, Clone, PartialEq)]
pub struct HwMatchArm {
    pub pattern: Expr,
    pub body: Vec<HwStmt>,
    pub span: Span,
}

#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
pub enum HwStmt {
    Assign { target: String, value: Expr, span: Span },
    Timer {
        kind: HwTimerKind,
        name: String,
        in_expr: Expr,
        pt_expr: Expr,
        span: Span,
    },
    Counter {
        kind: HwCounterKind,
        name: String,
        in_expr: Expr,
        reset_expr: Expr,
        pv_expr: Expr,
        span: Span,
    },
    EdgeTrig {
        kind: HwEdgeTrigKind,
        name: String,
        clk_expr: Expr,
        span: Span,
    },
    Latch {
        kind: HwLatchKind,
        name: String,
        set_expr: Expr,
        reset_expr: Expr,
        span: Span,
    },
    Pid {
        name: String,
        sp_expr: Expr,
        pv_expr: Expr,
        kp_expr: Expr,
        ki_expr: Expr,
        kd_expr: Expr,
        span: Span,
    },
    Always { edge: HwEdge, clk: String, body: Vec<HwStmt>, span: Span },
    AlwaysReset {
        edge: HwEdge,
        clk: String,
        reset_edge: HwEdge,
        reset_clk: String,
        body: Vec<HwStmt>,
        span: Span,
    },
    If {
        cond: Expr,
        then_body: Vec<HwStmt>,
        else_body: Option<Vec<HwStmt>>,
        span: Span,
    },
    Match {
        scrutinee: Expr,
        arms: Vec<HwMatchArm>,
        default: Option<Vec<HwStmt>>,
        span: Span,
    },
}