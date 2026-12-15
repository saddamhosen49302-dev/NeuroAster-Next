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
    MutRef(Box<SemTy>),
    Pin(Box<SemTy>),
    UnsafeCell(Box<SemTy>),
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

    /// Copy semantics for primitive/reference/tensor types; String, Struct, Enum, MutRef, Pin, UnsafeCell move.
    pub fn is_copy_type(&self) -> bool {
        matches!(
            self,
            SemTy::Unit
                | SemTy::Bool
                | SemTy::Int
                | SemTy::Float
                | SemTy::F32
                | SemTy::Char
                | SemTy::Ref(_)
                | SemTy::Tensor { .. }
        )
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
            SemTy::MutRef(inner) => write!(f, "&mut {}", inner),
            SemTy::Pin(inner) => write!(f, "Pin<{}>", inner),
            SemTy::UnsafeCell(inner) => write!(f, "UnsafeCell<{}>", inner),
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
