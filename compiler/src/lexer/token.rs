//! Token definitions.

use super::span::Span;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    /// Token kind.
    pub kind: TokenKind,
    /// Source span.
    pub span: Span,
}

impl Token {
    /// Construct a token.
    pub const fn new(kind: TokenKind, span: Span) -> Self {
        Self { kind, span }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum TokenKind {
    // English keywords
    Let, Fn, If, Else, While, For, Return,
    Struct, Enum, Trait, Impl, Use, Mod,
    Extern, Unsafe, Pub, SelfTok, Super, As, In,
    Type, Ref, Mut, Move, Static, Const, Async, Await,
    Loop, Break, Continue, Match, Crate, Union,

    // RTL keywords
    Module, Endmodule, Input, Output, Inout,
    Wire, Reg, HwAssign, Always, Posedge, Negedge,
    Parameter, LocalParam,

    // Bangla keywords
    FnBangla, IfBangla, ElseBangla, WhileBangla, ForBangla,
    ReturnBangla, LetBangla, PrintBangla, BlinkBangla,
    TryBangla, CatchBangla, ThrowBangla,
    TrueBangla, FalseBangla, StructBangla, EnumBangla,
    ImplBangla, UseBangla, ModBangla, LoopBangla,
    BreakBangla, ContinueBangla,

    // Literals
    Ident(String),
    IntLit(String),
    FloatLit(String),
    StringLit(String),
    RawString(String),
    CharLit(char),
    BoolLit(bool),
    Lifetime(String),

    // Operators / punctuation
    Plus, Minus, Star, Slash, Percent,
    And, Or, Xor, Not,
    Eq, Neq, Lt, Le, Gt, Ge,
    Assign,
    AddAssign, SubAssign, MulAssign, DivAssign, ModAssign,
    AndAssign, OrAssign, XorAssign,
    ShlAssign, ShrAssign,
    LeftShift, RightShift,
    AndAnd, OrOr,
    Arrow, FatArrow, PathSep,
    Dot, DotDot, DotDotDot,
    At,
    Question,
    Tilde,

    // Delimiters
    LParen, RParen, LBrace, RBrace, LBracket, RBracket,
    Comma, Semicolon, Colon,
    Underscore,
    Hash,

    // Special
    Eof,
    Error(String),
}

impl TokenKind {
    /// True for any keyword.
    pub fn is_keyword(&self) -> bool {
        use TokenKind::*;
        matches!(self,
            Let | Fn | If | Else | While | For | Return
            | Struct | Enum | Trait | Impl | Use | Mod
            | Extern | Unsafe | Pub | SelfTok | Super | As | In
            | Type | Ref | Mut | Move | Static | Const | Async | Await
            | Loop | Break | Continue | Match | Crate | Union
            | Module | Endmodule | Input | Output | Inout
            | Wire | Reg | HwAssign | Always | Posedge | Negedge
            | Parameter | LocalParam
            | FnBangla | IfBangla | ElseBangla | WhileBangla | ForBangla
            | ReturnBangla | LetBangla | PrintBangla | BlinkBangla
            | TryBangla | CatchBangla | ThrowBangla
            | TrueBangla | FalseBangla | StructBangla | EnumBangla
            | ImplBangla | UseBangla | ModBangla | LoopBangla
            | BreakBangla | ContinueBangla)
    }

    /// True for any literal.
    pub fn is_literal(&self) -> bool {
        matches!(self,
            TokenKind::IntLit(_) | TokenKind::FloatLit(_)
            | TokenKind::StringLit(_) | TokenKind::RawString(_)
            | TokenKind::CharLit(_) | TokenKind::BoolLit(_))
    }

    /// True if identifier.
    pub fn is_ident(&self) -> bool {
        matches!(self, TokenKind::Ident(_))
    }

    /// True if error.
    pub fn is_error(&self) -> bool {
        matches!(self, TokenKind::Error(_))
    }
}
