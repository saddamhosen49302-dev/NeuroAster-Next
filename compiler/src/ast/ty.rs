//! Type syntax.

use crate::lexer::Span;

/// A type as written in source.
#[derive(Debug, Clone, PartialEq)]
pub struct Ty {
    /// Kind of type.
    pub kind: TyKind,
    /// Source span.
    pub span: Span,
}

/// All type forms supported by Aster.
#[derive(Debug, Clone, PartialEq)]
pub enum TyKind {
    /// Named type: `int`, `bool`, `std::io::File`.
    Path(Vec<String>),
    /// Tuple type: `(int, bool)`.
    Tuple(Vec<Ty>),
    /// Array type: `[int]`.
    Array(Box<Ty>, Option<usize>),
    /// Raw pointer: `*int`.
    Ptr(Box<Ty>),
    /// Const raw pointer: `*const int`.
    ConstPtr(Box<Ty>),
    /// Reference type: `&int` or `&mut int`.
    Ref {
        /// Whether the reference is mutable.
        mutable: bool,
        /// Optional explicit lifetime name (e.g., `'a` from `&'a T`).
        lifetime: Option<String>,
        /// Referent type.
        inner: Box<Ty>,
    },
    /// Function pointer type: `fn(int) -> int`.
    Fn {
        /// Parameter types.
        params: Vec<Ty>,
        /// Return type.
        ret: Box<Ty>,
    },
    /// Unit type `()`.
    Tensor { elem: Box<Ty>, shape: Vec<usize> },
    Unit,
}

impl Ty {
    /// Build a type node.
    pub fn new(kind: TyKind, span: Span) -> Self {
        Self { kind, span }
    }
}
