use crate::ast::{Block, Expr, ExprKind, File, FnSig, ItemKind, StmtKind, Ty, TyKind};
use crate::diagnostics::{Collector, Diagnostic, Emitter};
use crate::lexer::Span;
use crate::sema::types::SemTy;
use std::collections::{HashMap, HashSet};

/// কম্পাইল-টাইম থ্রেড-সেফটি মার্কার (Rust-এর Send ও Sync ট্রেইটের সমতুল্য)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThreadSafety {
    pub is_send: bool,
    pub is_sync: bool,
}

impl ThreadSafety {
    pub const SAFE: Self = Self { is_send: true, is_sync: true };
    pub const UNSAFE: Self = Self { is_send: false, is_sync: false };
}

/// প্রোগ্রামের ইউজার-ডিফাইন্ড Struct এবং Enum ফিল্ডগুলোর টাইপ এনভায়রনমেন্ট
#[derive(Debug, Default)]
pub struct TypeEnv {
    pub struct_fields: HashMap<String, Vec<SemTy>>,
    pub enum_variants: HashMap<String, Vec<SemTy>>,
}

impl TypeEnv {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_struct(&mut self, name: impl Into<String>, fields: Vec<SemTy>) {
        self.struct_fields.insert(name.into(), fields);
    }

    pub fn register_enum(&mut self, name: impl Into<String>, variant_payloads: Vec<SemTy>) {
        self.enum_variants.insert(name.into(), variant_payloads);
    }

    /// AST `Ty` কে `SemTy`-তে রূপান্তর করে
    pub fn resolve_ast_ty(&self, ty: &Ty) -> SemTy {
        match &ty.kind {
            TyKind::Unit => SemTy::Unit,
            TyKind::Ref { inner, .. } => SemTy::Ref(Box::new(self.resolve_ast_ty(inner))),
            TyKind::Path(segs) => {
                let name = segs.last().cloned().unwrap_or_default();
                match name.as_str() {
                    "int" | "i32" | "i64" | "isize" | "u32" | "u64" | "usize" => SemTy::Int,
                    "float" | "f64" => SemTy::Float,
                    "f32" => SemTy::F32,
                    "bool" => SemTy::Bool,
                    "char" => SemTy::Char,
                    "string" | "String" | "str" => SemTy::String,
                    _ => SemTy::Struct(name),
                }
            }
            _ => SemTy::Generic("T".into()),
        }
    }

    /// যেকোনো `SemTy` কি `Send` (অন্য থ্রেডে ওনারশিপ ট্রান্সফার নিরাপদ)?
    pub fn is_send(&self, ty: &SemTy) -> bool {
        let mut visited = HashSet::new();
        self.check_send(ty, &mut visited)
    }

    /// যেকোনো `SemTy` কি `Sync` (একাধিক থ্রেডে `&T` শেয়ার করা নিরাপদ)?
    pub fn is_sync(&self, ty: &SemTy) -> bool {
        let mut visited = HashSet::new();
        self.check_sync(ty, &mut visited)
    }

    pub fn evaluate(&self, ty: &SemTy) -> ThreadSafety {
        ThreadSafety {
            is_send: self.is_send(ty),
            is_sync: self.is_sync(ty),
        }
    }

    fn check_send(&self, ty: &SemTy, visited: &mut HashSet<String>) -> bool {
        match ty {
            SemTy::Unit
            | SemTy::Bool
            | SemTy::Int
            | SemTy::Float
            | SemTy::F32
            | SemTy::Char
            | SemTy::String
            | SemTy::Error => true,

            SemTy::Ref(inner) => self.check_sync(inner, visited),
            SemTy::MutRef(inner) => self.check_send(inner, visited),
            SemTy::Pin(inner) | SemTy::UnsafeCell(inner) => self.check_send(inner, visited),
            SemTy::Tensor { elem, .. } => self.check_send(elem, visited),
            SemTy::NeuralModule(name) => !is_non_thread_safe_builtin(name),
            SemTy::Fn(_, _) | SemTy::Generic(_) => true,

            SemTy::Struct(name) => {
                if is_thread_safe_wrapper(name) {
                    return true;
                }
                if is_non_thread_safe_builtin(name) {
                    return false;
                }
                if !visited.insert(format!("S:{}", name)) {
                    return true;
                }
                match self.struct_fields.get(name) {
                    Some(fields) => fields.iter().all(|f| self.check_send(f, visited)),
                    None => true,
                }
            }

            SemTy::Enum(name) => {
                if is_non_thread_safe_builtin(name) {
                    return false;
                }
                if !visited.insert(format!("E:{}", name)) {
                    return true;
                }
                match self.enum_variants.get(name) {
                    Some(payloads) => payloads.iter().all(|p| self.check_send(p, visited)),
                    None => true,
                }
            }
        }
    }

