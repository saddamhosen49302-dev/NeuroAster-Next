pub mod builtin_sigs;
//! # NeuroAster Compiler
//!
//! M1: lexer. M2: AST + Parser. M3: Semantic analysis. M4: C codegen.

#![deny(unsafe_code)]
#![warn(rust_2018_idioms)]

pub mod manifest;
pub mod module_resolver;
pub mod static_safety;
pub mod ast;
pub mod codegen;
pub mod diagnostics;
pub mod lexer;
pub mod parser;
pub mod loader;
pub mod sema;

pub use codegen::emit_c;
pub use lexer::{Lexer, Span, Token, TokenKind};
pub use parser::parse_source;
pub use sema::{check, CheckResult, SemTy};

pub mod format;
pub mod symbols;



