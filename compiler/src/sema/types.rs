//! Semantic types.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SemTy {
    Unit,
    Bool,
    Int,
    Float,
    F32,
    String,
    Char,
    Fn(Vec<SemTy>, Box<SemTy>),
    Struct(String),
    Enum(String),
    Ref(Box<SemTy>),
    Tensor { elem: Box<SemTy>, shape: Vec<usize> },
    NeuralModule(String),
    Generic(String),
    Error,
}

impl SemTy {
    pub fn is_error(&self) -> bool {
        matches!(self, SemTy::Error)
    }

    pub fn is_numeric(&self) -> bool {
        matches!(self, SemTy::Int | SemTy::Float | SemTy::F32)
    }

    /// True for types with Copy semantics (no move required).
    /// For MVP: everything except String is Copy.
    pub fn is_copy_type(&self) -> bool {
        !matches!(self, SemTy::String | SemTy::Struct(_) | SemTy::Enum(_))
    }
}

impl fmt::Display for SemTy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SemTy::Unit => write!(f, "()"),
            SemTy::Bool => write!(f, "bool"),
            SemTy::Int => write!(f, "int"),
            SemTy::Float => write!(f, "float"),
            SemTy::F32 => write!(f, "f32"),
            SemTy::String => write!(f, "string"),
            SemTy::Char => write!(f, "char"),
            SemTy::Struct(n) => write!(f, "{}", n),
            SemTy::Enum(name) => write!(f, "{}", name),
            SemTy::Ref(inner) => write!(f, "&{}", inner),
            SemTy::Tensor { elem, shape } => write!(f, "Tensor<{}, {:?}>", elem, shape),
            SemTy::NeuralModule(m) => write!(f, "{}", m),
            SemTy::Generic(n) => write!(f, "{}", n),
            SemTy::Error => write!(f, "<error>"),
            SemTy::Fn(params, ret) => {
                write!(f, "fn(")?;
                for (i, p) in params.iter().enumerate() {
                    if i > 0 { write!(f, ", ")?; }
                    write!(f, "{}", p)?;
                }
                write!(f, ") -> {}", ret)
            }
        }
    }
}