    fn check_sync(&self, ty: &SemTy, visited: &mut HashSet<String>) -> bool {
        match ty {
            SemTy::Unit
            | SemTy::Bool
            | SemTy::Int
            | SemTy::Float
            | SemTy::F32
            | SemTy::Char
            | SemTy::String
            | SemTy::Error => true,

            SemTy::Ref(inner) => self.check_sync(inner, visited),
            SemTy::MutRef(_) | SemTy::UnsafeCell(_) => false,
            SemTy::Pin(inner) => self.check_sync(inner, visited),
            SemTy::Tensor { elem, .. } => self.check_sync(elem, visited),
            SemTy::NeuralModule(name) => !is_non_thread_safe_builtin(name),
            SemTy::Fn(_, _) | SemTy::Generic(_) => true,

            SemTy::Struct(name) => {
                if is_thread_safe_wrapper(name) {
                    return true;
                }
                if is_non_thread_safe_builtin(name) || is_unsync_interior_mut(name) {
                    return false;
                }
                if !visited.insert(format!("SyncS:{}", name)) {
                    return true;
                }
                match self.struct_fields.get(name) {
                    Some(fields) => fields.iter().all(|f| self.check_sync(f, visited)),
                    None => true,
                }
            }

            SemTy::Enum(name) => {
                if is_non_thread_safe_builtin(name) || is_unsync_interior_mut(name) {
                    return false;
                }
                if !visited.insert(format!("SyncE:{}", name)) {
                    return true;
                }
                match self.enum_variants.get(name) {
                    Some(payloads) => payloads.iter().all(|p| self.check_sync(p, visited)),
                    None => true,
                }
            }
        }
    }
}

fn is_thread_safe_wrapper(name: &str) -> bool {
    matches!(name, "Mutex" | "RwLock" | "AtomicInt" | "AtomicBool" | "Arc")
}

fn is_non_thread_safe_builtin(name: &str) -> bool {
    matches!(name, "Rc" | "RawPtr" | "ArenaHandle" | "FileHandle")
}

fn is_unsync_interior_mut(name: &str) -> bool {
    matches!(name, "Cell" | "RefCell" | "UnsafeCell")
}

/// থ্রেড বা অ্যাসিঙ্ক বাউন্ডারিতে ভ্যারিয়েবল পাঠানোর সময় ভ্যালিডেশন হেল্পার
pub fn verify_thread_transfer(
    env: &TypeEnv,
    var_name: &str,
    ty: &SemTy,
    require_sync: bool,
) -> Result<(), String> {
    if !env.is_send(ty) {
        return Err(format!(
            "[Thread Safety Error] `{}` (type `{}`) cannot be sent across threads because it does not implement `Send`",
            var_name, ty
        ));
    }
    if require_sync && !env.is_sync(ty) {
        return Err(format!(
            "[Thread Safety Error] `{}` (type `{}`) cannot be shared between threads because it does not implement `Sync`",
            var_name, ty
        ));
    }
    Ok(())
}

