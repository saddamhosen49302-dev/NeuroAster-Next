//! # Lexer
//!
//! ## Example
//!
//! ```
//! use aster_compiler::lexer::{Lexer, TokenKind};
//! let mut lx = Lexer::new("let x = 42;");
//! assert_eq!(lx.next_token().kind, TokenKind::Let);
//! assert!(matches!(lx.next_token().kind, TokenKind::Ident(s) if s == "x"));
//! assert_eq!(lx.next_token().kind, TokenKind::Assign);
//! assert!(matches!(lx.next_token().kind, TokenKind::IntLit(s) if s == "42"));
//! assert_eq!(lx.next_token().kind, TokenKind::Semicolon);
//! assert_eq!(lx.next_token().kind, TokenKind::Eof);
//! ```

mod keywords;
mod span;
mod token;
mod tokenizer;

#[cfg(test)]
mod tests;

pub use span::Span;
pub use token::{Token, TokenKind};
pub use tokenizer::Lexer;
