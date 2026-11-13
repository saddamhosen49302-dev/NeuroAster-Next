//! Expression syntax.

use crate::lexer::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add, Sub, Mul, Div, Rem,
    Eq, Ne, Lt, Le, Gt, Ge,
    And, Or,
    BitAnd, BitOr, BitXor,
    Shl, Shr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnOp {
    Neg, Not, BitNot, Deref, Ref, RefMut,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Lit {
    Int(String),
    Float(String),
    Str(String),
    Char(char),
    Bool(bool),
    Unit,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExprKind {
    Lit(Lit),
    /// Postfix `expr?` — try operator. Statement-position desugar in codegen.
    Try {
        /// The expression being unwrapped.
        inner: Box<Expr>,
    },
    Path(Vec<String>),
    Unary {
        op: UnOp,
        expr: Box<Expr>,
    },
    Binary {
        op: BinOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<Expr>,
    },
    Paren(Box<Expr>),
    Field {
        object: Box<Expr>,
        name: String,
    },
    Index {
        object: Box<Expr>,
        index: Box<Expr>,
    },
    Tuple(Vec<Expr>),
    Array(Vec<Expr>),
    Block(super::item::Block),
    If {
        cond: Box<Expr>,
        then_block: super::item::Block,
        else_branch: Option<Box<Expr>>,
    },
    StructLit {
        name: String,
        fields: Vec<(String, Expr)>,
    },
    Match {
        scrutinee: Box<Expr>,
        arms: Vec<MatchArm>,
    },
    /// Postfix `.await` â€” awaiting a future value. Eager MVP: identity
    /// helper call at codegen (assumes Ready immediately). Real suspension
    /// at P5-future.
    Await {
        /// The expression being awaited.
        inner: Box<Expr>,
    },
    /// Closure: `|x: int| x + 1` or `|x: int| -> int { x + 1 }`.
    /// MVP: params must be type-annotated; captures deferred.
    Closure {
        params: Vec<(String, super::ty::Ty)>,
        ret: Option<super::ty::Ty>,
        body: Box<Expr>,
    },
    /// Postfix cast: `expr as Ty` â€” Rust-style precedence.
    Cast {
        expr: Box<Expr>,
        ty: super::ty::Ty,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Pattern {
    Lit(Lit),
    Wildcard,
    Bind(String),
    EnumVariant {
        enum_name: String,
        variant_name: String,
        payload_binds: Vec<String>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatchArm {
    pub pattern: Pattern,
    pub guard: Option<Expr>,
    pub body: Expr,
    pub span: Span,
}

impl Expr {
    pub fn new(kind: ExprKind, span: Span) -> Self {
        Self { kind, span }
    }
}