/// পুরো Aster `File` থেকে `TypeEnv` তৈরি করে এবং থ্রেড বাউন্ডারি চেক চালায়
pub fn verify_file_thread_safety(file: &File, collector: &mut Collector) {
    let mut env = TypeEnv::new();

    // ১. সব Struct ও Enum টাইপ TypeEnv-এ রেজিস্টার করা
    for item in &file.items {
        match &item.kind {
            ItemKind::Struct(st) => {
                let fields = st.fields.iter().map(|f| env.resolve_ast_ty(&f.ty)).collect();
                env.register_struct(&st.name, fields);
            }
            ItemKind::Enum(en) => {
                let payloads = en
                    .variants
                    .iter()
                    .flat_map(|v| v.payload.iter().map(|p| env.resolve_ast_ty(p)))
                    .collect();
                env.register_enum(&en.name, payloads);
            }
            _ => {}
        }
    }

    // ২. StaticMut গ্লোবাল ভ্যারিয়েবলগুলোর Sync যাচাই করা
    for item in &file.items {
        if let ItemKind::StaticMut { name, ty, .. } = &item.kind {
            let sem_ty = env.resolve_ast_ty(ty);
            if let Err(msg) = verify_thread_transfer(&env, name, &sem_ty, true) {
                collector.emit(Diagnostic::error(msg, item.span));
            }
        }
    }

    // ৩. async fn প্যারামিটার ও বডির ভেতরে থ্রেড/স্পন কল যাচাই করা
    for item in &file.items {
        match &item.kind {
            ItemKind::Fn(sig) => check_fn_thread_safety(&env, sig, item.span, collector),
            ItemKind::Impl(imp) => {
                for method in &imp.methods {
                    check_fn_thread_safety(&env, method, imp.span, collector);
                }
            }
            _ => {}
        }
    }
}

fn check_fn_thread_safety(
    env: &TypeEnv,
    sig: &FnSig,
    fallback_span: Span,
    collector: &mut Collector,
) {
    if sig.is_async {
        for (param_name, param_ty) in &sig.params {
            let sem_ty = env.resolve_ast_ty(param_ty);
            if let Err(msg) = verify_thread_transfer(env, param_name, &sem_ty, false) {
                collector.emit(Diagnostic::error(msg, sig.body.span));
            }
        }
    }

    let mut var_types: HashMap<String, SemTy> = sig
        .params
        .iter()
        .map(|(n, t)| (n.clone(), env.resolve_ast_ty(t)))
        .collect();

    check_block_exprs(env, &sig.body, &mut var_types, fallback_span, collector);
}

fn check_block_exprs(
    env: &TypeEnv,
    block: &Block,
    var_types: &mut HashMap<String, SemTy>,
    span: Span,
    collector: &mut Collector,
) {
    for stmt in &block.stmts {
        match &stmt.kind {
            StmtKind::Let { name, ty, init, .. } => {
                if let Some(explicit_ty) = ty {
                    var_types.insert(name.clone(), env.resolve_ast_ty(explicit_ty));
                }
                if let Some(expr) = init {
                    check_expr_thread_safety(env, expr, var_types, stmt.span, collector);
                }
            }
            StmtKind::Assign { value, .. } | StmtKind::Expr(value) => {
                check_expr_thread_safety(env, value, var_types, stmt.span, collector);
            }
            StmtKind::Return(Some(expr)) | StmtKind::Break(Some(expr)) => {
                check_expr_thread_safety(env, expr, var_types, stmt.span, collector);
            }
            StmtKind::While { cond, body } => {
                check_expr_thread_safety(env, cond, var_types, stmt.span, collector);
                check_block_exprs(env, body, var_types, body.span, collector);
            }
            StmtKind::ForRange { start, end, body, .. } => {
                check_expr_thread_safety(env, start, var_types, stmt.span, collector);
                check_expr_thread_safety(env, end, var_types, stmt.span, collector);
                check_block_exprs(env, body, var_types, body.span, collector);
            }
            _ => {}
        }
    }
    if let Some(tail) = &block.tail {
        check_expr_thread_safety(env, tail, var_types, span, collector);
    }
}

