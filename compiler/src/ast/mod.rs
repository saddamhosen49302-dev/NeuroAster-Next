//! Abstract Syntax Tree definitions.

mod expr;
mod hw;
mod item;
pub(crate) mod ty;

pub use expr::{BinOp, Expr, ExprKind, Lit, MatchArm, Pattern, UnOp};
pub use hw::{HwCounterKind, HwEdge, HwEdgeTrigKind, HwLatchKind, HwMatchArm, HwModule, HwPort, HwPortDir, HwStmt, HwTimerKind};
pub use item::{Block, EnumDef, ExternBlock, Field, FnSig, GenericParam, ImplBlock, Item, ItemKind, TraitDef, Stmt, StmtKind, StructDef, Variant};
pub use ty::{Ty, TyKind};

use crate::lexer::Span;

/// A source file: a sequence of top-level items.
#[derive(Debug, Clone, PartialEq)]
pub struct File {
    /// Top-level items.
    pub items: Vec<Item>,
    /// Source span.
    pub span: Span,
}