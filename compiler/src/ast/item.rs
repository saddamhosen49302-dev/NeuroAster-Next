//! Items, blocks, and statements.

use super::{Expr, HwModule, Ty};
use crate::lexer::Span;

/// A top-level item.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// What kind of item.
    pub kind: ItemKind,
    /// Whether declared `pub` (visible outside the module).
    pub is_pub: bool,
    /// Module this item was declared in (`None` = root / main file).
    /// Phase 3b: tracked by loader for access-control checks.
    pub source_module: Option<String>,
    /// Source span.
    pub span: Span,
}

/// All item forms.
#[derive(Debug, Clone, PartialEq)]
pub enum ItemKind {
    /// A function definition.
    Fn(FnSig),
    /// A struct definition.
    Struct(StructDef),
    /// An enum definition.
    Enum(EnumDef),
    /// A `use` declaration.
    Use(Vec<String>),
    /// A `mod name;` declaration (declaration only — file loading is Phase 2).
    Mod(String),
    /// A `mod name { ... }` inline module (Phase 4).
    ModInline(String, Vec<Item>),
    /// A hardware (RTL) module.
    Hw(HwModule),
    /// An `impl Type { ... }` block.
    Impl(ImplBlock),
    /// A `static mut NAME: TYPE = INIT;` global mutable binding.
    /// Used for ISR-shared state; emitted as `static volatile`.
    StaticMut {
        name: String,
        ty: super::Ty,
        init: Option<Expr>,
        reg_addr: Option<(i64, u8)>,
        /// PLC I/O binding (e.g., "%I0.0").
        plc_io: Option<String>,
    },
    /// A top-level constant binding: `const NAME: TYPE = EXPR;`.
    Const {
        name: String,
        ty: super::Ty,
        init: Expr,
    },
    /// A `trait Name { ... }` definition.
    Trait(TraitDef),
    /// An `extern "C" { ... }` block (foreign fn declarations).
    ExternBlock(ExternBlock),
}

/// A generic type parameter with optional trait bounds (e.g., `T: Show + Debug`).
#[derive(Debug, Clone, PartialEq)]
pub struct GenericParam {
    /// Parameter name (e.g., `T`).
    pub name: String,
    /// Trait bounds (empty = unbounded).
    pub trait_bounds: Vec<String>,
}

/// Function signature and body.
#[derive(Debug, Clone, PartialEq)]
pub struct FnSig {
    /// Function name.
    pub name: String,
    /// Explicit lifetime parameters (e.g., `<'a, 'b>`).
    pub lifetimes: Vec<String>,
    /// Lifetime bounds: `(lifetime, bound)` from `<'a: 'b>`.
    pub lifetime_bounds: Vec<(String, String)>,
    /// Generic type parameters (e.g., `T: Show`).
    pub generic_params: Vec<GenericParam>,
    /// Parameters, each as `(name, type)`.
    pub params: Vec<(String, Ty)>,
    /// Return type, `None` = unit.
    pub ret: Option<Ty>,
    /// Function body.
    pub body: Block,
    /// True if declared with `async` prefix (`async fn foo() {}`). Real
    /// async runtime is P5; flag enables future state-machine transform.
    pub is_async: bool,
    /// IEC POU kind marker (#[function], #[function_block], #[plc_program])
    pub pou_kind: Option<String>,
}

/// An `extern "C" { fn name(params) -> ret; ... }` block.
#[derive(Debug, Clone, PartialEq)]
pub struct ExternBlock {
    /// ABI string (currently only "C" supported).
    pub abi: String,
    /// Foreign function signatures (no bodies).
    pub fns: Vec<FnSig>,
    /// Source span.
    pub span: Span,
}

/// A `trait Name { fn method(self, ...) -> T; ... }` definition.
#[derive(Debug, Clone, PartialEq)]
pub struct TraitDef {
    /// Trait name.
    pub name: String,
    /// Required method signatures (no bodies).
    pub methods: Vec<FnSig>,
    /// Source span.
    pub span: Span,
}

/// An `impl Type { fn method(self, ...) -> T { ... } ... }` block.
#[derive(Debug, Clone, PartialEq)]
pub struct ImplBlock {
    /// The type being impl'd.
    pub type_name: String,
    /// Optional trait being implemented (`impl Show for Point` -> Some("Show")).
    pub trait_name: Option<String>,
    /// Methods defined in the impl block.
    pub methods: Vec<FnSig>,
    /// Source span.
    pub span: Span,
}

/// Struct definition.
#[derive(Debug, Clone, PartialEq)]
pub struct StructDef {
    /// Struct name.
    pub name: String,
    /// Explicit lifetime params (e.g., `<'a>`).
    pub lifetimes: Vec<String>,
    /// Generic type parameters (e.g., `T: Show`).
    pub generic_params: Vec<GenericParam>,
    /// Fields.
    pub fields: Vec<Field>,
}

/// One struct field.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    /// Field name.
    pub name: String,
    /// Field type.
    pub ty: Ty,
    /// Source span.
    pub span: Span,
}

/// Enum definition.
#[derive(Debug, Clone, PartialEq)]
pub struct EnumDef {
    /// Enum name.
    pub name: String,
    /// Lifetime parameters (`enum Foo<'a>`). Empty for non-generic enums.
    pub lifetimes: Vec<String>,
    /// Generic type parameters (`enum Result<T, E>`). Empty for non-generic.
    pub generic_params: Vec<GenericParam>,
    /// Variants.
    pub variants: Vec<Variant>,
}

/// One enum variant.
#[derive(Debug, Clone, PartialEq)]
pub struct Variant {
    /// Variant name.
    pub name: String,
    /// Positional payload types.
    pub payload: Vec<Ty>,
    /// Source span.
    pub span: Span,
}

/// A block `{ ... }` containing statements and an optional tail expression.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    /// Statements executed in sequence.
    pub stmts: Vec<Stmt>,
    /// Final expression whose value is the block value.
    pub tail: Option<Box<Expr>>,
    /// Source span.
    pub span: Span,
}

/// A statement.
#[derive(Debug, Clone, PartialEq)]
pub struct Stmt {
    /// Kind of statement.
    pub kind: StmtKind,
    /// Source span.
    pub span: Span,
}

/// All statement forms.
#[derive(Debug, Clone, PartialEq)]
pub enum StmtKind {
    /// `let name: Ty = init;` (optionally `let mut ...`)
    Let {
        /// Whether the binding can be reassigned.
        mutable: bool,
        /// Binding name.
        name: String,
        /// Optional explicit type.
        ty: Option<Ty>,
        /// Optional initializer.
        init: Option<Expr>,
    },
    /// Assignment: `target = value;`
    Assign {
        /// Place being assigned.
        target: Expr,
        /// New value.
        value: Expr,
    },
    /// Expression statement (`expr;`).
    Expr(Expr),
    /// `return;` or `return expr;`.
    Return(Option<Expr>),
    /// `break;` or `break expr;`.
    Break(Option<Expr>),
    /// `continue;`.
    Continue,
    /// `while cond { body }`
    While {
        /// Loop condition.
        cond: Expr,
        /// Loop body.
        body: Block,
    },
    /// `for name in start..end { body }`
    ForRange {
        /// Loop variable name.
        name: String,
        /// Range start.
        start: Expr,
        /// Range end.
        end: Expr,
        /// Loop body.
        body: Block,
    },
}