fn check_expr_thread_safety(
    env: &TypeEnv,
    expr: &Expr,
    var_types: &mut HashMap<String, SemTy>,
    span: Span,
    collector: &mut Collector,
) {
    match &expr.kind {
        ExprKind::Call { callee, args } => {
            let is_thread_boundary_call = match &callee.kind {
                ExprKind::Path(segs) => segs
                    .last()
                    .map(|n| matches!(n.as_str(), "spawn" | "thread_spawn" | "send_thread" | "tokio_spawn"))
                    .unwrap_or(false),
                _ => false,
            };

            if is_thread_boundary_call {
                for arg in args {
                    if let ExprKind::Path(segs) = &arg.kind {
                        if let Some(vname) = segs.first() {
                            if let Some(vty) = var_types.get(vname) {
                                if let Err(msg) = verify_thread_transfer(env, vname, vty, false) {
                                    collector.emit(Diagnostic::error(msg, expr.span));
                                }
                            }
                        }
                    }
                }
            }

            for arg in args {
                check_expr_thread_safety(env, arg, var_types, expr.span, collector);
            }
        }
        ExprKind::If { cond, then_block, else_branch } => {
            check_expr_thread_safety(env, cond, var_types, span, collector);
            check_block_exprs(env, then_block, var_types, then_block.span, collector);
            if let Some(eb) = else_branch {
                check_expr_thread_safety(env, eb, var_types, span, collector);
            }
        }
        ExprKind::Block(blk) => {
            check_block_exprs(env, blk, var_types, blk.span, collector);
        }
        ExprKind::Binary { left, right, .. } => {
            check_expr_thread_safety(env, left, var_types, span, collector);
            check_expr_thread_safety(env, right, var_types, span, collector);
        }
        ExprKind::Unary { expr: inner, .. }
        | ExprKind::Paren(inner)
        | ExprKind::Try { inner }
        | ExprKind::Await { inner }
        | ExprKind::Cast { expr: inner, .. } => {
            check_expr_thread_safety(env, inner, var_types, span, collector);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_primitives_and_tensors_are_send_sync() {
        let env = TypeEnv::new();
        assert_eq!(env.evaluate(&SemTy::Int), ThreadSafety::SAFE);
        assert_eq!(env.evaluate(&SemTy::String), ThreadSafety::SAFE);

        let tensor_ty = SemTy::Tensor {
            elem: Box::new(SemTy::F32),
            shape: vec![1, 3, 224, 224],
        };
        assert_eq!(env.evaluate(&tensor_ty), ThreadSafety::SAFE);
    }

    #[test]
    fn test_unsync_refcell_blocks_ref_send_and_sync() {
        let mut env = TypeEnv::new();
        env.register_struct("BadState", vec![SemTy::Struct("RefCell".into())]);

        let bad_ty = SemTy::Struct("BadState".into());
        assert!(env.is_send(&bad_ty));
        assert!(!env.is_sync(&bad_ty));

        let ref_bad = SemTy::Ref(Box::new(bad_ty));
        assert!(!env.is_send(&ref_bad));
        assert!(verify_thread_transfer(&env, "state_ref", &ref_bad, false).is_err());
    }

    #[test]
    fn test_raw_ptr_struct_is_neither_send_nor_sync() {
        let mut env = TypeEnv::new();
        env.register_struct("CBuffer", vec![SemTy::Struct("RawPtr".into()), SemTy::Int]);

        let cbuf = SemTy::Struct("CBuffer".into());
        assert_eq!(env.evaluate(&cbuf), ThreadSafety::UNSAFE);
        assert!(verify_thread_transfer(&env, "buf", &cbuf, false).is_err());
    }
}

// === 10/10 Upgrade: Scoped Thread Borrow Verification ===
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopedBorrow {
    pub place_root: String,
    pub is_mutable: bool,
    pub outlives_scope: bool,
}

pub fn verify_scoped_borrows(borrows: &[ScopedBorrow]) -> Result<(), Vec<String>> {
    let mut errs = Vec::new();
    for b in borrows {
        if !b.outlives_scope {
            errs.push(format!(
                "E0709: borrowed value '{}' does not live long enough for scoped thread",
                b.place_root
            ));
        }
    }
    if errs.is_empty() { Ok(()) } else { Err(errs) }
}

#[cfg(test)]
mod tests_10of10_unsafecell {
    use super::*;

    #[test]
    fn unsafecell_is_not_sync_and_scoped_borrow_enforced() {
        let env = TypeEnv::new();
        assert!(!env.is_sync(&SemTy::UnsafeCell(Box::new(SemTy::Int))));
        assert!(env.is_send(&SemTy::UnsafeCell(Box::new(SemTy::Int))));

        let bad_scope = vec![ScopedBorrow {
            place_root: "local_buf".into(),
            is_mutable: true,
            outlives_scope: false,
        }];
        assert!(verify_scoped_borrows(&bad_scope).is_err());
    }
}
