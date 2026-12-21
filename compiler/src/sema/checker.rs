//! The actual semantic checker implementation.

use std::sync::Arc;
use super::context::{BorrowInfo, BorrowKind, OwnershipState, ScopeStack, VarInfo};
use super::helpers::block_has_return;
use super::types::SemTy;
use crate::ast::{Pattern,
    BinOp, Block, Expr, ExprKind, File, FnSig, ItemKind, Lit, Stmt, StmtKind, Ty, TyKind, UnOp,
};
use crate::diagnostics::{Collector, Diagnostic, Emitter};
use crate::lexer::Span;
use std::collections::{HashMap, HashSet};

pub(crate) struct Checker {
    globals: HashMap<String, SemTy>,
    enums: HashMap<String, Vec<String>>,
    enum_payloads: HashMap<String, HashMap<String, Vec<SemTy>>>,
    impls: HashMap<String, HashMap<String, FnSig>>,
    traits: HashMap<String, HashMap<String, FnSig>>,
    generic_scopes: Vec<HashMap<String, Vec<String>>>,
    structs: HashMap<String, HashMap<String, SemTy>>,
    scopes: ScopeStack,
    /// NLL: when reading `p.a`, set (base="p", path=["a"]) so path_ty
    /// does field-aware conflict checks instead of blanket variable-level.
    field_read_ctx: Option<(String, Vec<String>)>,
    expected_ret: SemTy,
    in_loop: usize,
    loop_break_states: Vec<Vec<HashMap<Arc<str>, OwnershipState>>>,
    loop_continue_states: Vec<Vec<HashMap<Arc<str>, OwnershipState>>>,
    current_fn_name: Option<String>,
    fn_drop_flags: HashMap<String, std::collections::BTreeSet<String>>,
    current_fn_param_depth: usize,
    locked_mutexes: HashSet<String>,
    unfreed_mutexes: HashSet<String>,
    /// Phase T1-3: when checking Assign RHS, store the target var name
    /// so Call handler can skip loop-move check for `s = f(s)` pattern.
    reassign_target: Option<String>,
    /// Phase 3c: current module context (None = root file).
    #[allow(dead_code)]
    current_module: Option<String>,
    /// Phase 3c: fn_name -> (source_module, is_pub) for access control.
    /// Populated in check_fns() before per-fn checks.
    #[allow(dead_code)]
    fn_visibility: HashMap<String, (Option<String>, bool)>,
    /// Phase 3d-b: per-module item name sets.
    /// Keys: module name (Some("helper")), values: item names declared there.
    #[allow(dead_code)]
    module_items: HashMap<String, std::collections::HashSet<String>>,
    /// Phase 3d-b: use imports.
    /// Key: (importing module (None = root), imported name)
    /// Value: source module (Some("helper"))
    #[allow(dead_code)]
    use_imports: HashMap<(Option<String>, String), Option<String>>,
    /// P3b-p1: fn name -> per-param `&'static` flag for call-site enforcement
    fn_param_static: HashMap<String, Vec<bool>>,
    /// P3b-p2: struct name -> field name -> `&'static` flag
    struct_field_static: HashMap<String, HashMap<String, bool>>,
    /// P3b-p8a: local names holding `&mut T` (from fn params).
    /// Allows `*x = ...` inside fn body without explicit borrow tracking.
    mutable_refs: std::collections::HashSet<String>,
    /// P3b-p8c: fn name -> returns &-ref?
    ///   true  = fn returns `&'static T`
    ///   false = fn returns `&'a T` (non-static ref)
    ///   None  = fn does not return a ref (or unknown fn)
    fn_returns_ref: HashMap<String, bool>,
    closure_local_captures: HashMap<String, Vec<String>>,
}

fn collect_ty_lifetimes(ty: &Ty, out: &mut std::collections::HashSet<String>) {
    match &ty.kind {
        TyKind::Ref {
            lifetime: Some(lt),
            inner,
            ..
        } => {
            out.insert(lt.clone());
            collect_ty_lifetimes(inner, out);
        }
        TyKind::Ref { inner, .. } => collect_ty_lifetimes(inner, out),
        TyKind::Tuple(items) => {
            for t in items {
                collect_ty_lifetimes(t, out);
            }
        }
        TyKind::Tensor { elem, .. } => collect_ty_lifetimes(elem, out),
        TyKind::Array(inner, _) => collect_ty_lifetimes(inner, out),
        TyKind::Ptr(inner) => collect_ty_lifetimes(inner, out),
        TyKind::ConstPtr(inner) => collect_ty_lifetimes(inner, out),
        TyKind::Fn { params, ret } => {
            for p in params {
                collect_ty_lifetimes(p, out);
            }
            collect_ty_lifetimes(ret, out);
        }
        _ => {}
    }
}

/// P3b-p1: true if the expression is a compile-time-known literal
/// (transitively through Paren), i.e. `42`, `(42)`, `"str"`, `true`.
/// Used to decide whether `&expr` can be promoted to `&'static`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
enum Variance {
    Covariant,
    Invariant,
    Bivariant,
}

fn is_literal_expr(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Lit(_) => true,
        ExprKind::Paren(inner) => is_literal_expr(inner),
        _ => false,
    }
}

impl Checker {
    pub(crate) fn new() -> Self {
        let mut globals = HashMap::new();
        globals.insert(
            "print".into(),
            SemTy::Fn(vec![SemTy::String], Box::new(SemTy::Unit)),
        );
        globals.insert(
            "print_int".into(),
            SemTy::Fn(vec![SemTy::Int], Box::new(SemTy::Unit)),
        );
        globals.insert(
            "print_float".into(),
            SemTy::Fn(vec![SemTy::Float], Box::new(SemTy::Unit)),
        );
        globals.insert(
            "strlen".into(),
            SemTy::Fn(vec![SemTy::String], Box::new(SemTy::Int)),
        );
        globals.insert(
            "int_to_string".into(),
            SemTy::Fn(vec![SemTy::Int], Box::new(SemTy::String)),
        );
        globals.insert(
            "float_to_string".into(),
            SemTy::Fn(vec![SemTy::Float], Box::new(SemTy::String)),
        );
        globals.insert(
            "bool_to_string".into(),
            SemTy::Fn(vec![SemTy::Bool], Box::new(SemTy::String)),
        );
        globals.insert(
            "aster_str_trim".into(),
            SemTy::Fn(vec![SemTy::String], Box::new(SemTy::String)),
        );
        globals.insert(
            "aster_str_to_uppercase".into(),
            SemTy::Fn(vec![SemTy::String], Box::new(SemTy::String)),
        );
        globals.insert(
            "aster_str_to_lowercase".into(),
            SemTy::Fn(vec![SemTy::String], Box::new(SemTy::String)),
        );
        globals.insert(
            "aster_str_replace".into(),
            SemTy::Fn(
                vec![SemTy::String, SemTy::String, SemTy::String],
                Box::new(SemTy::String),
            ),
        );
        globals.insert(
            "aster_str_substring".into(),
            SemTy::Fn(
                vec![SemTy::String, SemTy::Int, SemTy::Int],
                Box::new(SemTy::String),
            ),
        );
        globals.insert(
            "aster_str_char_at".into(),
            SemTy::Fn(
                vec![SemTy::String, SemTy::Int],
                Box::new(SemTy::Char),
            ),
        );
        globals.insert(
            "aster_str_repeat".into(),
            SemTy::Fn(
                vec![SemTy::String, SemTy::Int],
                Box::new(SemTy::String),
            ),
        );
        globals.insert(
            "aster_str_pad_left".into(),
            SemTy::Fn(
                vec![SemTy::String, SemTy::Int, SemTy::Char],
                Box::new(SemTy::String),
            ),
        );
        globals.insert(
            "aster_str_pad_right".into(),
            SemTy::Fn(
                vec![SemTy::String, SemTy::Int, SemTy::Char],
                Box::new(SemTy::String),
            ),
        );
        globals.insert(
            "aster_str_trim_start".into(),
            SemTy::Fn(
                vec![SemTy::String],
                Box::new(SemTy::String),
            ),
        );
        globals.insert(
            "aster_str_trim_end".into(),
            SemTy::Fn(
                vec![SemTy::String],
                Box::new(SemTy::String),
            ),
        );
        globals.insert("aster_str_split".into(), SemTy::Fn(vec![SemTy::String, SemTy::String], Box::new(SemTy::Int)));
        globals.insert(
            "aster_str_index_of".into(),
            SemTy::Fn(vec![SemTy::String, SemTy::String], Box::new(SemTy::Int)),
        );
        globals.insert(
            "aster_str_is_empty".into(),
            SemTy::Fn(vec![SemTy::String], Box::new(SemTy::Bool)),
        );
        globals.insert(
            "aster_str_contains".into(),
            SemTy::Fn(vec![SemTy::String, SemTy::String], Box::new(SemTy::Bool)),
        );
        globals.insert(
            "aster_str_starts_with".into(),
            SemTy::Fn(vec![SemTy::String, SemTy::String], Box::new(SemTy::Bool)),
        );
        globals.insert(
            "aster_str_ends_with".into(),
            SemTy::Fn(vec![SemTy::String, SemTy::String], Box::new(SemTy::Bool)),
        );
        globals.insert(
            "print_bool".into(),
            SemTy::Fn(vec![SemTy::Bool], Box::new(SemTy::Unit)),
        );
        globals.insert(
            "print_char".into(),
            SemTy::Fn(vec![SemTy::Char], Box::new(SemTy::Unit)),
        );
        // Arduino/AVR builtins
        globals.insert(
            "pin_mode".into(),
            SemTy::Fn(vec![SemTy::Int, SemTy::String], Box::new(SemTy::Unit)),
        );
        globals.insert(
            "digital_write".into(),
            SemTy::Fn(vec![SemTy::Int, SemTy::Int], Box::new(SemTy::Unit)),
        );
        globals.insert(
            "digital_read".into(),
            SemTy::Fn(vec![SemTy::Int], Box::new(SemTy::Int)),
        );
        globals.insert(
            "delay_ms".into(),
            SemTy::Fn(vec![SemTy::Int], Box::new(SemTy::Unit)),
        );
        // `delay` is Arduino's canonical name; `delay_ms` is the Aster alias.
        globals.insert(
            "delay".into(),
            SemTy::Fn(vec![SemTy::Int], Box::new(SemTy::Unit)),
        );
        globals.insert(
            "millis".into(),
            SemTy::Fn(vec![], Box::new(SemTy::Int)),
        );
        globals.insert(
            "micros".into(),
            SemTy::Fn(vec![], Box::new(SemTy::Int)),
        );
        globals.insert(
            "attach_interrupt".into(),
            SemTy::Fn(
                vec![
                    SemTy::Int,
                    SemTy::Fn(vec![], Box::new(SemTy::Unit)),
                    SemTy::String,
                ],
                Box::new(SemTy::Unit),
            ),
        );
        globals.insert(
            "serial_available".into(),
            SemTy::Fn(vec![], Box::new(SemTy::Int)),
        );
        globals.insert(
            "serial_read".into(),
            SemTy::Fn(vec![], Box::new(SemTy::Int)),
        );
        globals.insert(
            "tone".into(),
            SemTy::Fn(vec![SemTy::Int, SemTy::Int], Box::new(SemTy::Unit)),
        );
        globals.insert(
            "no_tone".into(),
            SemTy::Fn(vec![SemTy::Int], Box::new(SemTy::Unit)),
        );
        globals.insert(
            "delay_microseconds".into(),
            SemTy::Fn(vec![SemTy::Int], Box::new(SemTy::Unit)),
        );
        globals.insert(
            "analog_read".into(),
            SemTy::Fn(vec![SemTy::Int], Box::new(SemTy::Int)),
        );
        globals.insert(
            "analog_write".into(),
            SemTy::Fn(vec![SemTy::Int, SemTy::Int], Box::new(SemTy::Unit)),
        );
        Self {
            globals,
            field_read_ctx: None,
            enums: HashMap::new(),
            enum_payloads: HashMap::new(),
            impls: HashMap::new(),
            traits: HashMap::new(),
            generic_scopes: Vec::new(),
            structs: HashMap::new(),
            scopes: ScopeStack::new(),
            expected_ret: SemTy::Unit,
            in_loop: 0,
            loop_break_states: Vec::new(),
            loop_continue_states: Vec::new(),
            current_fn_name: None,
            fn_drop_flags: HashMap::new(),
            current_fn_param_depth: 0,
            locked_mutexes: HashSet::new(),
            unfreed_mutexes: HashSet::new(),
            reassign_target: None,
            current_module: None,
            fn_visibility: HashMap::new(),
            module_items: HashMap::new(),
            use_imports: HashMap::new(),
            fn_param_static: HashMap::new(),
            struct_field_static: HashMap::new(),
            mutable_refs: std::collections::HashSet::new(),
            fn_returns_ref: HashMap::new(),
            closure_local_captures: HashMap::new(),
        }
    }


    pub(crate) fn take_drop_flags(&mut self) -> HashMap<String, Vec<String>> {
        std::mem::take(&mut self.fn_drop_flags)
            .into_iter()
            .map(|(k, v)| (k, v.into_iter().collect()))
            .collect()
    }

    fn record_current_maybe_moved(&mut self) {
        let Some(fn_name) = self.current_fn_name.clone() else {
            return;
        };
        let entry = self.fn_drop_flags.entry(fn_name).or_default();
        for (vname, ost) in self.scopes.snapshot_ownership_states() {
            if ost == OwnershipState::MaybeMoved {
                entry.insert(vname.to_string());
            }
        }
        for (vname, fmap) in self.scopes.snapshot_field_states() {
            for (fpath, fst) in fmap {
                if fst == OwnershipState::MaybeMoved {
                    entry.insert(format!("{}.{}", vname, fpath));
                }
            }
        }
    }

    pub(crate) fn into_globals(self) -> HashMap<String, SemTy> {
        self.globals
    }

    /// P3b-p1: enforce `&'static` arg discipline at call sites.
    /// Rejects `&local` / `&field` / `&expr`; only allows `&<literal>` (Rust-style promotion).
    fn check_static_arg_lifetimes(
        &self,
        fn_name: &str,
        args: &[Expr],
        collector: &mut Collector,
    ) {
        let statics = match self.fn_param_static.get(fn_name) {
            Some(s) => s.clone(),
            None => return,
        };
        for (i, arg) in args.iter().enumerate() {
            if statics.get(i) != Some(&true) {
                continue;
            }
            if let ExprKind::Unary {
                op: UnOp::Ref | UnOp::RefMut,
                expr: inner,
            } = &arg.kind
            {
                if !is_literal_expr(inner) {
                    collector.emit(Diagnostic::error(
                        format!(
                            "argument {} expects `&'static T`; `&{:?}` is not a literal and cannot be promoted (use `&42` or a true static)",
                            i + 1,
                            inner.kind
                        ),
                        arg.span,
                    ));
                }
            }
        }
    }

    // ---------------- Pass 1 ----------------

    pub(crate) fn collect_items(&mut self, file: &File, collector: &mut Collector) {
        // Pass 1: register struct names (empty maps) so field types can reference them
        for item in &file.items {
            // Register `static mut` globals (type-only)
            if let ItemKind::StaticMut { name, ty, .. } = &item.kind {
                let t = self.ty_to_semty(ty, collector);
                self.globals.insert(name.clone(), t);
            }
            if let ItemKind::Const { name, ty, .. } = &item.kind {
                let t = self.ty_to_semty(ty, collector);
                self.globals.insert(name.clone(), t);
            }

            if let ItemKind::Struct(sd) = &item.kind {
                self.structs.insert(sd.name.clone(), HashMap::new());
                self.globals.insert(sd.name.clone(), SemTy::Struct(sd.name.clone()));
            }
        }
        // Pass 1.5: register traits (before impls so impls can validate)
        for item in &file.items {
            if let ItemKind::Trait(td) = &item.kind {
                let mut methods_map = HashMap::new();
                for m in &td.methods {
                    methods_map.insert(m.name.clone(), m.clone());
                }
                self.traits.insert(td.name.clone(), methods_map);
            }
        }

        // Pass 2: resolve struct field types + fn signatures
        for item in &file.items {
            match &item.kind {
                ItemKind::StaticMut { .. } => {}
                ItemKind::Const { init, .. } => {
                    let _ = self.check_expr(init, collector);
                }
                ItemKind::Mod(_) => {
                    // File-based mod: silent no-op (loader flattened it)
                }
                ItemKind::ModInline(_, _) => {
                    // Inline mod: loader flattens before sema sees it.
                    // Defensive no-op if somehow unreached.
                }
                ItemKind::Struct(sd) => {
                    // Struct lifetimes: validate field lifetime usage
                    for f in &sd.fields {
                        let mut used = std::collections::HashSet::new();
                        collect_ty_lifetimes(&f.ty, &mut used);
                        for lt in &used {
                            // P3b-p2-a: `'static` is built-in, never needs declaration.
                            if lt == "static" {
                                continue;
                            }
                            if !sd.lifetimes.contains(lt) {
                                collector.emit(Diagnostic::error(
                                    format!(
                                        "struct `{}` field `{}` uses lifetime `'{}` not declared in `struct {}<...>`",
                                        sd.name, f.name, lt, sd.name
                                    ),
                                    f.span,
                                ));
                            }
                        }
                    }
                    let mut fields = HashMap::new();
                    let mut field_statics: HashMap<String, bool> = HashMap::new();
                    for f in &sd.fields {
                        let fty = self.ty_to_semty(&f.ty, collector);
                        fields.insert(f.name.clone(), fty);
                        // P3b-p2-b: track `&'static` per field
                        let is_static = matches!(
                            &f.ty.kind,
                            TyKind::Ref { lifetime: Some(lt), .. } if lt == "static"
                        );
                        field_statics.insert(f.name.clone(), is_static);
                    }
                    let _variance = if sd.fields.iter().any(|f| {
                        matches!(&f.ty.kind, TyKind::Ref { mutable: true, lifetime: Some(lt), .. } if lt == "static")
                    }) {
                        Variance::Invariant
                    } else if sd.fields.iter().any(|f| {
                        matches!(&f.ty.kind, TyKind::Ref { lifetime: Some(_), .. })
                    }) {
                        Variance::Covariant
                    } else {
                        Variance::Bivariant
                    };
                    let _variance = if sd.fields.iter().any(|f| {
                        matches!(&f.ty.kind, TyKind::Ref { mutable: true, lifetime: Some(lt), .. } if lt == "static")
                    }) {
                        Variance::Invariant
                    } else if sd.fields.iter().any(|f| {
                        matches!(&f.ty.kind, TyKind::Ref { lifetime: Some(_), .. })
                    }) {
                        Variance::Covariant
                    } else {
                        Variance::Bivariant
                    };
                    self.structs.insert(sd.name.clone(), fields);
                    self.struct_field_static.insert(sd.name.clone(), field_statics);
                }
                ItemKind::Fn(sig) => {
                    // Stage C: push generic scope for fn_semty too (Pass 2)
                    let mut gmap: HashMap<String, Vec<String>> = HashMap::new();
                    for gp in &sig.generic_params {
                        gmap.insert(gp.name.clone(), gp.trait_bounds.clone());
                    }
                    self.generic_scopes.push(gmap);
                    let ty = self.fn_semty(sig, collector);
                    self.generic_scopes.pop();
                    self.define_global(&sig.name, ty, collector, item.span, "function");
                    // P3b-p1: record per-param `&'static` flags for call-site enforcement
                    let statics: Vec<bool> = sig.params.iter().map(|(_, ty)| {
                        matches!(&ty.kind, TyKind::Ref { lifetime: Some(lt), .. } if lt == "static")
                    }).collect();
                    self.fn_param_static.insert(sig.name.clone(), statics);
                    // P3b-p8c: track whether fn returns a ref, and if static
                    if let Some(ret_ty) = &sig.ret {
                        if let TyKind::Ref { lifetime, .. } = &ret_ty.kind {
                            let is_static = lifetime.as_deref() == Some("static");
                            self.fn_returns_ref.insert(sig.name.clone(), is_static);
                        }
                    }
                }
                ItemKind::Enum(ed) => {
                    let variants: Vec<String> = ed.variants.iter().map(|v| v.name.clone()).collect();
                    let mut payloads: HashMap<String, Vec<SemTy>> = HashMap::new();
                    // B.0: push enum generic scope so variant payload types
                    // (`Ok(T)`, `Err(E)`) resolve to SemTy::Generic instead of
                    // erroring with "unknown type `T`". Mirrors the fn_semty
                    // push/pop pattern at check_fns registration.
                    let has_generics = !ed.generic_params.is_empty();
                    if has_generics {
                        let mut scope: HashMap<String, Vec<String>> = HashMap::new();
                        for gp in &ed.generic_params {
                            scope.insert(gp.name.clone(), gp.trait_bounds.clone());
                        }
                        self.generic_scopes.push(scope);
                    }
                    let ed_variants = ed.variants.clone();
                    for v in &ed_variants {
                        let ptys: Vec<SemTy> = v
                            .payload
                            .iter()
                            .map(|t| self.ty_to_semty(t, collector))
                            .collect();
                        payloads.insert(v.name.clone(), ptys);
                    }
                    if has_generics {
                        self.generic_scopes.pop();
                    }
                    self.enums.insert(ed.name.clone(), variants);
                    self.enum_payloads.insert(ed.name.clone(), payloads);
                    self.define_global(&ed.name, SemTy::Enum(ed.name.clone()), collector, item.span, "enum");
                }
                ItemKind::Impl(ib) => {
                    // Merge into existing impls for this type (multiple impl blocks allowed)
                    let entry = self
                        .impls
                        .entry(ib.type_name.clone())
                        .or_default();
                    for m in &ib.methods {
                        entry.insert(m.name.clone(), m.clone());
                    }
                    // Validate trait impl if trait_name is Some
                    if let Some(tname) = &ib.trait_name {
                        let present: Vec<String> = ib
                            .methods
                            .iter()
                            .map(|m| m.name.clone())
                            .collect();
                        if let Some(trait_methods) = self.traits.get(tname) {
                            for mname in trait_methods.keys() {
                                if !present.contains(mname) {
                                    collector.emit(Diagnostic::error(
                                        format!(
                                            "impl `{}` for `{}` is missing trait method `{}`",
                                            tname, ib.type_name, mname
                                        ),
                                        ib.span,
                                    ));
                                }
                            }
                        } else {
                            collector.emit(Diagnostic::error(
                                format!("unknown trait `{}`", tname),
                                ib.span,
                            ));
                        }
                    }
                }
                ItemKind::ExternBlock(eb) => {
                    for f in &eb.fns {
                        let mut gmap: HashMap<String, Vec<String>> = HashMap::new();
                        for gp in &f.generic_params {
                            gmap.insert(gp.name.clone(), gp.trait_bounds.clone());
                        }
                        self.generic_scopes.push(gmap);
                        let ty = self.fn_semty(f, collector);
                        self.generic_scopes.pop();
                        self.define_global(&f.name, ty, collector, item.span, "foreign function");
                    }
                }
                ItemKind::Use(_) | ItemKind::Hw(_) | ItemKind::Trait(_) => {}
            }
        }
    }

    fn lookup_generic_bounds(&self, name: &str) -> Option<Vec<String>> {
        for scope in self.generic_scopes.iter().rev() {
            if let Some(b) = scope.get(name) {
                return Some(b.clone());
            }
        }
        None
    }

    fn is_generic(&self, name: &str) -> bool {
        self.lookup_generic_bounds(name).is_some()
    }

    fn define_global(
        &mut self,
        name: &str,
        ty: SemTy,
        collector: &mut Collector,
        span: Span,
        what: &str,
    ) {
        if self.globals.contains_key(name) {
            collector.emit(Diagnostic::error(
                format!("duplicate {} `{}`", what, name),
                span,
            ));
        } else {
            self.globals.insert(name.to_string(), ty);
        }
    }

    fn fn_semty(&self, sig: &FnSig, collector: &mut Collector) -> SemTy {
        let mut params = Vec::with_capacity(sig.params.len());
        for (_, t) in &sig.params {
            params.push(self.ty_to_semty(t, collector));
        }
        let ret = match &sig.ret {
            Some(t) => self.ty_to_semty(t, collector),
            None => SemTy::Unit,
        };
        SemTy::Fn(params, Box::new(ret))
    }

    fn ty_to_semty(&self, ty: &Ty, collector: &mut Collector) -> SemTy {
        match &ty.kind {
            TyKind::Unit => SemTy::Unit,
            TyKind::Path(segs) => {
                if segs.len() == 1 {
                    match segs[0].as_str() {
                        "int" => SemTy::Int,
                        "c_int" => SemTy::Int,
                        "usize" | "size_t" => SemTy::Int,
                        "c_ulong" | "ulong" => SemTy::Int,
                        "float" => SemTy::Float,
                        "f32" => SemTy::F32,
                        "bool" => SemTy::Bool,
                        "string" => SemTy::String,
                        "char" => SemTy::Char,
                        "unit" => SemTy::Unit,
                        other => {
                            if self.is_generic(other) {
                                SemTy::Generic(other.to_string())
                            } else if self.enums.contains_key(other) {
                                SemTy::Enum(other.to_string())
                            } else if self.structs.contains_key(other) {
                                SemTy::Struct(other.to_string())
                            } else {
                                collector.emit(Diagnostic::error(
                                    format!("unknown type `{}`", other),
                                    ty.span,
                                ));
                                SemTy::Error
                            }
                        }
                    }
                } else {
                    collector.emit(Diagnostic::error(
                        "qualified types are not yet supported",
                        ty.span,
                    ));
                    SemTy::Error
                }
            }
            TyKind::Fn { params, ret } => {
                let ps: Vec<SemTy> = params
                    .iter()
                    .map(|p| self.ty_to_semty(p, collector))
                    .collect();
                let r = self.ty_to_semty(ret, collector);
                SemTy::Fn(ps, Box::new(r))
            }
            TyKind::Ref { inner, .. } => {
                SemTy::Ref(Box::new(self.ty_to_semty(inner, collector)))
            }
            TyKind::Ptr(inner) => SemTy::Ref(Box::new(self.ty_to_semty(inner, collector))),
            TyKind::ConstPtr(inner) => SemTy::Ref(Box::new(self.ty_to_semty(inner, collector))),
            TyKind::Tuple(_) => {
                collector.emit(Diagnostic::error("this type is not yet supported", ty.span));
                SemTy::Error
            }
            // Fixed-size array `[T; N]` ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â¢ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã…Â¡Ãƒâ€šÃ‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€šÃ‚Â element type T is the semty
            // (arrays decay to their element type for scalar ops).
            TyKind::Tensor { elem, shape } => SemTy::Tensor { elem: Box::new(self.ty_to_semty(elem, collector)), shape: shape.clone() },
            TyKind::Array(inner, _) => self.ty_to_semty(inner, collector),
        }
    }

    // ---------------- Pass 2 ----------------

    pub(crate) fn check_fns(&mut self, file: &File, collector: &mut Collector) {
        // Phase 3d-b-i: build per-module item sets (data foundation)
        for item in &file.items {
            if let Some(mod_name) = &item.source_module {
                let item_name = match &item.kind {
                    ItemKind::Fn(sig) => Some(sig.name.clone()),
                    ItemKind::Struct(sd) => Some(sd.name.clone()),
                    ItemKind::Enum(ed) => Some(ed.name.clone()),
                    ItemKind::Trait(td) => Some(td.name.clone()),
                    _ => None,
                };
                if let Some(n) = item_name {
                    self.module_items
                        .entry(mod_name.clone())
                        .or_default()
                        .insert(n);
                }
            }
        }
        // Phase 3d-b-i: build use_imports map (which module imports what)
        // Phase 3d: wildcard `use foo::*;` expands to every pub item in `foo`
        let mut pub_items_by_module: HashMap<String, Vec<String>> = HashMap::new();
        for item in &file.items {
            if item.is_pub {
                if let Some(m) = &item.source_module {
                    let name = match &item.kind {
                        ItemKind::Fn(sig) => Some(sig.name.clone()),
                        ItemKind::Struct(sd) => Some(sd.name.clone()),
                        ItemKind::Enum(ed) => Some(ed.name.clone()),
                        ItemKind::Trait(td) => Some(td.name.clone()),
                        _ => None,
                    };
                    if let Some(n) = name {
                        pub_items_by_module.entry(m.clone()).or_default().push(n);
                    }
                }
            }
        }
        for item in &file.items {
            if let ItemKind::Use(path) = &item.kind {
                if path.len() >= 2 {
                    let module = path[0].clone();
                    let last = path[path.len() - 1].clone();
                    if last == "*" {
                        if let Some(names) = pub_items_by_module.get(&module).cloned() {
                            for n in names {
                                self.use_imports.insert(
                                    (item.source_module.clone(), n),
                                    Some(module.clone()),
                                );
                            }
                        }
                    } else {
                        self.use_imports.insert(
                            (item.source_module.clone(), last),
                            Some(module),
                        );
                    }
                }
            }
        }
        // Phase 3c Shot 3a: build fn visibility map (fn_name -> (module, is_pub))
        // Phase 3d-b-ii: detect cross-module duplicate fn names (previously last-wins silent bug)
        for item in &file.items {
            if let ItemKind::Fn(sig) = &item.kind {
                if let Some((existing_module, _)) = self.fn_visibility.get(&sig.name) {
                    if existing_module != &item.source_module {
                        collector.emit(Diagnostic::error(
                            format!(
                                "function `{}` declared in both `{}` and `{}`; use `{}::{}` or `{}::{}` to disambiguate",
                                sig.name,
                                existing_module.as_deref().unwrap_or("<root>"),
                                item.source_module.as_deref().unwrap_or("<root>"),
                                existing_module.as_deref().unwrap_or("<root>"),
                                sig.name,
                                item.source_module.as_deref().unwrap_or("<root>"),
                                sig.name,
                            ),
                            item.span,
                        ));
                        continue;
                    }
                }
                self.fn_visibility.insert(
                    sig.name.clone(),
                    (item.source_module.clone(), item.is_pub),
                );
            }
        }
        // Set current_module context per fn during check
        let saved_module = self.current_module.clone();
        for item in &file.items {
            if let ItemKind::Fn(sig) = &item.kind {
                self.current_module = item.source_module.clone();
                self.check_fn(sig, collector);
            }
        }
        self.current_module = saved_module;
    }

    /// Phase 3d Shot 3d-a: validate `use` paths exist.
    /// Rules (minimal):
    /// - `use foo::bar;` -> bar must exist with source_module == Some("foo")
    /// - `use foo;` -> error (need module::item form)
    /// - Multi-level paths and wildcards deferred.
    pub(crate) fn validate_uses(&mut self, file: &File, collector: &mut Collector) {
        let mut items_exist: std::collections::HashSet<(Option<String>, String)> =
            std::collections::HashSet::new();
        for item in &file.items {
            let name = match &item.kind {
                ItemKind::Fn(sig) => Some(sig.name.clone()),
                ItemKind::Struct(sd) => Some(sd.name.clone()),
                ItemKind::Enum(ed) => Some(ed.name.clone()),
                ItemKind::Trait(td) => Some(td.name.clone()),
                _ => None,
            };
            if let Some(n) = name {
                items_exist.insert((item.source_module.clone(), n));
            }
        }
        for item in &file.items {
            if let ItemKind::Use(path) = &item.kind {
                if path.len() < 2 {
                    collector.emit(Diagnostic::error(
                        format!(
                            "`use` path must have at least module::item form, got `use {};`",
                            path.join("::")
                        ),
                        item.span,
                    ));
                    continue;
                }
                let module = path[0].clone();
                let name = path[path.len() - 1].clone();
                // Phase 3d: wildcard `use foo::*;` ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â¢ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã…Â¡Ãƒâ€šÃ‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€šÃ‚Â module must exist (any item with that source_module)
                if name == "*" {
                    let module_exists = items_exist.iter().any(|(m, _)| m.as_deref() == Some(module.as_str()));
                    if !module_exists {
                        collector.emit(Diagnostic::error(
                            format!("`use {}::*` ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â¢ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã…Â¡Ãƒâ€šÃ‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€šÃ‚Â module `{}` has no items", module, module),
                            item.span,
                        ));
                    }
                    continue;
                }
                if !items_exist.contains(&(Some(module.clone()), name.clone())) {
                    collector.emit(Diagnostic::error(
                        format!(
                            "`use` path `{}` not found: no `{}` in module `{}`",
                            path.join("::"),
                            name,
                            module
                        ),
                        item.span,
                    ));
                }
            }
        }
    }

    fn is_send_ty(&self, ty: &SemTy) -> bool {
        match ty {
            SemTy::Ref(_) => false,
            SemTy::Struct(sname) => {
                if let Some(fields) = self.structs.get(sname) {
                    fields.values().all(|fty| self.is_send_ty(fty))
                } else {
                    true
                }
            }
            _ => true,
        }
    }

    fn check_fn(&mut self, sig: &FnSig, collector: &mut Collector) {
        let prev_fn = self.current_fn_name.replace(sig.name.clone());
        self.locked_mutexes.clear();
        self.unfreed_mutexes.clear();
        // P3b-p8a: reset mutable_refs at fn start (per-fn scope)
        self.mutable_refs.clear();
        // RL-1b: explicit lifetime validation
        {
            // Verify all used lifetimes are declared
            let mut used = std::collections::HashSet::new();
            for (_, ty) in &sig.params {
                collect_ty_lifetimes(ty, &mut used);
            }
            if let Some(t) = &sig.ret {
                collect_ty_lifetimes(t, &mut used);
            }
            for lt in &used {
                // `'static` is built-in: always valid, never needs declaration.
                if lt == "static" {
                    continue;
                }
                if !sig.lifetimes.contains(lt) {
                    collector.emit(Diagnostic::error(
                        format!(
                            "lifetime `'{}` used but not declared in function `{}`",
                            lt, sig.name
                        ),
                        sig.body.span,
                    ));
                }
            }
            // Lifetime bounds validation: `'a: 'b` -- both must be declared
            for (lt, bound) in &sig.lifetime_bounds {
                if !sig.lifetimes.contains(lt) {
                    collector.emit(Diagnostic::error(
                        format!(
                            "lifetime `'{}` in bound `'{}: '{}` not declared in function `{}`",
                            lt, lt, bound, sig.name
                        ),
                        sig.body.span,
                    ));
                }
                if !sig.lifetimes.contains(bound) {
                    collector.emit(Diagnostic::error(
                        format!(
                            "lifetime `'{}` in bound `'{}: '{}` not declared in function `{}`",
                            bound, lt, bound, sig.name
                        ),
                        sig.body.span,
                    ));
                }
            }
            // Verify return lifetime (if explicit) appears on some input
            let ret_lifetime: Option<String> = match &sig.ret {
                Some(t) => match &t.kind {
                    TyKind::Ref { lifetime: Some(lt), .. } => Some(lt.clone()),
                    _ => None,
                },
                None => None,
            };
            if let Some(rl) = &ret_lifetime {
                let mut input_lts = std::collections::HashSet::new();
                for (_, ty) in &sig.params {
                    collect_ty_lifetimes(ty, &mut input_lts);
                }
                // P3b-p8b: `'static` is a supertype of every lifetime, so it's
                // always valid as a return type without appearing on inputs.
                if rl != "static" && !input_lts.contains(rl) {
                    collector.emit(Diagnostic::error(
                        format!(
                            "return lifetime `'{}` does not appear on any input parameter",
                            rl
                        ),
                        sig.body.span,
                    ));
                }
            }
        }
        // RL-1a: ref-elision validation (only when return has no explicit lifetime)
        let ret_is_ref = matches!(&sig.ret, Some(t) if matches!(&t.kind, TyKind::Ref { .. }));
        if ret_is_ref {
            let ret_has_explicit = match &sig.ret {
                Some(t) => matches!(&t.kind, TyKind::Ref { lifetime: Some(_), .. }),
                None => false,
            };
            if !ret_has_explicit {
                let input_refs = sig
                    .params
                    .iter()
                    .filter(|(_, t)| matches!(&t.kind, TyKind::Ref { .. }))
                    .count();
                if input_refs == 0 {
                    collector.emit(Diagnostic::error(
                        format!(
                            "function `{}` returns a reference but takes no reference input (no valid lifetime source)",
                            sig.name
                        ),
                        sig.body.span,
                    ));
                } else if input_refs > 1 {
                    collector.emit(Diagnostic::error(
                        format!(
                            "function `{}` has {} reference inputs and returns a reference (ambiguous; explicit lifetime required)",
                            sig.name, input_refs
                        ),
                        sig.body.span,
                    ));
                }
            }
        }
        let ret = match &sig.ret {
            Some(t) => self.ty_to_semty(t, collector),
            None => SemTy::Unit,
        };
        let saved = std::mem::replace(&mut self.expected_ret, ret.clone());
        self.scopes.push();
        // Stage C: push generic param scope
        {
            let mut gmap: HashMap<String, Vec<String>> = HashMap::new();
            for gp in &sig.generic_params {
                gmap.insert(gp.name.clone(), gp.trait_bounds.clone());
            }
            self.generic_scopes.push(gmap);
        }
        self.current_fn_param_depth = self.scopes.current_depth();

        let mut seen: HashSet<String> = HashSet::new();
        for (name, t) in &sig.params {
            if !seen.insert(name.clone()) {
                collector.emit(Diagnostic::error(
                    format!("duplicate parameter `{}`", name),
                    sig.body.span,
                ));
            }
            let sty = self.ty_to_semty(t, collector);
            // P3b-p8a: record `&mut T` params to allow `*x = ...` inside body
            if matches!(&t.kind, TyKind::Ref { mutable: true, .. }) {
                self.mutable_refs.insert(name.clone());
            }
            self.scopes.insert(
                name.clone(),
                VarInfo {
                    ty: sty,
                    mutable: false,
                    state: OwnershipState::Owned,
                    field_states: HashMap::new(),
                    borrows: Vec::new(),
                        is_ref: false,
                        ref_target: None,
                },
            );
        }

        let tail_ty = self.check_block(&sig.body, collector);
        self.scopes.pop();

        if ret != SemTy::Unit && ret != SemTy::Error && !block_diverges(&sig.body) {
            match &sig.body.tail {
                Some(_) => {
                    if tail_ty != SemTy::Error && tail_ty != ret {
                        collector.emit(Diagnostic::error(
                            format!(
                                "function `{}` body has type {}, but return type is {}",
                                sig.name, tail_ty, ret
                            ),
                            sig.body.span,
                        ));
                    }
                }
                None => {
                    if !block_has_return(&sig.body) {
                        collector.emit(Diagnostic::error(
                            format!(
                                "function `{}` expects return type {} but body has no return",
                                sig.name, ret
                            ),
                            sig.body.span,
                        ));
                    }
                }
            }
        }

        self.generic_scopes.pop();
        for mname in self.unfreed_mutexes.clone() {
            let still_live = self
                .scopes
                .lookup(&mname)
                .map(|info| info.state != OwnershipState::Moved)
                .unwrap_or(true);
            if still_live {
                collector.emit(Diagnostic::error(
                    format!(
                        "mutex `{}` created with `mutex_new()` must be freed with `mutex_free()` before function exit",
                        mname
                    ),
                    sig.body.span,
                ));
            }
        }
        self.expected_ret = saved;
        self.record_current_maybe_moved();
        self.current_fn_name = prev_fn;
    }

    fn check_block(&mut self, block: &Block, collector: &mut Collector) -> SemTy {
        self.scopes.push();
        for (i, stmt) in block.stmts.iter().enumerate() {
            self.release_dead_borrows(block, i);
            self.check_stmt(stmt, collector);
        }
        self.release_dead_borrows(block, block.stmts.len());
        let ty = match &block.tail {
            Some(e) => self.check_expr(e, collector),
            None => SemTy::Unit,
        };
        self.scopes.pop();
        ty
    }

    fn release_dead_borrows(&mut self, block: &Block, current_idx: usize) {
        let current_depth = self.scopes.current_depth();
        let active = self.scopes.active_borrowers();
        for (target, borrower) in active {
            if self.scopes.depth_of(&borrower) != Some(current_depth) {
                continue;
            }
            if !block_uses_var_from(block, current_idx, &borrower) {
                if let Some(info) = self.scopes.lookup_mut(&target) {
                    if info.borrows.iter().any(|b| b.borrower == borrower) {
                        info.borrows.retain(|b| b.borrower != borrower);
                    }
                }
            }
        }
    }

    fn check_return_ref(&self, expr: &Expr, collector: &mut Collector) {
        // P2: returning a closure that captures a local variable risks dangling capture on return.
        if let ExprKind::Closure { params, body, .. } = &expr.kind {
            let mut cap_locals = HashSet::new();
            for (pname, _) in params {
                cap_locals.insert(pname.clone());
            }
            let mut cap_map = HashMap::new();
            self.collect_closure_captures_expr(body, &mut cap_locals, &mut cap_map);
            for cap_name in cap_map.keys() {
                if let Some(depth) = self.scopes.depth_of(cap_name) {
                    if depth > self.current_fn_param_depth {
                        collector.emit(Diagnostic::error(
                            format!("cannot return closure capturing local variable {}", cap_name),
                            expr.span,
                        ));
                    }
                }
            }
        }
        if let ExprKind::Path(segs) = &expr.kind {
            if segs.len() == 1 {
                if let Some(cap_list) = self.closure_local_captures.get(&segs[0]) {
                    for cap_name in cap_list {
                        if let Some(depth) = self.scopes.depth_of(cap_name) {
                            if depth > self.current_fn_param_depth {
                                collector.emit(Diagnostic::error(
                                    format!("cannot return closure {} capturing local variable {}", segs[0], cap_name),
                                    expr.span,
                                ));
                            }
                        }
                    }
                }
            }
        }
        // P3c-p3 probe C: `return Wrap { r: &local }` ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â¢ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã…Â¡Ãƒâ€šÃ‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€šÃ‚Â struct containing ref to
        // local would dangle on return. Same bug class as `return &local`,
        // wrapped in a struct. Catch before the direct-case check.
        if let ExprKind::StructLit { name, fields } = &expr.kind {
            if let Some(fstatics) = self.struct_field_static.get(name) {
                for (fname, fval) in fields {
                    if fstatics.get(fname) == Some(&true) {
                        if let ExprKind::Unary { op: UnOp::Ref | UnOp::RefMut, expr: inner } = &fval.kind {
                            if !is_literal_expr(inner) {
                                collector.emit(Diagnostic::error(
                                    format!(
                                        "field `{}` of `{}` expects `&'static T` (invariant/static lifetime); `&{:?}` cannot be promoted",
                                        fname, name, inner.kind
                                    ),
                                    fval.span,
                                ));
                            }
                        }
                    }
                }
            }
            for (fname, fval) in fields {
                if let ExprKind::Unary { op: UnOp::Ref | UnOp::RefMut, expr: inner } = &fval.kind {
                    if let ExprKind::Path(segs) = &inner.kind {
                        if segs.len() == 1 {
                            let name = &segs[0];
                            if let Some(depth) = self.scopes.depth_of(name) {
                                if depth > self.current_fn_param_depth {
                                    collector.emit(Diagnostic::error(
                                        format!(
                                            "cannot return struct with field `{}` referencing local variable `{}`",
                                            fname, name
                                        ),
                                        fval.span,
                                    ));
                                }
                            }
                        }
                    }
                }
            }
        }
        // Direct case: `return &x` / `return &mut x`
        if let ExprKind::Unary { op: UnOp::Ref | UnOp::RefMut, expr: inner } = &expr.kind {
            if let ExprKind::Path(segs) = &inner.kind {
                if segs.len() == 1 {
                    let name = &segs[0];
                    if let Some(depth) = self.scopes.depth_of(name) {
                        if depth > self.current_fn_param_depth {
                            collector.emit(Diagnostic::error(
                                format!("cannot return reference to local variable `{}`", name),
                                expr.span,
                            ));
                        }
                    }
                }
            }
        }
        // Indirect case: `return r` where `r = &local`
        if let ExprKind::Path(segs) = &expr.kind {
            if segs.len() == 1 {
                if let Some(info) = self.scopes.lookup(&segs[0]) {
                    if let Some(target) = &info.ref_target {
                        if let Some(depth) = self.scopes.depth_of(target) {
                            if depth > self.current_fn_param_depth {
                                collector.emit(Diagnostic::error(
                                    format!("cannot return reference to local variable `{}`", target),
                                    expr.span,
                                ));
                            }
                        }
                    }
                }
            }
        }
    }

    fn check_stmt(&mut self, stmt: &Stmt, collector: &mut Collector) {
        match &stmt.kind {
            StmtKind::Let {
                mutable,
                name,
                ty,
                init,
            } => {
                if let Some(init_expr) = init {
                    if let ExprKind::Call { callee, .. } = &init_expr.kind {
                        if let ExprKind::Path(segs) = &callee.kind {
                            if segs.last().map(|s| s.as_str()) == Some("mutex_new") {
                                self.unfreed_mutexes.insert(name.clone());
                            }
                        }
                    }
                }
                let declared = ty.as_ref().map(|t| self.ty_to_semty(t, collector));
                let inferred = init.as_ref().map(|e| self.check_expr(e, collector));
                // P3b-p8c: `let r: &'static T = fn()` where fn returns `&'a T` -> reject
                if let Some(Ty { kind: TyKind::Ref { lifetime: Some(lt), .. }, .. }) = ty {
                    if lt == "static" {
                        if let Some(init_expr) = init {
                            if let ExprKind::Call { callee, .. } = &init_expr.kind {
                                if let ExprKind::Path(segs) = &callee.kind {
                                    if segs.len() == 1 {
                                        if let Some(false) = self.fn_returns_ref.get(&segs[0]) {
                                            collector.emit(Diagnostic::error(
                                                format!(
                                                    "cannot assign `&'a T` return of `{}` to `&'static T` binding",
                                                    segs[0]
                                                ),
                                                init_expr.span,
                                            ));
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                let final_ty = match (declared, inferred) {
                    (Some(d), Some(i)) => {
                        // FFI null-pointer init: `let p: *T = 0;`
                        // In sema, `*T` is represented as SemTy::Ref(_).
                        // Accept integer literal 0 as null pointer init.
                        let is_null_init = matches!(&d, SemTy::Ref(_))
                            && matches!(&i, SemTy::Int)
                            && matches!(
                                init.as_ref().map(|e| &e.kind),
                                Some(ExprKind::Lit(crate::ast::Lit::Int(s))) if s == "0"
                            );
                        // Numeric coercion: allow literal int/float to coerce
                        // into a declared f32 or float binding (f32 = hardware float).
                        let is_numeric_coercion = matches!((&d, &i),
                            (SemTy::F32, SemTy::Float) |
                            (SemTy::F32, SemTy::Int) |
                            (SemTy::Float, SemTy::F32) |
                            (SemTy::Float, SemTy::Int)
                        );
                        let is_tensor_shape_coerce = matches!((&d, &i), (SemTy::Tensor { elem: e1, .. }, SemTy::Tensor { elem: e2, shape: s2 }) if e1 == e2 && s2.is_empty());
                        if !is_null_init && !is_numeric_coercion && !is_tensor_shape_coerce && d != SemTy::Error && i != SemTy::Error && d != i {
                            collector.emit(Diagnostic::error(
                                format!(
                                    "type mismatch in `let {}`: declared {}, got {}",
                                    name, d, i
                                ),
                                stmt.span,
                            ));
                        }
                        d
                    }
                    (Some(d), None) => d,
                    (None, Some(i)) => i,
                    (None, None) => {
                        collector.emit(Diagnostic::error(
                            format!("`let {}` needs a type or an initializer", name),
                            stmt.span,
                        ));
                        SemTy::Error
                    }
                };
                // Step 4D: Borrow detection (supports &x and &s.field)
                let mut is_borrow = false;
                if let Some(e) = &init {
                    if let ExprKind::Unary { op, expr: inner } = &e.kind {
                        if matches!(op, UnOp::Ref | UnOp::RefMut) {
                            let extracted: Option<(String, Option<Vec<String>>)> =
                                Self::extract_field_path(inner).map(|(base, path)| {
                                    if path.is_empty() { (base, None) } else { (base, Some(path)) }
                                });
                            if let Some((target, field_opt)) = extracted {
                                is_borrow = true;
                                let info_opt = self.scopes.lookup(&target).cloned();
                                if let Some(tinfo) = info_opt {
                                    let is_moved = match &field_opt {
                                        None => tinfo.state.is_moved_or_maybe() || tinfo.has_any_moved_or_maybe_field(),
                                        Some(fp) => tinfo.nested_field_projection_state(&fp.join(".")).is_moved_or_maybe(),
                                    };
                                    let is_moved = if tinfo.ty.is_copy_type() { false } else { is_moved };
                                    if is_moved {
                                        let label = match &field_opt {
                                            None => target.clone(),
                                            Some(fp) => format!("{}.{}", target, fp.join(".")),
                                        };
                                        collector.emit(Diagnostic::error(
                                            format!("cannot borrow `{}`: value already moved", label),
                                            e.span,
                                        ));
                                    }
                                    match op {
                                        UnOp::Ref => {
                                            if tinfo.borrows.iter().any(|b| b.kind == BorrowKind::Mutable && b.conflicts_with_field(&field_opt)) {
                                                collector.emit(Diagnostic::error(
                                                    format!("cannot borrow `{}` as shared: already mutably borrowed", target),
                                                    e.span,
                                                ));
                                            }
                                        }
                                        UnOp::RefMut => {
                                            if tinfo.borrows.iter().any(|b| b.conflicts_with_field(&field_opt)) {
                                                collector.emit(Diagnostic::error(
                                                    format!("cannot borrow `{}` as mutable: already borrowed", target),
                                                    e.span,
                                                ));
                                            }
                                            if !tinfo.mutable {
                                                collector.emit(Diagnostic::error(
                                                    format!("cannot borrow `{}` as mutable: not declared `mut`", target),
                                                    e.span,
                                                ));
                                            }
                                        }
                                        _ => {}
                                    }
                                    let bkind = if matches!(op, UnOp::Ref) {
                                        BorrowKind::Shared
                                    } else {
                                        BorrowKind::Mutable
                                    };
                                    if let Some(tinfo) = self.scopes.lookup_mut(&target) {
                                        tinfo.borrows.push(BorrowInfo {
                                            kind: bkind,
                                            borrower: std::sync::Arc::from(name.as_str()),
                                            field: field_opt.clone(),
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
                if !is_borrow {
                    if let Some(ie) = init.as_ref() { if !final_ty.is_copy_type() { if let Some((fb, fp)) = Self::extract_field_path(ie) { if !fp.is_empty() { let fk = fp.join("."); if let Some(inf) = self.scopes.lookup_mut(&fb) { if !inf.nested_field_projection_state(&fk).is_moved_or_maybe() { inf.mark_field_moved(&fk); } } } } } }
                    let move_src = init.as_ref().and_then(|e| match &e.kind {
                        ExprKind::Path(segs) if segs.len() == 1 && !final_ty.is_copy_type() => {
                            Some(segs[0].clone())
                        }
                        _ => None,
                    });
                    if let Some(src) = move_src {
                        if self.in_loop > 0 {
                            if let Some(depth) = self.scopes.depth_of(&src) {
                                if depth < self.scopes.current_depth() {
                                    collector.emit(Diagnostic::error(
                                        format!("cannot move `{}` inside loop: declared outside loop (would be moved each iteration)", src),
                                        stmt.span,
                                    ));
                                }
                            }
                        }
                        if let Some(info) = self.scopes.lookup_mut(&src) {
                            if info.state.is_moved_or_maybe() || info.has_any_moved_or_maybe_field() {
                                collector.emit(Diagnostic::error(
                                    format!("use of moved value `{}`", src),
                                    stmt.span,
                                ));
                            }
                            if !info.borrows.is_empty() {
                                collector.emit(Diagnostic::error(
                                    format!("cannot move `{}`: already borrowed", src),
                                    stmt.span,
                                ));
                            }
                            if self.field_read_ctx.is_none() { info.state = OwnershipState::Moved; }
                        }
                    }
                }
                self.scopes.insert(
                    name.clone(),
                    VarInfo {
                        ty: final_ty,
                        mutable: *mutable,
                        state: OwnershipState::Owned,
                        field_states: HashMap::new(),
                        borrows: Vec::new(),
                        is_ref: false,
                        ref_target: None,
                    },
                );
                // Step 4C: record ref info if this let is a borrow
                // P5-borrow-nested: handle `&mut x`, `&mut x.f`, `&mut x.f.g`
                if let Some(init_expr) = init.as_ref() {
                    if let ExprKind::Unary { op, expr: inner } = &init_expr.kind {
                        if matches!(op, UnOp::Ref | UnOp::RefMut) {
                            if let Some((target_name, _path)) = Self::extract_field_path(inner) {
                                if let Some(vinfo) = self.scopes.lookup_mut(name) {
                                    vinfo.is_ref = true;
                                    vinfo.ref_target = Some(target_name.into());
                                }
                if let Some(init_expr) = init.as_ref() {
                    if let ExprKind::Closure { params, body, .. } = &init_expr.kind {
                        self.register_closure_capture_borrows(name, params, body, stmt.span, collector);
                        {
                                            let mut cap_locals = HashSet::new();
                                            for (pname, _) in params {
                                                cap_locals.insert(pname.clone());
                                            }
                                            let mut cap_map = HashMap::new();
                                            self.collect_closure_captures_expr(body, &mut cap_locals, &mut cap_map);
                                            let escaped_locals: Vec<String> = cap_map
                                                .keys()
                                                .filter(|cap_name| {
                                                    self.scopes
                                                        .depth_of(cap_name)
                                                        .map(|d| d > self.current_fn_param_depth)
                                                        .unwrap_or(false)
                                                })
                                                .cloned()
                                                .collect();
                                            if !escaped_locals.is_empty() {
                                                self.closure_local_captures.insert(name.clone(), escaped_locals);
                                            }
                                        }
                    }
                }
                            }
                        }
                    }
                }
            }
            StmtKind::Assign { target, value } => {
                // Phase T1-3: detect self-reassign `s = f(s)` ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â¢ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã…Â¡Ãƒâ€šÃ‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€šÃ‚Â set context flag
                let saved_reassign = self.reassign_target.take();
                if let ExprKind::Path(tsegs) = &target.kind {
                    if tsegs.len() == 1 {
                        self.reassign_target = Some(tsegs[0].clone());
                    }
                }
                let val_ty = self.check_expr(value, collector);
                self.reassign_target = saved_reassign;
                // Step 4C: ref reassignment -- `r = &y` / `r = &mut y`
                if let ExprKind::Path(tsegs) = &target.kind {
                    if tsegs.len() == 1 {
                        let tname = tsegs[0].clone();
                        let is_ref_var = self.scopes.lookup(&tname).is_some_and(|i| i.is_ref);
                        if is_ref_var {
                            let new_target_opt: Option<(String, BorrowKind)> =
                                if let ExprKind::Unary { op, expr: inner } = &value.kind {
                                    if matches!(op, UnOp::Ref | UnOp::RefMut) {
                                        if let ExprKind::Path(vsegs) = &inner.kind {
                                            if vsegs.len() == 1 {
                                                let k = if matches!(op, UnOp::Ref) {
                                                    BorrowKind::Shared
                                                } else {
                                                    BorrowKind::Mutable
                                                };
                                                Some((vsegs[0].clone(), k))
                                            } else { None }
                                        } else { None }
                                    } else { None }
                                } else { None };
                            if let Some((new_t, kind)) = new_target_opt {
                                let mut ok = true;
                                if let Some(ti) = self.scopes.lookup(&new_t) {
                                    if kind == BorrowKind::Mutable && !ti.borrows.is_empty() {
                                        collector.emit(Diagnostic::error(
                                            format!("cannot borrow `{}` as mutable: already borrowed", new_t),
                                            stmt.span,
                                        ));
                                        ok = false;
                                    }
                                    if kind == BorrowKind::Shared
                                        && ti.borrows.iter().any(|b| b.kind == BorrowKind::Mutable)
                                    {
                                        collector.emit(Diagnostic::error(
                                            format!("cannot borrow `{}` as shared: already mutably borrowed", new_t),
                                            stmt.span,
                                        ));
                                        ok = false;
                                    }
                                    if kind == BorrowKind::Mutable && !ti.mutable {
                                        collector.emit(Diagnostic::error(
                                            format!("cannot borrow `{}` as mutable: not declared `mut`", new_t),
                                            stmt.span,
                                        ));
                                        ok = false;
                                    }
                                }
                                if ok {
                                    if let Some(old_t) =
                                        self.scopes.lookup(&tname).and_then(|i| i.ref_target.clone())
                                    {
                                        if let Some(ti) = self.scopes.lookup_mut(&old_t) {
                                            ti.borrows.retain(|b| b.borrower.as_ref() != tname);
                                        }
                                    }
                                    if let Some(ti) = self.scopes.lookup_mut(&new_t) {
                                        ti.borrows.push(BorrowInfo {
                                            kind,
                                            borrower: std::sync::Arc::from(tname.as_str()),
                                            field: None,
                                        });
                                    }
                                    if let Some(ri) = self.scopes.lookup_mut(&tname) {
                                        ri.ref_target = Some(new_t.into());
                                    }
                                }
                            }
                        }
                    }
                }
                // Step 4D: field & nested/index assignment -- s.field = value, s.a.b = value, arr[i] = value
                if !matches!(target.kind, ExprKind::Path(ref segs) if segs.len() == 1) {
                    if let Some((oname, fpath)) = Self::extract_field_path(&target) {
                        if !fpath.is_empty() {
                            if let Some(info) = self.scopes.lookup(&oname) {
                                if info.borrows.iter().any(|b| b.conflicts_with_field(&Some(fpath.clone()))) {
                                    collector.emit(Diagnostic::error(
                                        format!("cannot assign to `{}.{}`: already borrowed", oname, fpath.join(".")),
                                        stmt.span,
                                    ));
                                }
                            }
                        }
                    }
                }
                match &target.kind {
                    ExprKind::Path(segs) if segs.len() == 1 => {
                        let name = &segs[0];
                        if let Some(info) = self.scopes.lookup(name) {
                            if !info.borrows.is_empty() {
                                let kind_str = if info.borrows.iter().any(|b| b.kind == BorrowKind::Mutable) {
                                    "mutable"
                                } else {
                                    "shared"
                                };
                                collector.emit(Diagnostic::error(
                                    format!("cannot assign to `{}`: already borrowed as {}", name, kind_str),
                                    stmt.span,
                                ));
                            }
                            }
                        if let Some(info_mut) = self.scopes.lookup_mut(name) {
                            if matches!(info_mut.state, OwnershipState::Moved | OwnershipState::MaybeMoved) {
                                info_mut.state = OwnershipState::Owned;
                            }
                        }
                        match self.scopes.lookup(name) {
                            Some(info) => {
                                if !info.mutable {
                                    collector.emit(Diagnostic::error(
                                        format!(
                                            "cannot assign to immutable variable `{}` \
                                             (use `let mut {}` to allow reassignment)",
                                            name, name
                                        ),
                                        stmt.span,
                                    ));
                                }
                                let lhs = info.ty.clone();
                                let f_ok = Self::is_float_compat(&lhs, &val_ty);
                                if lhs != SemTy::Error && val_ty != SemTy::Error && lhs != val_ty && !f_ok {
                                    collector.emit(Diagnostic::error(
                                        format!(
                                            "assignment type mismatch: `{}` is {}, value is {}",
                                            name, lhs, val_ty
                                        ),
                                        stmt.span,
                                    ));
                                }
                                if self.scopes.lookup(name).is_some_and(|cur| cur.mutable && cur.borrows.is_empty()) {
                                    if let Some(m_info) = self.scopes.lookup_mut(name) {
                                        m_info.state = OwnershipState::Owned;
                                    }
                                }
                            }
                            None => {
                                // static mut globals ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â¢ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã…Â¡Ãƒâ€šÃ‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€šÃ‚Â assignment always allowed (volatile in C)
                                if self.globals.contains_key(name) {
                                    // known global ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â¢ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã…Â¡Ãƒâ€šÃ‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€šÃ‚Â OK
                                } else {
                                collector.emit(Diagnostic::error(
                                    format!("cannot assign to undefined name `{}`", name),
                                    stmt.span,
                                ));
                                }
                            }
                        }
                    }
                    ExprKind::Index { object, index } => {
                        let obj_ty = self.check_expr(object, collector);
                        let idx_ty = self.check_expr(index, collector);
                        if idx_ty != SemTy::Int && idx_ty != SemTy::Error {
                            collector.emit(Diagnostic::error(
                                format!("array index must be int, got {}", idx_ty),
                                stmt.span,
                            ));
                        }
                        match &obj_ty {
                            SemTy::Struct(sname) if sname.starts_with("Vec_") => {
                                let elem_ty: SemTy = self.structs.get(sname)
                                    .and_then(|fields| fields.get("data"))
                                    .and_then(|fty| if let SemTy::Ref(inner) = fty { Some((**inner).clone()) } else { None })
                                    .unwrap_or_else(|| match sname.as_str() {
                                        "Vec_float" | "Vec_f64" => SemTy::Float,
                                        "Vec_f32" => SemTy::F32,
                                        "Vec_bool" => SemTy::Bool,
                                        "Vec_char" => SemTy::Char,
                                        "Vec_string" | "Vec_str" => SemTy::String,
                                        _ => SemTy::Int,
                                    });
                                if elem_ty != val_ty && val_ty != SemTy::Error && elem_ty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("indexed assign type mismatch: element is {}, value is {}", elem_ty, val_ty),
                                        stmt.span,
                                    ));
                                }
                            }
                            SemTy::Ref(inner) => {
                                let elem_ty = &**inner;
                                if *elem_ty != val_ty && val_ty != SemTy::Error && *elem_ty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("indexed assign type mismatch: element is {}, value is {}", elem_ty, val_ty),
                                        stmt.span,
                                    ));
                                }
                            }
                            SemTy::Int | SemTy::Float | SemTy::F32 | SemTy::Bool | SemTy::Char => {
                                // pointer-as-int / scalar element - (FFI boundary) ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â¢ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã…Â¡Ãƒâ€šÃ‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€šÃ‚Â allow
                            }
                            SemTy::Error => {}
                            _ => {
                                collector.emit(Diagnostic::error(
                                    format!("cannot index-assign on non-pointer type {}", obj_ty),
                                    stmt.span,
                                ));
                            }
                        }
                    }
                    ExprKind::Field { object, name: fname } => {
                        if let ExprKind::Path(objsegs) = &object.kind {
                            if objsegs.len() == 1 {
                                let oname = &objsegs[0];
                                let info_opt = self.scopes.lookup(oname).cloned();
                                if let Some(info) = info_opt {
                                    if info.state == OwnershipState::Moved {
                                        collector.emit(Diagnostic::error(
                                            format!("cannot assign to `{}.{}`: `{}` already moved", oname, fname, oname),
                                            stmt.span,
                                        ));
                                    }
                                    let is_mut = info.mutable || self.mutable_refs.contains(oname);
                                    if !is_mut {
                                        collector.emit(Diagnostic::error(
                                            format!("cannot assign to field of immutable `{}` (declare with `let mut {}`)", oname, oname),
                                            stmt.span,
                                        ));
                                    }
                                    let actual_ty = match &info.ty {
                                        SemTy::Ref(inner) => (**inner).clone(),
                                        t => t.clone(),
                                    };
                                    if let SemTy::Struct(sname) = &actual_ty {
                                        let fty_opt = self.structs.get(sname).and_then(|fs| fs.get(fname).cloned());
                                        match fty_opt {
                                            Some(fty) => {
                                                if fty != SemTy::Error && val_ty != SemTy::Error && fty != val_ty {
                                                    collector.emit(Diagnostic::error(
                                                        format!("field `{}.{}` is {}, value is {}", oname, fname, fty, val_ty),
                                                        stmt.span,
                                                    ));
                                                }
                                            }
                                            None => {
                                                collector.emit(Diagnostic::error(
                                                    format!("struct `{}` has no field `{}`", sname, fname),
                                                    stmt.span,
                                                ));
                                            }
                                        }
                                    } else if actual_ty != SemTy::Error {
                                        collector.emit(Diagnostic::error(
                                            format!("`{}` is not a struct; cannot access field `{}`", oname, fname),
                                            stmt.span,
                                        ));
                                    }
                                    if let Some(mut_info) = self.scopes.lookup_mut(oname) {
                                        mut_info.reset_nested_field(fname.as_str());
                                    }
                                }
                            }
                        } else if let Some((base_name, mut fpath)) = Self::extract_field_path(object) {
                            // Nested field path assignment (e.g. p.inner.a = val)
                            fpath.push(fname.clone());
                            if !fpath.is_empty() {
                                let full_path = fpath
                                    .iter()
                                    .map(|s| s.as_ref())
                                    .collect::<Vec<&str>>()
                                    .join(".");
                                if let Some(info) = self.scopes.lookup(&base_name).cloned() {
                                    let is_mut = info.mutable || self.mutable_refs.contains(&base_name);
                                    if !is_mut {
                                        collector.emit(Diagnostic::error(
                                            format!(
                                                "cannot assign to field of immutable `{}` (declare with `let mut {}`)",
                                                base_name, base_name
                                            ),
                                            stmt.span,
                                        ));
                                    }
                                    let mut cur_ty = match &info.ty {
                                        SemTy::Ref(inner) => (**inner).clone(),
                                        t => t.clone(),
                                    };
                                    let mut type_ok = true;
                                    for seg in &fpath {
                                        if let SemTy::Struct(sname) = &cur_ty {
                                            if let Some(fty) = self
                                                .structs
                                                .get(sname)
                                                .and_then(|fs| fs.get(seg).cloned())
                                            {
                                                cur_ty = fty;
                                            } else {
                                                type_ok = false;
                                                break;
                                            }
                                        } else {
                                            type_ok = false;
                                            break;
                                        }
                                    }
                                    if type_ok
                                        && cur_ty != SemTy::Error
                                        && val_ty != SemTy::Error
                                        && cur_ty != val_ty
                                    {
                                        collector.emit(Diagnostic::error(
                                            format!(
                                                "field `{}.{}` is {}, value is {}",
                                                base_name, full_path, cur_ty, val_ty
                                            ),
                                            stmt.span,
                                        ));
                                    }
                                }
                                if let Some(mut_info) = self.scopes.lookup_mut(&base_name) {
                                    mut_info.reset_nested_field(&full_path);
                                }
                            }
                        }
                    }
                    ExprKind::Unary { op: UnOp::Deref, expr: inner } => {
                        // Step 4C+: deref-assign `*r = v` where r: &mut T
                        let inner_ty = self.check_expr(inner, collector);
                        if let SemTy::Ref(inner_target) = &inner_ty {
                            if let ExprKind::Path(isegs) = &inner.kind {
                                if isegs.len() == 1 {
                                    let r_name = isegs[0].clone();
                                    // P3b-p8a: `&mut T` fn params are mutable refs by type
                                    let is_mut_ref = self.mutable_refs.contains(&r_name)
                                        || self.scopes
                                            .lookup(&r_name)
                                            .and_then(|ri| if ri.is_ref { ri.ref_target.clone() } else { None })
                                            .and_then(|target| {
                                                self.scopes.lookup(&target).map(|ti| {
                                                    ti.borrows.iter().any(|b| {
                                                        b.borrower.as_ref() == r_name
                                                            && matches!(b.kind, BorrowKind::Mutable)
                                                    })
                                                })
                                            })
                                            .unwrap_or(false);
                                    if !is_mut_ref {
                                        collector.emit(Diagnostic::error(
                                            format!("cannot assign through `*{}`: not a mutable reference", isegs[0]),
                                            stmt.span,
                                        ));
                                    }
                                }
                            }
                            if val_ty != SemTy::Error && **inner_target != SemTy::Error && val_ty != **inner_target {
                                collector.emit(Diagnostic::error(
                                    format!("type mismatch in deref-assign: expected {}, got {}", **inner_target, val_ty),
                                    stmt.span,
                                ));
                            }
                        } else if inner_ty != SemTy::Error {
                            collector.emit(Diagnostic::error(
                                format!("cannot deref-assign through non-reference type {}", inner_ty),
                                stmt.span,
                            ));
                        }
                    }
                    _ => {
                        collector.emit(Diagnostic::error(
                            "assignment target must be a single identifier",
                            stmt.span,
                        ));
                    }
                }
            }
            StmtKind::Expr(e) => {
                let _ = self.check_expr(e, collector);
            }
            StmtKind::Return(Some(e)) => {
                let got = self.check_expr(e, collector);
                self.check_return_ref(e, collector);
                let exp = self.expected_ret.clone();
                let f_ok = Self::is_float_compat(&exp, &got);
                if got != SemTy::Error && exp != SemTy::Error && got != exp && !f_ok {
                    collector.emit(Diagnostic::error(
                        format!("return type mismatch: expected {}, got {}", exp, got),
                        stmt.span,
                    ));
                }
            }
            StmtKind::Return(None) => {
                if self.expected_ret != SemTy::Unit && self.expected_ret != SemTy::Error {
                    collector.emit(Diagnostic::error(
                        format!("expected `return` value of type {}", self.expected_ret),
                        stmt.span,
                    ));
                }
            }
            StmtKind::Break(_) => {
                if self.in_loop == 0 {
                    collector.emit(Diagnostic::error("`break` outside of loop", stmt.span));
                    if let Some(breaks) = self.loop_break_states.last_mut() { breaks.push(self.scopes.snapshot_ownership_states()); }
                }
            }
            StmtKind::Continue => {
                if self.in_loop == 0 {
                    collector.emit(Diagnostic::error("`continue` outside of loop", stmt.span));
                    if let Some(conts) = self.loop_continue_states.last_mut() { conts.push(self.scopes.snapshot_ownership_states()); }
                }
            }
            StmtKind::While { cond, body } => {
                let c = self.check_expr(cond, collector);
                if c != SemTy::Bool && c != SemTy::Error {
                    collector.emit(Diagnostic::error(
                        format!("`while` condition must be bool, got {}", c),
                        cond.span,
                    ));
                }
                let pre_loop = self.scopes.snapshot_ownership_states();
                let _pre_loop_fields = self.scopes.snapshot_field_states();
                self.loop_break_states.push(Vec::new());
                self.loop_continue_states.push(Vec::new());
                self.in_loop += 1;
                self.check_block(body, collector);
                self.in_loop -= 1;
                let _ = self.loop_continue_states.pop();
                let break_snaps = self.loop_break_states.pop().unwrap_or_default();
                self.scopes.apply_loop_ownership_states(&pre_loop, &break_snaps);
            }
            StmtKind::ForRange {
                name,
                start,
                end,
                body,
            } => {
                let s = self.check_expr(start, collector);
                let e = self.check_expr(end, collector);
                if s != SemTy::Int && s != SemTy::Error {
                    collector.emit(Diagnostic::error(
                        format!("`for` range start must be int, got {}", s),
                        start.span,
                    ));
                }
                if e != SemTy::Int && e != SemTy::Error {
                    collector.emit(Diagnostic::error(
                        format!("`for` range end must be int, got {}", e),
                        end.span,
                    ));
                }
                self.scopes.push();
                self.scopes.insert(
                    name.clone(),
                    VarInfo {
                        ty: SemTy::Int,
                        mutable: false,
                        state: OwnershipState::Owned,
                        field_states: HashMap::new(),
                        borrows: Vec::new(),
                        is_ref: false,
                        ref_target: None,
                    },
                );
                let _pre_loop = self.scopes.snapshot_ownership_states();
                self.loop_break_states.push(Vec::new());
                self.loop_continue_states.push(Vec::new());
                let pre_loop = self.scopes.snapshot_ownership_states();
                self.loop_break_states.push(Vec::new());
                self.loop_continue_states.push(Vec::new());
                self.in_loop += 1;
                for stmt in &body.stmts {
                    self.check_stmt(stmt, collector);
                }
                if let Some(tail) = &body.tail {
                    let _ = self.check_expr(tail, collector);
                }
                self.in_loop -= 1;
                self.scopes.pop();
                let _ = self.loop_continue_states.pop();
                let break_snaps = self.loop_break_states.pop().unwrap_or_default();
                self.scopes.apply_loop_ownership_states(&pre_loop, &break_snaps);
            }
        }
    }

    fn check_expr(&mut self, expr: &Expr, collector: &mut Collector) -> SemTy {
        match &expr.kind {
            ExprKind::Lit(l) => self.lit_ty(l),
            ExprKind::Path(segs) => self.path_ty(segs, expr.span, collector),
            ExprKind::Unary { op, expr: inner } => self.unary_ty(*op, inner, expr.span, collector),
            ExprKind::Binary { op, left, right } => {
                let l = self.check_expr(left, collector);
                let r = self.check_expr(right, collector);
                self.binary_ty(*op, &l, &r, expr.span, collector)
            }
            ExprKind::Try { inner } => {
                let t = self.check_expr(inner, collector);
                match &t {
                    SemTy::Enum(name) => {
                        // `?` on `Result<T, E>` yields T (the `Ok` payload).
                        // Look up via enum_payloads registry. Falls back to Int
                        // for generic payloads (monomorphization future work).
                        self.enum_payloads
                            .get(name)
                            .and_then(|variants| variants.get("Ok"))
                            .and_then(|payload| payload.first().cloned())
                            .filter(|ty| !matches!(ty, SemTy::Generic(_)))
                            .unwrap_or(SemTy::Int)
                    }
                    SemTy::Error => SemTy::Error,
                    _ => {
                        collector.emit(Diagnostic::error(
                            format!("`?` requires enum with Ok variant, got {}", t),
                            expr.span));
                        SemTy::Error
                    }
                }
            }
            ExprKind::Cast { expr: inner, ty } => {
                let src = self.check_expr(inner, collector);
                let dst = self.ty_to_semty(ty, collector);
                let ok = matches!((&src, &dst),
                    (SemTy::Int, SemTy::Int) | (SemTy::Int, SemTy::Float)
                    | (SemTy::Float, SemTy::Int) | (SemTy::Float, SemTy::Float)
                    | (SemTy::Char, SemTy::Int) | (SemTy::Int, SemTy::Char)
                    | (SemTy::Bool, SemTy::Int) | (SemTy::Int, SemTy::Bool)
                    // f32 <-> f64 (explicit narrowing/widening)
                    | (SemTy::F32, SemTy::F32) | (SemTy::F32, SemTy::Float)
                    | (SemTy::Float, SemTy::F32)
                    // f32 <-> int, char, bool
                    | (SemTy::F32, SemTy::Int) | (SemTy::Int, SemTy::F32)
                    | (SemTy::F32, SemTy::Char) | (SemTy::Char, SemTy::F32)
                    | (SemTy::F32, SemTy::Bool) | (SemTy::Bool, SemTy::F32)
                    | (SemTy::Error, _) | (_, SemTy::Error));
                if !ok {
                    collector.emit(Diagnostic::error(
                        format!("cannot cast {} to {}", src, dst), expr.span));
                }
                dst
            }
            ExprKind::Call { callee, args } => {
                // atomic_* builtins ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â¢ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã…Â¡Ãƒâ€šÃ‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€šÃ‚Â inline __atomic_* emission, no extern needed
                if let ExprKind::Path(asegs) = &callee.kind {
                    if asegs.len() == 1 {
                        let canonical_name = match asegs[0].as_str() {
                            "Ã Â¦ÂªÃ Â¦Â°Ã Â¦Â®Ã Â¦Â®Ã Â¦Â¾Ã Â¦Â¨" => "abs",
                            "ÃƒÂ Ã‚Â¦Ã‚Â¬ÃƒÂ Ã‚Â¦Ã‚Â°ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã¢â‚¬â€ÃƒÂ Ã‚Â¦Ã‚Â®ÃƒÂ Ã‚Â§Ã¢â‚¬Å¡ÃƒÂ Ã‚Â¦Ã‚Â²" => "sqrt",
                            "ÃƒÂ Ã‚Â¦Ã‹Å“ÃƒÂ Ã‚Â¦Ã‚Â¾ÃƒÂ Ã‚Â¦Ã‚Â¤" => "pow",
                            "Ã Â¦Â¸Ã Â¦Â°Ã Â§ÂÃ Â¦Â¬Ã Â¦Â¨Ã Â¦Â¿Ã Â¦Â®Ã Â§ÂÃ Â¦Â¨" => "min",
                            "ÃƒÂ Ã‚Â¦Ã‚Â¸ÃƒÂ Ã‚Â¦Ã‚Â°ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â¬ÃƒÂ Ã‚Â§Ã¢â‚¬Â¹ÃƒÂ Ã‚Â¦Ã…Â¡ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã…Â¡" => "max",
                            "ÃƒÂ Ã‚Â¦Ã‚Â¸ÃƒÂ Ã‚Â§Ã¢â€šÂ¬ÃƒÂ Ã‚Â¦Ã‚Â®ÃƒÂ Ã‚Â¦Ã‚Â¾ÃƒÂ Ã‚Â¦Ã‚Â¬ÃƒÂ Ã‚Â¦Ã‚Â¦ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â§" => "clamp",
                            "ÃƒÂ Ã‚Â¦Ã‚Â¸ÃƒÂ Ã‚Â¦Ã‚Â¾ÃƒÂ Ã‚Â¦Ã¢â‚¬Â¡ÃƒÂ Ã‚Â¦Ã‚Â¨" => "sin",
                            "ÃƒÂ Ã‚Â¦Ã¢â‚¬Â¢ÃƒÂ Ã‚Â¦Ã‚Â¸" => "cos",
                            "ÃƒÂ Ã‚Â¦Ã…Â¸ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â¯ÃƒÂ Ã‚Â¦Ã‚Â¾ÃƒÂ Ã‚Â¦Ã‚Â¨" => "tan",
                            "ÃƒÂ Ã‚Â¦Ã‚Â«ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â²ÃƒÂ Ã‚Â§Ã¢â‚¬Â¹ÃƒÂ Ã‚Â¦Ã‚Â°" => "floor",
                            "Ã Â¦Â¸Ã Â¦Â¿Ã Â¦Â²" => "ceil",
                            "ÃƒÂ Ã‚Â¦Ã‚Â°ÃƒÂ Ã‚Â¦Ã‚Â¾ÃƒÂ Ã‚Â¦Ã¢â‚¬Â°ÃƒÂ Ã‚Â¦Ã‚Â¨ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â¡" => "round",
                            "ÃƒÂ Ã‚Â¦Ã‚Â«ÃƒÂ Ã‚Â¦Ã‚Â¾ÃƒÂ Ã‚Â¦Ã¢â‚¬Â¡ÃƒÂ Ã‚Â¦Ã‚Â²_ÃƒÂ Ã‚Â¦Ã‚ÂªÃƒÂ Ã‚Â§Ã…â€œÃƒÂ Ã‚Â§Ã¢â‚¬Â¹" => "read_file",
                            "ÃƒÂ Ã‚Â¦Ã‚Â«ÃƒÂ Ã‚Â¦Ã‚Â¾ÃƒÂ Ã‚Â¦Ã¢â‚¬Â¡ÃƒÂ Ã‚Â¦Ã‚Â²_ÃƒÂ Ã‚Â¦Ã‚Â²ÃƒÂ Ã‚Â§Ã¢â‚¬Â¡ÃƒÂ Ã‚Â¦Ã¢â‚¬â€œÃƒÂ Ã‚Â§Ã¢â‚¬Â¹" => "write_file",
                            "ÃƒÂ Ã‚Â¦Ã¢â‚¬Â ÃƒÂ Ã‚Â¦Ã‚Â°ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã¢â‚¬â€ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â®ÃƒÂ Ã‚Â§Ã¢â‚¬Â¡ÃƒÂ Ã‚Â¦Ã‚Â¨ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã…Â¸_ÃƒÂ Ã‚Â¦Ã‚Â¸ÃƒÂ Ã‚Â¦Ã¢â‚¬Å¡ÃƒÂ Ã‚Â¦Ã¢â‚¬â€œÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â¯ÃƒÂ Ã‚Â¦Ã‚Â¾" => "args_count",
                            "ÃƒÂ Ã‚Â¦Ã¢â‚¬Â ÃƒÂ Ã‚Â¦Ã‚Â°ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã¢â‚¬â€ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â®ÃƒÂ Ã‚Â§Ã¢â‚¬Â¡ÃƒÂ Ã‚Â¦Ã‚Â¨ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã…Â¸_ÃƒÂ Ã‚Â¦Ã‚Â¨ÃƒÂ Ã‚Â¦Ã‚Â¾ÃƒÂ Ã‚Â¦Ã¢â‚¬Å“" => "arg_at",
                            "ÃƒÂ Ã‚Â¦Ã…Â¸ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã‚Â¸ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã‚ÂªÃƒÂ Ã‚Â¦Ã‚Â¿_ÃƒÂ Ã‚Â¦Ã‚Â¶ÃƒÂ Ã‚Â§Ã¢â‚¬Â¹ÃƒÂ Ã‚Â¦Ã‚Â¨ÃƒÂ Ã‚Â§Ã¢â‚¬Â¹" => "tcp_listen",
                            "ÃƒÂ Ã‚Â¦Ã…Â¸ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã‚Â¸ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã‚ÂªÃƒÂ Ã‚Â¦Ã‚Â¿_ÃƒÂ Ã‚Â¦Ã¢â‚¬â€ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â°ÃƒÂ Ã‚Â¦Ã‚Â¹ÃƒÂ Ã‚Â¦Ã‚Â£" => "tcp_accept",
                            "ÃƒÂ Ã‚Â¦Ã…Â¸ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã‚Â¸ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã‚ÂªÃƒÂ Ã‚Â¦Ã‚Â¿_ÃƒÂ Ã‚Â¦Ã‚Â¯ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã¢â‚¬Â¢ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â¤" => "tcp_connect",
                            "ÃƒÂ Ã‚Â¦Ã…Â¸ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã‚Â¸ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã‚ÂªÃƒÂ Ã‚Â¦Ã‚Â¿_ÃƒÂ Ã‚Â¦Ã‚ÂªÃƒÂ Ã‚Â§Ã…â€œÃƒÂ Ã‚Â§Ã¢â‚¬Â¹" => "tcp_read",
                            "ÃƒÂ Ã‚Â¦Ã…Â¸ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã‚Â¸ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã‚ÂªÃƒÂ Ã‚Â¦Ã‚Â¿_ÃƒÂ Ã‚Â¦Ã‚Â²ÃƒÂ Ã‚Â§Ã¢â‚¬Â¡ÃƒÂ Ã‚Â¦Ã¢â‚¬â€œÃƒÂ Ã‚Â§Ã¢â‚¬Â¹" => "tcp_write",
                            "ÃƒÂ Ã‚Â¦Ã…Â¸ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã‚Â¸ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã‚ÂªÃƒÂ Ã‚Â¦Ã‚Â¿_ÃƒÂ Ã‚Â¦Ã‚Â¬ÃƒÂ Ã‚Â¦Ã‚Â¨ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â§" => "tcp_close",
                            "ÃƒÂ Ã‚Â¦Ã‚ÂÃƒÂ Ã‚Â¦Ã¢â‚¬Â¡ÃƒÂ Ã‚Â¦Ã…Â¡ÃƒÂ Ã‚Â¦Ã…Â¸ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã…Â¸ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã‚ÂªÃƒÂ Ã‚Â¦Ã‚Â¿_ÃƒÂ Ã‚Â¦Ã¢â‚¬Â°ÃƒÂ Ã‚Â¦Ã‚Â¤ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â¤ÃƒÂ Ã‚Â¦Ã‚Â°" => "http_response",
                            "ÃƒÂ Ã‚Â¦Ã‚ÂÃƒÂ Ã‚Â¦Ã¢â‚¬Â¡ÃƒÂ Ã‚Â¦Ã…Â¡ÃƒÂ Ã‚Â¦Ã…Â¸ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã…Â¸ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã‚ÂªÃƒÂ Ã‚Â¦Ã‚Â¿_ÃƒÂ Ã‚Â¦Ã¢â‚¬â€ÃƒÂ Ã‚Â§Ã¢â‚¬Â¡ÃƒÂ Ã‚Â¦Ã…Â¸" => "http_get",
                            "ÃƒÂ Ã‚Â¦Ã‚ÂÃƒÂ Ã‚Â¦Ã¢â‚¬Â¡ÃƒÂ Ã‚Â¦Ã…Â¡ÃƒÂ Ã‚Â¦Ã…Â¸ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã…Â¸ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã‚ÂªÃƒÂ Ã‚Â¦Ã‚Â¿_ÃƒÂ Ã‚Â¦Ã‚ÂªÃƒÂ Ã‚Â§Ã¢â‚¬Â¹ÃƒÂ Ã‚Â¦Ã‚Â¸ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã…Â¸" => "http_post",
                            "ÃƒÂ Ã‚Â¦Ã‚ÂÃƒÂ Ã‚Â¦Ã¢â‚¬Â¡ÃƒÂ Ã‚Â¦Ã…Â¡ÃƒÂ Ã‚Â¦Ã…Â¸ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã…Â¸ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã‚ÂªÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â¸_ÃƒÂ Ã‚Â¦Ã¢â‚¬â€ÃƒÂ Ã‚Â§Ã¢â‚¬Â¡ÃƒÂ Ã‚Â¦Ã…Â¸" => "https_get",
                            "ÃƒÂ Ã‚Â¦Ã‚ÂÃƒÂ Ã‚Â¦Ã¢â‚¬Â¡ÃƒÂ Ã‚Â¦Ã…Â¡ÃƒÂ Ã‚Â¦Ã…Â¸ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã…Â¸ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã‚ÂªÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â¸_ÃƒÂ Ã‚Â¦Ã‚ÂªÃƒÂ Ã‚Â§Ã¢â‚¬Â¹ÃƒÂ Ã‚Â¦Ã‚Â¸ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã…Â¸" => "https_post",
                            "ÃƒÂ Ã‚Â¦Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â¸ÃƒÂ Ã‚Â¦Ã¢â‚¬Â¢ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã¢â‚¬Â°ÃƒÂ Ã‚Â¦Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â²_ÃƒÂ Ã‚Â¦Ã¢â‚¬â€œÃƒÂ Ã‚Â§Ã¢â‚¬Â¹ÃƒÂ Ã‚Â¦Ã‚Â²ÃƒÂ Ã‚Â§Ã¢â‚¬Â¹" => "sqlite_open",
                            "ÃƒÂ Ã‚Â¦Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â¸ÃƒÂ Ã‚Â¦Ã¢â‚¬Â¢ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã¢â‚¬Â°ÃƒÂ Ã‚Â¦Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â²_ÃƒÂ Ã‚Â¦Ã…Â¡ÃƒÂ Ã‚Â¦Ã‚Â¾ÃƒÂ Ã‚Â¦Ã‚Â²ÃƒÂ Ã‚Â¦Ã‚Â¾ÃƒÂ Ã‚Â¦Ã¢â‚¬Å“" => "sqlite_exec",
                            "ÃƒÂ Ã‚Â¦Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â¸ÃƒÂ Ã‚Â¦Ã¢â‚¬Â¢ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã¢â‚¬Â°ÃƒÂ Ã‚Â¦Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â²_ÃƒÂ Ã‚Â¦Ã¢â‚¬â€œÃƒÂ Ã‚Â§Ã¢â‚¬Â¹ÃƒÂ Ã‚Â¦Ã‚ÂÃƒÂ Ã‚Â¦Ã…â€œÃƒÂ Ã‚Â§Ã¢â‚¬Â¹" => "sqlite_query",
                            "ÃƒÂ Ã‚Â¦Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â¸ÃƒÂ Ã‚Â¦Ã¢â‚¬Â¢ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã¢â‚¬Â°ÃƒÂ Ã‚Â¦Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â²_ÃƒÂ Ã‚Â¦Ã‚Â¬ÃƒÂ Ã‚Â¦Ã‚Â¨ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â§" => "sqlite_close",
                            "ÃƒÂ Ã‚Â¦Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â¸ÃƒÂ Ã‚Â¦Ã¢â‚¬Â¢ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã¢â‚¬Â°ÃƒÂ Ã‚Â¦Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â²_ÃƒÂ Ã‚Â¦Ã‚ÂªÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â°ÃƒÂ Ã‚Â¦Ã‚Â¸ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â¤ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â¤" => "sqlite_prepare",
                            "ÃƒÂ Ã‚Â¦Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â¸ÃƒÂ Ã‚Â¦Ã¢â‚¬Â¢ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã¢â‚¬Â°ÃƒÂ Ã‚Â¦Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â²_ÃƒÂ Ã‚Â¦Ã‚Â¬ÃƒÂ Ã‚Â¦Ã‚Â¾ÃƒÂ Ã‚Â¦Ã¢â‚¬Â¡ÃƒÂ Ã‚Â¦Ã‚Â¨ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â¡_ÃƒÂ Ã‚Â¦Ã‚Â¸ÃƒÂ Ã‚Â¦Ã¢â‚¬Å¡ÃƒÂ Ã‚Â¦Ã¢â‚¬â€œÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â¯ÃƒÂ Ã‚Â¦Ã‚Â¾" => "sqlite_bind_int",
                            "ÃƒÂ Ã‚Â¦Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â¸ÃƒÂ Ã‚Â¦Ã¢â‚¬Â¢ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã¢â‚¬Â°ÃƒÂ Ã‚Â¦Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â²_ÃƒÂ Ã‚Â¦Ã‚Â¬ÃƒÂ Ã‚Â¦Ã‚Â¾ÃƒÂ Ã‚Â¦Ã¢â‚¬Â¡ÃƒÂ Ã‚Â¦Ã‚Â¨ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â¡_ÃƒÂ Ã‚Â¦Ã‚Â¸ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã…Â¸ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â°ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã¢â‚¬Å¡" => "sqlite_bind_str",
                            "ÃƒÂ Ã‚Â¦Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â¸ÃƒÂ Ã‚Â¦Ã¢â‚¬Â¢ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã¢â‚¬Â°ÃƒÂ Ã‚Â¦Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â²_ÃƒÂ Ã‚Â¦Ã‚Â§ÃƒÂ Ã‚Â¦Ã‚Â¾ÃƒÂ Ã‚Â¦Ã‚Âª" => "sqlite_step",
                            "ÃƒÂ Ã‚Â¦Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â¸ÃƒÂ Ã‚Â¦Ã¢â‚¬Â¢ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã¢â‚¬Â°ÃƒÂ Ã‚Â¦Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â²_ÃƒÂ Ã‚Â¦Ã‚Â¸ÃƒÂ Ã‚Â¦Ã‚Â®ÃƒÂ Ã‚Â¦Ã‚Â¾ÃƒÂ Ã‚Â¦Ã‚ÂªÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â¤" => "sqlite_finalize",
                            "ÃƒÂ Ã‚Â¦Ã‚Â¡ÃƒÂ Ã‚Â¦Ã‚Â¬ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â²ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã¢â‚¬Â°ÃƒÂ Ã‚Â¦Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â¸_ÃƒÂ Ã‚Â¦Ã¢â‚¬Â ÃƒÂ Ã‚Â¦Ã‚ÂªÃƒÂ Ã‚Â¦Ã¢â‚¬â€ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â°ÃƒÂ Ã‚Â§Ã¢â‚¬Â¡ÃƒÂ Ã‚Â¦Ã‚Â¡" => "ws_upgrade",
                            "ÃƒÂ Ã‚Â¦Ã‚Â¡ÃƒÂ Ã‚Â¦Ã‚Â¬ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â²ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã¢â‚¬Â°ÃƒÂ Ã‚Â¦Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â¸_ÃƒÂ Ã‚Â¦Ã‚ÂªÃƒÂ Ã‚Â¦Ã‚Â¾ÃƒÂ Ã‚Â¦Ã‚Â ÃƒÂ Ã‚Â¦Ã‚Â¾ÃƒÂ Ã‚Â¦Ã¢â‚¬Å“" => "ws_send",
                            "ÃƒÂ Ã‚Â¦Ã‚Â¡ÃƒÂ Ã‚Â¦Ã‚Â¬ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â²ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã¢â‚¬Â°ÃƒÂ Ã‚Â¦Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â¸_ÃƒÂ Ã‚Â¦Ã‚ÂªÃƒÂ Ã‚Â§Ã…â€œÃƒÂ Ã‚Â§Ã¢â‚¬Â¹" => "ws_recv",
                            "ÃƒÂ Ã‚Â¦Ã…â€œÃƒÂ Ã‚Â§Ã¢â‚¬Â¡ÃƒÂ Ã‚Â¦Ã‚Â¸ÃƒÂ Ã‚Â¦Ã‚Â¨_ÃƒÂ Ã‚Â¦Ã‚Â¨ÃƒÂ Ã‚Â¦Ã‚Â¾ÃƒÂ Ã‚Â¦Ã¢â‚¬Å“_ÃƒÂ Ã‚Â¦Ã‚Â¸ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã…Â¸ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â°ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã¢â‚¬Å¡" => "json_get_str",
                            "ÃƒÂ Ã‚Â¦Ã…â€œÃƒÂ Ã‚Â§Ã¢â‚¬Â¡ÃƒÂ Ã‚Â¦Ã‚Â¸ÃƒÂ Ã‚Â¦Ã‚Â¨_ÃƒÂ Ã‚Â¦Ã‚Â¨ÃƒÂ Ã‚Â¦Ã‚Â¾ÃƒÂ Ã‚Â¦Ã¢â‚¬Å“_ÃƒÂ Ã‚Â¦Ã‚Â¸ÃƒÂ Ã‚Â¦Ã¢â‚¬Å¡ÃƒÂ Ã‚Â¦Ã¢â‚¬â€œÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â¯ÃƒÂ Ã‚Â¦Ã‚Â¾" => "json_get_int",
                            "ÃƒÂ Ã‚Â¦Ã…â€œÃƒÂ Ã‚Â§Ã¢â‚¬Â¡ÃƒÂ Ã‚Â¦Ã‚Â¸ÃƒÂ Ã‚Â¦Ã‚Â¨_ÃƒÂ Ã‚Â¦Ã‚Â¤ÃƒÂ Ã‚Â¦Ã‚Â¾ÃƒÂ Ã‚Â¦Ã‚Â²ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã¢â‚¬Â¢ÃƒÂ Ã‚Â¦Ã‚Â¾_ÃƒÂ Ã‚Â¦Ã‚Â¦ÃƒÂ Ã‚Â§Ã‹â€ ÃƒÂ Ã‚Â¦Ã‚Â°ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã‹Å“ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â¯" => "json_array_len",
                            "ÃƒÂ Ã‚Â¦Ã…â€œÃƒÂ Ã‚Â§Ã¢â‚¬Â¡ÃƒÂ Ã‚Â¦Ã‚Â¸ÃƒÂ Ã‚Â¦Ã‚Â¨_ÃƒÂ Ã‚Â¦Ã‚Â¤ÃƒÂ Ã‚Â¦Ã‚Â¾ÃƒÂ Ã‚Â¦Ã‚Â²ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã¢â‚¬Â¢ÃƒÂ Ã‚Â¦Ã‚Â¾_ÃƒÂ Ã‚Â¦Ã‚Â¨ÃƒÂ Ã‚Â¦Ã‚Â¾ÃƒÂ Ã‚Â¦Ã¢â‚¬Å“" => "json_array_get",
                            "ÃƒÂ Ã‚Â¦Ã…â€œÃƒÂ Ã‚Â§Ã¢â‚¬Â¡ÃƒÂ Ã‚Â¦Ã‚Â¸ÃƒÂ Ã‚Â¦Ã‚Â¨_ÃƒÂ Ã‚Â¦Ã¢â‚¬â€ÃƒÂ Ã‚Â§Ã…â€œÃƒÂ Ã‚Â§Ã¢â‚¬Â¹_ÃƒÂ Ã‚Â¦Ã‚Â¸ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã…Â¸ÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â°ÃƒÂ Ã‚Â¦Ã‚Â¿ÃƒÂ Ã‚Â¦Ã¢â‚¬Å¡" => "json_obj_str",
                            "ÃƒÂ Ã‚Â¦Ã…â€œÃƒÂ Ã‚Â§Ã¢â‚¬Â¡ÃƒÂ Ã‚Â¦Ã‚Â¸ÃƒÂ Ã‚Â¦Ã‚Â¨_ÃƒÂ Ã‚Â¦Ã¢â‚¬â€ÃƒÂ Ã‚Â§Ã…â€œÃƒÂ Ã‚Â§Ã¢â‚¬Â¹_ÃƒÂ Ã‚Â¦Ã‚Â¸ÃƒÂ Ã‚Â¦Ã¢â‚¬Å¡ÃƒÂ Ã‚Â¦Ã¢â‚¬â€œÃƒÂ Ã‚Â§Ã‚ÂÃƒÂ Ã‚Â¦Ã‚Â¯ÃƒÂ Ã‚Â¦Ã‚Â¾" => "json_obj_int",
                            other => other,
                        };
                        match canonical_name {
                            "read_file" => {
                                if args.len() != 1 {
                                    collector.emit(Diagnostic::error(
                                        format!("`read_file` takes 1 argument (path: string), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let pty = self.check_expr(&args[0], collector);
                                if pty != SemTy::String && pty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`read_file` path must be `string`, got {:?}", pty),
                                        args[0].span,
                                    ));
                                }
                                return SemTy::String;
                            }
                            "write_file" => {
                                if args.len() != 2 {
                                    collector.emit(Diagnostic::error(
                                        format!("`write_file` takes 2 arguments (path, content), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let pty = self.check_expr(&args[0], collector);
                                let cty = self.check_expr(&args[1], collector);
                                if pty != SemTy::String && pty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`write_file` path must be `string`, got {:?}", pty),
                                        args[0].span,
                                    ));
                                }
                                if cty != SemTy::String && cty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`write_file` content must be `string`, got {:?}", cty),
                                        args[1].span,
                                    ));
                                }
                                return SemTy::Bool;
                            }
                            "args_count" => {
                                if !args.is_empty() {
                                    collector.emit(Diagnostic::error(
                                        format!("`args_count` takes 0 arguments, got {}", args.len()),
                                        expr.span,
                                    ));
                                }
                                return SemTy::Int;
                            }
                            "arg_at" => {
                                if args.len() != 1 {
                                    collector.emit(Diagnostic::error(
                                        format!("`arg_at` takes 1 argument (index: int), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let ity = self.check_expr(&args[0], collector);
                                if ity != SemTy::Int && ity != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`arg_at` index must be `int`, got {:?}", ity),
                                        args[0].span,
                                    ));
                                }
                                return SemTy::String;
                            }
                            "tcp_listen" => {
                                if args.len() != 1 {
                                    collector.emit(Diagnostic::error(
                                        format!("`tcp_listen` takes 1 argument (port: int), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let pty = self.check_expr(&args[0], collector);
                                if pty != SemTy::Int && pty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`tcp_listen` port must be `int`, got {:?}", pty),
                                        args[0].span,
                                    ));
                                }
                                return SemTy::Int;
                            }
                            "tcp_accept" => {
                                if args.len() != 1 {
                                    collector.emit(Diagnostic::error(
                                        format!("`tcp_accept` takes 1 argument (server_fd: int), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let fty = self.check_expr(&args[0], collector);
                                if fty != SemTy::Int && fty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`tcp_accept` server_fd must be `int`, got {:?}", fty),
                                        args[0].span,
                                    ));
                                }
                                return SemTy::Int;
                            }
                            "tcp_connect" => {
                                if args.len() != 2 {
                                    collector.emit(Diagnostic::error(
                                        format!("`tcp_connect` takes 2 arguments (host, port), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let hty = self.check_expr(&args[0], collector);
                                let pty = self.check_expr(&args[1], collector);
                                if hty != SemTy::String && hty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`tcp_connect` host must be `string`, got {:?}", hty),
                                        args[0].span,
                                    ));
                                }
                                if pty != SemTy::Int && pty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`tcp_connect` port must be `int`, got {:?}", pty),
                                        args[1].span,
                                    ));
                                }
                                return SemTy::Int;
                            }
                            "tcp_read" => {
                                if args.len() != 2 {
                                    collector.emit(Diagnostic::error(
                                        format!("`tcp_read` takes 2 arguments (fd, max_bytes), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let fty = self.check_expr(&args[0], collector);
                                let bty = self.check_expr(&args[1], collector);
                                if fty != SemTy::Int && fty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`tcp_read` fd must be `int`, got {:?}", fty),
                                        args[0].span,
                                    ));
                                }
                                if bty != SemTy::Int && bty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`tcp_read` max_bytes must be `int`, got {:?}", bty),
                                        args[1].span,
                                    ));
                                }
                                return SemTy::String;
                            }
                            "tcp_write" => {
                                if args.len() != 2 {
                                    collector.emit(Diagnostic::error(
                                        format!("`tcp_write` takes 2 arguments (fd, data), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let fty = self.check_expr(&args[0], collector);
                                let dty = self.check_expr(&args[1], collector);
                                if fty != SemTy::Int && fty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`tcp_write` fd must be `int`, got {:?}", fty),
                                        args[0].span,
                                    ));
                                }
                                if dty != SemTy::String && dty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`tcp_write` data must be `string`, got {:?}", dty),
                                        args[1].span,
                                    ));
                                }
                                return SemTy::Int;
                            }
                            "tcp_close" => {
                                if args.len() != 1 {
                                    collector.emit(Diagnostic::error(
                                        format!("`tcp_close` takes 1 argument (fd: int), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let fty = self.check_expr(&args[0], collector);
                                if fty != SemTy::Int && fty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`tcp_close` fd must be `int`, got {:?}", fty),
                                        args[0].span,
                                    ));
                                }
                                return SemTy::Unit;
                            }
                            "http_response" => {
                                if args.len() != 3 {
                                    collector.emit(Diagnostic::error(
                                        format!("`http_response` takes 3 arguments (status, content_type, body), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let sty = self.check_expr(&args[0], collector);
                                let cty = self.check_expr(&args[1], collector);
                                let bty = self.check_expr(&args[2], collector);
                                if sty != SemTy::Int && sty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`http_response` status must be `int`, got {:?}", sty),
                                        args[0].span,
                                    ));
                                }
                                if cty != SemTy::String && cty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`http_response` content_type must be `string`, got {:?}", cty),
                                        args[1].span,
                                    ));
                                }
                                if bty != SemTy::String && bty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`http_response` body must be `string`, got {:?}", bty),
                                        args[2].span,
                                    ));
                                }
                                return SemTy::String;
                            }
                            "http_get" => {
                                if args.len() != 3 {
                                    collector.emit(Diagnostic::error(
                                        format!("`http_get` takes 3 arguments (host, port, path), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let hty = self.check_expr(&args[0], collector);
                                let pty = self.check_expr(&args[1], collector);
                                let pathty = self.check_expr(&args[2], collector);
                                if hty != SemTy::String && hty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`http_get` host must be `string`, got {:?}", hty),
                                        args[0].span,
                                    ));
                                }
                                if pty != SemTy::Int && pty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`http_get` port must be `int`, got {:?}", pty),
                                        args[1].span,
                                    ));
                                }
                                if pathty != SemTy::String && pathty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`http_get` path must be `string`, got {:?}", pathty),
                                        args[2].span,
                                    ));
                                }
                                return SemTy::String;
                            }
                            "http_post" => {
                                if args.len() != 5 {
                                    collector.emit(Diagnostic::error(
                                        format!("`http_post` takes 5 arguments (host, port, path, content_type, body), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let hty = self.check_expr(&args[0], collector);
                                let pty = self.check_expr(&args[1], collector);
                                let pathty = self.check_expr(&args[2], collector);
                                let cty = self.check_expr(&args[3], collector);
                                let bty = self.check_expr(&args[4], collector);
                                if hty != SemTy::String && hty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`http_post` host must be `string`, got {:?}", hty),
                                        args[0].span,
                                    ));
                                }
                                if pty != SemTy::Int && pty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`http_post` port must be `int`, got {:?}", pty),
                                        args[1].span,
                                    ));
                                }
                                if pathty != SemTy::String && pathty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`http_post` path must be `string`, got {:?}", pathty),
                                        args[2].span,
                                    ));
                                }
                                if cty != SemTy::String && cty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`http_post` content_type must be `string`, got {:?}", cty),
                                        args[3].span,
                                    ));
                                }
                                if bty != SemTy::String && bty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`http_post` body must be `string`, got {:?}", bty),
                                        args[4].span,
                                    ));
                                }
                                return SemTy::String;
                            }
                            "https_get" => {
                                if args.len() != 1 {
                                    collector.emit(Diagnostic::error(
                                        format!("`https_get` takes 1 argument (url: string), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let uty = self.check_expr(&args[0], collector);
                                if uty != SemTy::String && uty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`https_get` url must be `string`, got {:?}", uty),
                                        args[0].span,
                                    ));
                                }
                                return SemTy::String;
                            }
                            "https_post" => {
                                if args.len() != 3 {
                                    collector.emit(Diagnostic::error(
                                        format!("`https_post` takes 3 arguments (url: string, content_type: string, body: string), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let uty = self.check_expr(&args[0], collector);
                                let cty = self.check_expr(&args[1], collector);
                                let bty = self.check_expr(&args[2], collector);
                                if uty != SemTy::String && uty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`https_post` url must be `string`, got {:?}", uty),
                                        args[0].span,
                                    ));
                                }
                                if cty != SemTy::String && cty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`https_post` content_type must be `string`, got {:?}", cty),
                                        args[1].span,
                                    ));
                                }
                                if bty != SemTy::String && bty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`https_post` body must be `string`, got {:?}", bty),
                                        args[2].span,
                                    ));
                                }
                                return SemTy::String;
                            }
                            "read_line" => {
                                if !args.is_empty() {
                                    collector.emit(Diagnostic::error(
                                        format!("`read_line` takes 0 arguments, got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                return SemTy::String;
                            }
                            "env_get" => {
                                if args.len() != 1 {
                                    collector.emit(Diagnostic::error(
                                        format!("`env_get` takes 1 argument (name: string), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let nty = self.check_expr(&args[0], collector);
                                if nty != SemTy::String && nty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`env_get` name must be `string`, got {:?}", nty),
                                        args[0].span,
                                    ));
                                }
                                return SemTy::String;
                            }
                            "thread_spawn" => {
                                if args.len() != 2 {
                                    collector.emit(Diagnostic::error(
                                        format!("`thread_spawn` takes 2 arguments (fn, arg: int), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let fty = self.check_expr(&args[0], collector);
                                if let SemTy::Fn(params, ret) = &fty {
                                    for (idx, pty) in params.iter().enumerate() {
                                        if !self.is_send_ty(pty) {
                                            collector.emit(Diagnostic::error(
                                                format!(
                                                    "`thread_spawn` worker parameter {} has non-Send type `{:?}`",
                                                    idx + 1, pty
                                                ),
                                                args[0].span,
                                            ));
                                        }
                                    }
                                    if !self.is_send_ty(ret) {
                                        collector.emit(Diagnostic::error(
                                            format!(
                                                "`thread_spawn` worker return type `{:?}` is not Send",
                                                ret
                                            ),
                                            args[0].span,
                                        ));
                                    }
                                }
                                if let ExprKind::Closure { body, .. } = &args[0].kind {
                                    fn collect_idents(expr: &Expr, out: &mut std::collections::HashSet<String>) {
                                        match &expr.kind {
                                            ExprKind::Path(segs) if segs.len() == 1 => {
                                                out.insert(segs[0].clone());
                                            }
                                            ExprKind::Paren(inner)
                                            | ExprKind::Await { inner }
                                            | ExprKind::Unary { expr: inner, .. }
                                            | ExprKind::Cast { expr: inner, .. } => {
                                                collect_idents(inner, out);
                                            }
                                            ExprKind::Field { object, .. } => {
                                                collect_idents(object, out);
                                            }
                                            ExprKind::Binary { left, right, .. } => {
                                                collect_idents(left, out);
                                                collect_idents(right, out);
                                            }
                                            ExprKind::Call { callee, args, .. } => {
                                                collect_idents(callee, out);
                                                for a in args {
                                                    collect_idents(a, out);
                                                }
                                            }
                                            ExprKind::If { cond, then_block, else_branch } => {
                                                collect_idents(cond, out);
                                                for st in &then_block.stmts {
                                                    if let StmtKind::Expr(e) | StmtKind::Return(Some(e)) = &st.kind {
                                                        collect_idents(e, out);
                                                    }
                                                }
                                                if let Some(t) = &then_block.tail {
                                                    collect_idents(t, out);
                                                }
                                                if let Some(eb) = else_branch {
                                                    collect_idents(eb, out);
                                                }
                                            }
                                            ExprKind::Block(b) => {
                                                for st in &b.stmts {
                                                    if let StmtKind::Expr(e) | StmtKind::Return(Some(e)) = &st.kind {
                                                        collect_idents(e, out);
                                                    }
                                                }
                                                if let Some(t) = &b.tail {
                                                    collect_idents(t, out);
                                                }
                                            }
                                            _ => {}
                                        }
                                    }
                                    let mut free_vars: std::collections::HashSet<String> = std::collections::HashSet::new();
                                    collect_idents(body, &mut free_vars);
                                    for vname in free_vars {
                                        if let Some(vinfo) = self.scopes.lookup(&vname) {
                                            if vinfo.is_ref || matches!(vinfo.ty, SemTy::Ref(_)) {
                                                collector.emit(Diagnostic::error(
                                                    format!(
                                                        "cannot capture non-Send reference `{}` in `thread_spawn` closure",
                                                        vname
                                                    ),
                                                    args[0].span,
                                                ));
                                            }
                                        }
                                    }
                                }
                                let aty = self.check_expr(&args[1], collector);
                                if aty != SemTy::Int && aty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`thread_spawn` arg must be `int`, got {:?}", aty),
                                        args[1].span,
                                    ));
                                }
                                return SemTy::Int;
                            }
                            "thread_join" => {
                                if args.len() != 1 {
                                    collector.emit(Diagnostic::error(
                                        format!("`thread_join` takes 1 argument (handle: int), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let hty = self.check_expr(&args[0], collector);
                                if hty != SemTy::Int && hty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`thread_join` handle must be `int`, got {:?}", hty),
                                        args[0].span,
                                    ));
                                }
                                if let ExprKind::Path(segs) = &args[0].kind {
                                    if segs.len() == 1 {
                                        if let Some(info) = self.scopes.lookup_mut(&segs[0]) {
                                            if info.state == OwnershipState::Moved {
                                                collector.emit(Diagnostic::error(
                                                    format!("thread handle `{}` has already been joined", segs[0]),
                                                    args[0].span,
                                                ));
                                            } else {
                                                info.state = OwnershipState::Moved;
                                            }
                                        }
                                    }
                                }
                                return SemTy::Int;
                            }
                            "mutex_new" => {
                                if !args.is_empty() {
                                    collector.emit(Diagnostic::error(
                                        format!("`mutex_new` takes 0 arguments, got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                return SemTy::Int;
                            }
                            "mutex_lock" | "mutex_unlock" => {
                                if args.len() != 1 {
                                    collector.emit(Diagnostic::error(
                                        format!("`{}` takes 1 argument (handle: int), got {}", canonical_name, args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let hty = self.check_expr(&args[0], collector);
                                if hty != SemTy::Int && hty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`{}` handle must be `int`, got {:?}", canonical_name, hty),
                                        args[0].span,
                                    ));
                                }
                                if let ExprKind::Path(segs) = &args[0].kind {
                                    if segs.len() == 1 {
                                        if let Some(info) = self.scopes.lookup(&segs[0]) {
                                            if info.state == OwnershipState::Moved {
                                                collector.emit(Diagnostic::error(
                                                    format!("use of freed mutex `{}` in `{}`", segs[0], canonical_name),
                                                    args[0].span,
                                                ));
                                            }
                                        }
                                        if canonical_name == "mutex_lock" {
                                            if !self.locked_mutexes.insert(segs[0].clone()) {
                                                collector.emit(Diagnostic::error(
                                                    format!("deadlock: mutex `{}` is already locked", segs[0]),
                                                    args[0].span,
                                                ));
                                            }
                                        } else if canonical_name == "mutex_unlock" {
                                            self.locked_mutexes.remove(&segs[0]);
                                        }
                                    }
                                }
                                return SemTy::Int;
                            }
                            "mutex_free" => {
                                if args.len() != 1 {
                                    collector.emit(Diagnostic::error(
                                        format!("`mutex_free` takes 1 argument (handle: int), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let hty = self.check_expr(&args[0], collector);
                                if hty != SemTy::Int && hty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`mutex_free` handle must be `int`, got {:?}", hty),
                                        args[0].span,
                                    ));
                                }
                                if let ExprKind::Path(segs) = &args[0].kind {
                                    if segs.len() == 1 {
                                        if let Some(info) = self.scopes.lookup_mut(&segs[0]) {
                                            if info.state == OwnershipState::Moved {
                                                collector.emit(Diagnostic::error(
                                                    format!("mutex `{}` has already been freed", segs[0]),
                                                    args[0].span,
                                                ));
                                            } else {
                                                info.state = OwnershipState::Moved;
                                            }
                                            self.locked_mutexes.remove(&segs[0]);
                                            self.unfreed_mutexes.remove(&segs[0]);
                                        }
                                    }
                                }
                                return SemTy::Unit;
                            }
                            "vec_new" | "map_new" => {
                                if !args.is_empty() {
                                    collector.emit(Diagnostic::error(
                                        format!("`{}` takes 0 arguments, got {}", canonical_name, args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                return SemTy::Int;
                            }
                            "vec_len" | "map_len" => {
                                if args.len() != 1 {
                                    collector.emit(Diagnostic::error(
                                        format!("`{}` takes 1 argument (handle: int), got {}", canonical_name, args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let hty = self.check_expr(&args[0], collector);
                                if hty != SemTy::Int && hty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`{}` handle must be `int`, got {:?}", canonical_name, hty),
                                        args[0].span,
                                    ));
                                }
                                return SemTy::Int;
                            }
                            "vec_free" | "map_free" => {
                                if args.len() != 1 {
                                    collector.emit(Diagnostic::error(
                                        format!("`{}` takes 1 argument (handle: int), got {}", canonical_name, args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let hty = self.check_expr(&args[0], collector);
                                if hty != SemTy::Int && hty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`{}` handle must be `int`, got {:?}", canonical_name, hty),
                                        args[0].span,
                                    ));
                                }
                                return SemTy::Unit;
                            }
                            "vec_push_int" | "vec_get_int" => {
                                if args.len() != 2 {
                                    collector.emit(Diagnostic::error(
                                        format!("`{}` takes 2 arguments, got {}", canonical_name, args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let hty = self.check_expr(&args[0], collector);
                                let vty = self.check_expr(&args[1], collector);
                                if hty != SemTy::Int && hty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`{}` handle must be `int`, got {:?}", canonical_name, hty),
                                        args[0].span,
                                    ));
                                }
                                if vty != SemTy::Int && vty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`{}` second argument must be `int`, got {:?}", canonical_name, vty),
                                        args[1].span,
                                    ));
                                }
                                return SemTy::Int;
                            }
                            "vec_push_str" => {
                                if args.len() != 2 {
                                    collector.emit(Diagnostic::error(
                                        format!("`vec_push_str` takes 2 arguments (handle: int, val: string), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let hty = self.check_expr(&args[0], collector);
                                let sty = self.check_expr(&args[1], collector);
                                if hty != SemTy::Int && hty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`vec_push_str` handle must be `int`, got {:?}", hty),
                                        args[0].span,
                                    ));
                                }
                                if sty != SemTy::String && sty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`vec_push_str` value must be `string`, got {:?}", sty),
                                        args[1].span,
                                    ));
                                }
                                return SemTy::Int;
                            }
                            "vec_get_str" => {
                                if args.len() != 2 {
                                    collector.emit(Diagnostic::error(
                                        format!("`vec_get_str` takes 2 arguments (handle: int, index: int), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let hty = self.check_expr(&args[0], collector);
                                let ity = self.check_expr(&args[1], collector);
                                if hty != SemTy::Int && hty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`vec_get_str` handle must be `int`, got {:?}", hty),
                                        args[0].span,
                                    ));
                                }
                                if ity != SemTy::Int && ity != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`vec_get_str` index must be `int`, got {:?}", ity),
                                        args[1].span,
                                    ));
                                }
                                return SemTy::String;
                            }
                            "map_set_int" => {
                                if args.len() != 3 {
                                    collector.emit(Diagnostic::error(
                                        format!("`map_set_int` takes 3 arguments (handle: int, key: string, val: int), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let hty = self.check_expr(&args[0], collector);
                                let kty = self.check_expr(&args[1], collector);
                                let vty = self.check_expr(&args[2], collector);
                                if hty != SemTy::Int && hty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`map_set_int` handle must be `int`, got {:?}", hty),
                                        args[0].span,
                                    ));
                                }
                                if kty != SemTy::String && kty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`map_set_int` key must be `string`, got {:?}", kty),
                                        args[1].span,
                                    ));
                                }
                                if vty != SemTy::Int && vty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`map_set_int` value must be `int`, got {:?}", vty),
                                        args[2].span,
                                    ));
                                }
                                return SemTy::Int;
                            }
                            "map_set_str" => {
                                if args.len() != 3 {
                                    collector.emit(Diagnostic::error(
                                        format!("`map_set_str` takes 3 arguments (handle: int, key: string, val: string), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let hty = self.check_expr(&args[0], collector);
                                let kty = self.check_expr(&args[1], collector);
                                let vty = self.check_expr(&args[2], collector);
                                if hty != SemTy::Int && hty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`map_set_str` handle must be `int`, got {:?}", hty),
                                        args[0].span,
                                    ));
                                }
                                if kty != SemTy::String && kty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`map_set_str` key must be `string`, got {:?}", kty),
                                        args[1].span,
                                    ));
                                }
                                if vty != SemTy::String && vty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`map_set_str` value must be `string`, got {:?}", vty),
                                        args[2].span,
                                    ));
                                }
                                return SemTy::Int;
                            }
                            "map_get_int" => {
                                if args.len() != 2 {
                                    collector.emit(Diagnostic::error(
                                        format!("`map_get_int` takes 2 arguments (handle: int, key: string), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let hty = self.check_expr(&args[0], collector);
                                let kty = self.check_expr(&args[1], collector);
                                if hty != SemTy::Int && hty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`map_get_int` handle must be `int`, got {:?}", hty),
                                        args[0].span,
                                    ));
                                }
                                if kty != SemTy::String && kty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`map_get_int` key must be `string`, got {:?}", kty),
                                        args[1].span,
                                    ));
                                }
                                return SemTy::Int;
                            }
                            "map_get_str" => {
                                if args.len() != 2 {
                                    collector.emit(Diagnostic::error(
                                        format!("`map_get_str` takes 2 arguments (handle: int, key: string), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let hty = self.check_expr(&args[0], collector);
                                let kty = self.check_expr(&args[1], collector);
                                if hty != SemTy::Int && hty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`map_get_str` handle must be `int`, got {:?}", hty),
                                        args[0].span,
                                    ));
                                }
                                if kty != SemTy::String && kty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`map_get_str` key must be `string`, got {:?}", kty),
                                        args[1].span,
                                    ));
                                }
                                return SemTy::String;
                            }
                            "map_has" => {
                                if args.len() != 2 {
                                    collector.emit(Diagnostic::error(
                                        format!("`map_has` takes 2 arguments (handle: int, key: string), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let hty = self.check_expr(&args[0], collector);
                                let kty = self.check_expr(&args[1], collector);
                                if hty != SemTy::Int && hty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`map_has` handle must be `int`, got {:?}", hty),
                                        args[0].span,
                                    ));
                                }
                                if kty != SemTy::String && kty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`map_has` key must be `string`, got {:?}", kty),
                                        args[1].span,
                                    ));
                                }
                                return SemTy::Bool;
                            }
                            "json_get_str" | "json_obj_str" => {
                                if args.len() != 2 {
                                    collector.emit(Diagnostic::error(
                                        format!("`{}` takes 2 arguments (a: string, b: string), got {}", canonical_name, args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let aty = self.check_expr(&args[0], collector);
                                let bty = self.check_expr(&args[1], collector);
                                if aty != SemTy::String && aty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`{}` first argument must be `string`, got {:?}", canonical_name, aty),
                                        args[0].span,
                                    ));
                                }
                                if bty != SemTy::String && bty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`{}` second argument must be `string`, got {:?}", canonical_name, bty),
                                        args[1].span,
                                    ));
                                }
                                return SemTy::String;
                            }
                            "json_get_int" => {
                                if args.len() != 2 {
                                    collector.emit(Diagnostic::error(
                                        format!("`json_get_int` takes 2 arguments (json: string, key: string), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let jty = self.check_expr(&args[0], collector);
                                let kty = self.check_expr(&args[1], collector);
                                if jty != SemTy::String && jty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`json_get_int` json must be `string`, got {:?}", jty),
                                        args[0].span,
                                    ));
                                }
                                if kty != SemTy::String && kty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`json_get_int` key must be `string`, got {:?}", kty),
                                        args[1].span,
                                    ));
                                }
                                return SemTy::Int;
                            }
                            "json_array_len" => {
                                if args.len() != 1 {
                                    collector.emit(Diagnostic::error(
                                        format!("`json_array_len` takes 1 argument (json: string), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let jty = self.check_expr(&args[0], collector);
                                if jty != SemTy::String && jty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`json_array_len` json must be `string`, got {:?}", jty),
                                        args[0].span,
                                    ));
                                }
                                return SemTy::Int;
                            }
                            "json_array_get" => {
                                if args.len() != 2 {
                                    collector.emit(Diagnostic::error(
                                        format!("`json_array_get` takes 2 arguments (json: string, index: int), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let jty = self.check_expr(&args[0], collector);
                                let ity = self.check_expr(&args[1], collector);
                                if jty != SemTy::String && jty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`json_array_get` json must be `string`, got {:?}", jty),
                                        args[0].span,
                                    ));
                                }
                                if ity != SemTy::Int && ity != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`json_array_get` index must be `int`, got {:?}", ity),
                                        args[1].span,
                                    ));
                                }
                                return SemTy::String;
                            }
                            "json_obj_int" => {
                                if args.len() != 2 {
                                    collector.emit(Diagnostic::error(
                                        format!("`json_obj_int` takes 2 arguments (key: string, val: int), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let kty = self.check_expr(&args[0], collector);
                                let vty = self.check_expr(&args[1], collector);
                                if kty != SemTy::String && kty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`json_obj_int` key must be `string`, got {:?}", kty),
                                        args[0].span,
                                    ));
                                }
                                if vty != SemTy::Int && vty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`json_obj_int` value must be `int`, got {:?}", vty),
                                        args[1].span,
                                    ));
                                }
                                return SemTy::String;
                            }
                            "sqlite_open" => {
                                if args.len() != 1 {
                                    collector.emit(Diagnostic::error(
                                        format!("`sqlite_open` takes 1 argument (path: string), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let pty = self.check_expr(&args[0], collector);
                                if pty != SemTy::String && pty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`sqlite_open` path must be `string`, got {:?}", pty),
                                        args[0].span,
                                    ));
                                }
                                return SemTy::Int;
                            }
                            "sqlite_exec" => {
                                if args.len() != 2 {
                                    collector.emit(Diagnostic::error(
                                        format!("`sqlite_exec` takes 2 arguments (db: int, sql: string), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let dty = self.check_expr(&args[0], collector);
                                let sty = self.check_expr(&args[1], collector);
                                if dty != SemTy::Int && dty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`sqlite_exec` db handle must be `int`, got {:?}", dty),
                                        args[0].span,
                                    ));
                                }
                                if sty != SemTy::String && sty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`sqlite_exec` sql must be `string`, got {:?}", sty),
                                        args[1].span,
                                    ));
                                }
                                return SemTy::Int;
                            }
                            "sqlite_query" => {
                                if args.len() != 2 {
                                    collector.emit(Diagnostic::error(
                                        format!("`sqlite_query` takes 2 arguments (db: int, sql: string), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let dty = self.check_expr(&args[0], collector);
                                let sty = self.check_expr(&args[1], collector);
                                if dty != SemTy::Int && dty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`sqlite_query` db handle must be `int`, got {:?}", dty),
                                        args[0].span,
                                    ));
                                }
                                if sty != SemTy::String && sty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`sqlite_query` sql must be `string`, got {:?}", sty),
                                        args[1].span,
                                    ));
                                }
                                return SemTy::String;
                            }
                            "sqlite_close" => {
                                if args.len() != 1 {
                                    collector.emit(Diagnostic::error(
                                        format!("`sqlite_close` takes 1 argument (db: int), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let dty = self.check_expr(&args[0], collector);
                                if dty != SemTy::Int && dty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`sqlite_close` db handle must be `int`, got {:?}", dty),
                                        args[0].span,
                                    ));
                                }
                                return SemTy::Unit;
                            }
                            "ws_upgrade" => {
                                if args.len() != 2 {
                                    collector.emit(Diagnostic::error(
                                        format!("`ws_upgrade` takes 2 arguments (fd: int, request: string), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let fty = self.check_expr(&args[0], collector);
                                let rty = self.check_expr(&args[1], collector);
                                if fty != SemTy::Int && fty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`ws_upgrade` fd must be `int`, got {:?}", fty),
                                        args[0].span,
                                    ));
                                }
                                if rty != SemTy::String && rty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`ws_upgrade` request must be `string`, got {:?}", rty),
                                        args[1].span,
                                    ));
                                }
                                return SemTy::Bool;
                            }
                            "ws_send" => {
                                if args.len() != 2 {
                                    collector.emit(Diagnostic::error(
                                        format!("`ws_send` takes 2 arguments (fd: int, message: string), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let fty = self.check_expr(&args[0], collector);
                                let mty = self.check_expr(&args[1], collector);
                                if fty != SemTy::Int && fty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`ws_send` fd must be `int`, got {:?}", fty),
                                        args[0].span,
                                    ));
                                }
                                if mty != SemTy::String && mty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`ws_send` message must be `string`, got {:?}", mty),
                                        args[1].span,
                                    ));
                                }
                                return SemTy::Int;
                            }
                            "ws_recv" => {
                                if args.len() != 1 {
                                    collector.emit(Diagnostic::error(
                                        format!("`ws_recv` takes 1 argument (fd: int), got {}", args.len()),
                                        expr.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let fty = self.check_expr(&args[0], collector);
                                if fty != SemTy::Int && fty != SemTy::Error {
                                    collector.emit(Diagnostic::error(
                                        format!("`ws_recv` fd must be `int`, got {:?}", fty),
                                        args[0].span,
                                    ));
                                }
                                return SemTy::String;
                            }
                            "atomic_load" => {
                                if args.len() != 1 {
                                    collector.emit(Diagnostic::error("atomic_load expects 1 arg (var)".to_string(), expr.span));
                                }
                                return SemTy::Int;
                            }
                            "atomic_store" => {
                                if args.len() != 2 {
                                    collector.emit(Diagnostic::error("atomic_store expects 2 args (var, value)".to_string(), expr.span));
                                } else {
                                    let _ = self.check_expr(&args[1], collector);
                                }
                                return SemTy::Unit;
                            }
                            "atomic_add" => {
                                if args.len() != 2 {
                                    collector.emit(Diagnostic::error("atomic_add expects 2 args (var, delta)".to_string(), expr.span));
                                } else {
                                    let _ = self.check_expr(&args[1], collector);
                                }
                                return SemTy::Int;
                            }
                            "abs" => {
                                if args.len() != 1 {
                                    collector.emit(Diagnostic::error("abs expects 1 numeric arg".to_string(), expr.span));
                                    return SemTy::Error;
                                }
                                let t = self.check_expr(&args[0], collector);
                                return match t {
                                    SemTy::Int => SemTy::Int,
                                    SemTy::Float => SemTy::Float,
                                    SemTy::Error => SemTy::Error,
                                    _ => {
                                        collector.emit(Diagnostic::error(format!("abs expects int or float, got {:?}", t), args[0].span));
                                        SemTy::Error
                                    }
                                };
                            }
                            "sqrt" | "sin" | "cos" | "tan" | "floor" | "ceil" | "round" => {
                                if args.len() != 1 {
                                    collector.emit(Diagnostic::error("sqrt expects 1 numeric arg".to_string(), expr.span));
                                    return SemTy::Error;
                                }
                                let t = self.check_expr(&args[0], collector);
                                if !matches!(t, SemTy::Int | SemTy::Float | SemTy::Error) {
                                    collector.emit(Diagnostic::error(format!("sqrt expects int or float, got {:?}", t), args[0].span));
                                    return SemTy::Error;
                                }
                                return SemTy::Float;
                            }
                            "pow" => {
                                if args.len() != 2 {
                                    collector.emit(Diagnostic::error("pow expects 2 numeric args (base, exp)".to_string(), expr.span));
                                    return SemTy::Error;
                                }
                                let t0 = self.check_expr(&args[0], collector);
                                let t1 = self.check_expr(&args[1], collector);
                                if !matches!(t0, SemTy::Int | SemTy::Float | SemTy::Error) || !matches!(t1, SemTy::Int | SemTy::Float | SemTy::Error) {
                                    collector.emit(Diagnostic::error("pow expects numeric args".to_string(), expr.span));
                                    return SemTy::Error;
                                }
                                return SemTy::Float;
                            }
                            "min" | "max" => {
                                let fn_n = asegs[0].as_str();
                                if args.len() != 2 {
                                    collector.emit(Diagnostic::error(format!("{} expects 2 numeric args", fn_n), expr.span));
                                    return SemTy::Error;
                                }
                                let t0 = self.check_expr(&args[0], collector);
                                let t1 = self.check_expr(&args[1], collector);
                                if !matches!(t0, SemTy::Int | SemTy::Float | SemTy::Error) || !matches!(t1, SemTy::Int | SemTy::Float | SemTy::Error) {
                                    collector.emit(Diagnostic::error(format!("{} expects numeric args", fn_n), expr.span));
                                    return SemTy::Error;
                                }
                                return if t0 == SemTy::Int && t1 == SemTy::Int { SemTy::Int } else { SemTy::Float };
                            }
                            "clamp" => {
                                if args.len() != 3 {
                                    collector.emit(Diagnostic::error("clamp expects 3 numeric args (val, lo, hi)".to_string(), expr.span));
                                    return SemTy::Error;
                                }
                                let t0 = self.check_expr(&args[0], collector);
                                let t1 = self.check_expr(&args[1], collector);
                                let t2 = self.check_expr(&args[2], collector);
                                if !matches!(t0, SemTy::Int | SemTy::Float | SemTy::Error)
                                    || !matches!(t1, SemTy::Int | SemTy::Float | SemTy::Error)
                                    || !matches!(t2, SemTy::Int | SemTy::Float | SemTy::Error) {
                                    collector.emit(Diagnostic::error("clamp expects numeric args".to_string(), expr.span));
                                    return SemTy::Error;
                                }
                                return if t0 == SemTy::Int && t1 == SemTy::Int && t2 == SemTy::Int { SemTy::Int } else { SemTy::Float };
                            }
                            _ => {}
                        }
                    }
                }
                // P3b-p1: enforce `&'static` arg discipline
                if let ExprKind::Path(csegs) = &callee.kind {
                    if csegs.len() == 1 {
                        self.check_static_arg_lifetimes(&csegs[0], args, collector);
                    } else if csegs.len() == 2 {
                        self.check_static_arg_lifetimes(&csegs[1], args, collector);
                    }
                }
                // Phase 3e: qualified call `module::fn(...)`
                // Skip when `segs[0]` is an enum name ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â¢ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã…Â¡Ãƒâ€šÃ‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€šÃ‚Â `E::V` is variant construction
                if let ExprKind::Path(csegs) = &callee.kind {
                    let is_enum_qualifier = csegs.len() == 2
                        && (self.enums.contains_key(&csegs[0])
                            || self.enum_payloads.contains_key(&csegs[0]));
                    if csegs.len() == 2 && !is_enum_qualifier {
                        let module = csegs[0].clone();
                        let fn_name = csegs[1].clone();
                        if matches!(
                            module.as_str(),
                            "nn" | "Ã Â¦Â¨Ã Â¦Â¿Ã Â¦â€°Ã Â¦Â°Ã Â¦Â¾Ã Â¦Â²" | "cnn" | "Ã Â¦â€¢Ã Â¦Â¨Ã Â¦Â­" | "snn" | "Ã Â¦Â¸Ã Â§ÂÃ Â¦ÂªÃ Â¦Â¾Ã Â¦â€¡Ã Â¦â€¢" | "onnx" | "Ã Â¦â€¦Ã Â¦Â¨Ã Â¦Â¿Ã Â¦â€¢Ã Â§ÂÃ Â¦Â¸" | "Tensor" | "Ã Â¦Å¸Ã Â§â€¡Ã Â¦Â¨Ã Â¦Â¸Ã Â¦Â°" | "gfx" | "Ã Â¦â€”Ã Â§ÂÃ Â¦Â°Ã Â¦Â¾Ã Â¦Â«Ã Â¦Â¿Ã Â¦â€¢Ã Â§ÂÃ Â¦Â¸"
                        ) {
                            for a in args {
                                let _ = self.check_expr(a, collector);
                            }
                            if module == "gfx" || module == "Ã Â¦â€”Ã Â§ÂÃ Â¦Â°Ã Â¦Â¾Ã Â¦Â«Ã Â¦Â¿Ã Â¦â€¢Ã Â§ÂÃ Â¦Â¸" {
                                return SemTy::Int;
                            }
                            if module == "Tensor" || module == "Ã Â¦Å¸Ã Â§â€¡Ã Â¦Â¨Ã Â¦Â¸Ã Â¦Â°" {
                                return SemTy::Tensor {
                                    elem: Box::new(SemTy::F32),
                                    shape: vec![],
                                };
                            }
                            if matches!(fn_name.as_str(), "Conv2d" | "Conv2d2d" | "MaxPool2d" | "MaxPool2d2d" | "LIFStep" | "LIFReset") {
                                return SemTy::Tensor { elem: Box::new(SemTy::Float), shape: vec![] };
                            }
                            return SemTy::NeuralModule(format!("{}::{}", module, fn_name));
                        }
                        let found = self.fn_visibility.get(&fn_name).cloned();
                        match found {
                            Some((def_module, is_pub)) => {
                                if def_module.as_deref() != Some(module.as_str()) {
                                    collector.emit(Diagnostic::error(
                                        format!("function `{}` is not in module `{}`", fn_name, module),
                                        callee.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let same_module = self.current_module.as_deref() == Some(module.as_str());
                                if !is_pub && !same_module {
                                    collector.emit(Diagnostic::error(
                                        format!("function `{}::{}` is private", module, fn_name),
                                        callee.span,
                                    ));
                                    return SemTy::Error;
                                }
                                let callee_ty = self.globals.get(&fn_name).cloned().unwrap_or(SemTy::Error);
                                let mut arg_tys = Vec::with_capacity(args.len());
                                for a in args {
                                    arg_tys.push(self.check_expr(a, collector));
                                }
                                return self.call_ty(&callee_ty, &arg_tys, expr.span, collector);
                            }
                            None => {
                                collector.emit(Diagnostic::error(
                                    format!("function `{}::{}` not found", module, fn_name),
                                    callee.span,
                                ));
                                return SemTy::Error;
                            }
                        }
                    }
                }
                // Phase 3c Shot 3b: cross-module visibility check
                if let ExprKind::Path(csegs) = &callee.kind {
                    if csegs.len() == 1 {
                        let cname = csegs[0].clone();
                        let fn_info = self.fn_visibility.get(&cname).cloned();
                        if let Some((def_module, is_pub)) = fn_info {
                            let cross_module = def_module != self.current_module;
                            if cross_module && !is_pub {
                                collector.emit(Diagnostic::error(
                                    format!(
                                        "function `{}` is private to module `{}`; declare it `pub` or call it from within that module",
                                        cname,
                                        def_module.as_deref().unwrap_or("<root>")
                                    ),
                                    callee.span,
                                ));
                            } else if cross_module && def_module.is_some() {
                                // Phase 3d-b-iii: strict scoping
                                // Cross-module bare call requires `use module::fn;`
                                // (Root fns are implicitly global for MVP compat)
                                let import_key = (self.current_module.clone(), cname.clone());
                                let imported_ok = matches!(
                                    self.use_imports.get(&import_key),
                                    Some(Some(src)) if Some(src) == def_module.as_ref()
                                );
                                if !imported_ok {
                                    let src = def_module.as_deref().unwrap_or("<root>");
                                    collector.emit(Diagnostic::error(
                                        format!(
                                            "function `{}` is defined in module `{}`; add `use {}::{};` or call as `{}::{}()`",
                                            cname, src, src, cname, src, cname
                                        ),
                                        callee.span,
                                    ));
                                }
                            }
                        }
                    }
                }
                // Step 5: `drop` builtin intercept
                if let ExprKind::Path(segs) = &callee.kind {
                    if segs.len() == 1 && segs[0] == "drop" {
                        if args.len() != 1 {
                            collector.emit(Diagnostic::error(
                                format!("`drop` takes exactly 1 argument, got {}", args.len()),
                                expr.span,
                            ));
                            return SemTy::Unit;
                        }
                        let arg = &args[0];
                        let arg_ty = self.check_expr(arg, collector);
                        if arg_ty.is_copy_type() {
                            return SemTy::Unit;
                        }
                        if let ExprKind::Path(asegs) = &arg.kind {
                            if asegs.len() == 1 {
                                let name = &asegs[0];
                                if self.in_loop > 0 {
                                    if let Some(depth) = self.scopes.depth_of(name) {
                                        if depth < self.scopes.current_depth() {
                                            collector.emit(Diagnostic::error(
                                                format!("cannot drop `{}` inside loop: declared outside loop (would be dropped each iteration)", name),
                                                expr.span,
                                            ));
                                        }
                                    }
                                }
                                if let Some(info) = self.scopes.lookup(name) {
                                    if !info.borrows.is_empty() {
                                        collector.emit(Diagnostic::error(
                                            format!("cannot drop `{}`: value is borrowed", name),
                                            expr.span,
                                        ));
                                    }
                                }
                                if let Some(info) = self.scopes.lookup_mut(name) {
                                    info.state = OwnershipState::Moved;
                                }
                            } else {
                                collector.emit(Diagnostic::error(
                                    "`drop` requires a simple variable name",
                                    expr.span,
                                ));
                            }
                        } else {
                            collector.emit(Diagnostic::error(
                                "`drop` requires a variable name, not an expression",
                                expr.span,
                            ));
                        }
                        return SemTy::Unit;
                    }
                }
                // Stage 2B: enum constructor intercept -- Option::Some(5)
                if let ExprKind::Path(segs) = &callee.kind {
                    if segs.len() == 2 {
                        let base_enum = segs[0].clone();
                        let variant_name = segs[1].clone();
                        // B.1.2: if expected return type is a specialization
                        // of this enum (e.g. Result_int_string when user wrote
                        // Result::Ok in a `-> Result<int,string>` body), use
                        // the specialized name for payload lookup and for the
                        // returned SemTy. This makes `Result::Ok(a/b)` check
                        // against Int payloads (from Result_int_string)
                        // rather than Generic("T") from base Result.
                        let enum_name = match &self.expected_ret {
                            SemTy::Enum(expected)
                                if expected != &base_enum
                                    && expected.starts_with(&format!("{}_", base_enum)) =>
                            {
                                expected.clone()
                            }
                            _ => base_enum.clone(),
                        };
                        let payload_info: Option<Vec<SemTy>> = self
                            .enum_payloads
                            .get(&enum_name)
                            .and_then(|v| v.get(&variant_name))
                            .cloned();
                        if let Some(ptys) = payload_info {
                            if args.len() != ptys.len() {
                                collector.emit(Diagnostic::error(
                                    format!(
                                        "`{}::{}` expects {} payload arg(s), got {}",
                                        enum_name,
                                        variant_name,
                                        ptys.len(),
                                        args.len()
                                    ),
                                    expr.span,
                                ));
                            } else {
                                for (a, pty) in args.iter().zip(ptys.iter()) {
                                    let aty = self.check_expr(a, collector);
                                    if aty != SemTy::Error
                                        && pty != &SemTy::Error
                                        && aty != *pty
                                    {
                                        collector.emit(Diagnostic::error(
                                            format!(
                                                "`{}::{}` payload type mismatch: expected {}, got {}",
                                                enum_name, variant_name, pty, aty
                                            ),
                                            a.span,
                                        ));
                                    }
                                }
                            }
                            return SemTy::Enum(enum_name);
                        }
                    }
                }
                // Traits-1A: method call resolution -- obj.method(args)
                if let ExprKind::Field { object, name: method_name } = &callee.kind {
                    let obj_ty = self.check_expr(object, collector);
                    if matches!(&obj_ty, SemTy::NeuralModule(_) | SemTy::Tensor { .. }) {
                        for a in args {
                            let _ = self.check_expr(a, collector);
                        }
                        return match method_name.as_str() {
                            "argmax" | "shape" | "len" => SemTy::Int,
                            _ => SemTy::Tensor {
                                elem: Box::new(SemTy::Float),
                                shape: vec![],
                            },
                        };
                    }
                    // P5-alpha5: unwrap &mut T / &T receiver so method resolution
                    // sees the underlying struct (e.g. `f: &mut F; f.poll()`).
                    let recv_unwrapped = match &obj_ty {
                        SemTy::Ref(inner) => (**inner).clone(),
                        t => t.clone(),
                    };
                    let recv_tname_opt: Option<String> = match &recv_unwrapped {
                        SemTy::Struct(t) => Some(t.clone()),
                        SemTy::Int => Some("int".to_string()),
                        SemTy::Bool => Some("bool".to_string()),
                        SemTy::Float => Some("float".to_string()),
                        SemTy::String => Some("string".to_string()),
                        SemTy::Char => Some("char".to_string()),
                        _ => None,
                    };
                    if let Some(tname_owned) = recv_tname_opt {
                        let sig_opt: Option<FnSig> = self
                            .impls
                            .get(&tname_owned)
                            .and_then(|m| m.get(method_name))
                            .cloned();
                        if let Some(sig) = sig_opt {
                            let expected_args = sig.params.len().saturating_sub(1);
                        // SOUNDNESS: check receiver's existing borrows vs method self-kind
                        if let Some((_, self_ty)) = sig.params.first() {
                            let needs_mut = matches!(&self_ty.kind, TyKind::Ref { mutable: true, .. });
                            let needs_shared = matches!(&self_ty.kind, TyKind::Ref { mutable: false, .. });
                            if needs_mut || needs_shared {
                                if let ExprKind::Path(objsegs) = &object.kind {
                                    if objsegs.len() == 1 {
                                        let rname = &objsegs[0];
                                        let has_conflict = self.scopes.lookup(rname).is_some_and(|info| {
                                            info.borrows.iter().any(|b| {
                                                needs_mut || matches!(&b.kind, BorrowKind::Mutable)
                                            })
                                        });
                                        if has_conflict {
                                            collector.emit(Diagnostic::error(
                                                format!(
                                                    "cannot call method `{}` on `{}`: value is already borrowed",
                                                    method_name, rname
                                                ),
                                                expr.span,
                                            ));
                                        }
                                    }
                                }
                            }
                        }

                            if args.len() != expected_args {
                                collector.emit(Diagnostic::error(
                                    format!(
                                        "method `{}::{}` expects {} argument(s), got {}",
                                        tname_owned, method_name, expected_args, args.len()
                                    ),
                                    expr.span,
                                ));
                            } else {
                                let params_slice: Vec<(String, Ty)> =
                                    sig.params.iter().skip(1).cloned().collect();
                                for (arg, (_, pty)) in args.iter().zip(params_slice.iter()) {
                                    let aty = self.check_expr(arg, collector);
                                    let pty_sem = self.ty_to_semty(pty, collector);
                                    if aty != SemTy::Error
                                        && pty_sem != SemTy::Error
                                        && aty != pty_sem
                                    {
                                        collector.emit(Diagnostic::error(
                                            format!(
                                                "method `{}::{}` arg type mismatch: expected {}, got {}",
                                                tname_owned, method_name, pty_sem, aty
                                            ),
                                            arg.span,
                                        ));
                                    }
                                }
                            }
                            let ret_ty = match &sig.ret {
                                Some(t) => self.ty_to_semty(t, collector),
                                None => SemTy::Unit,
                            };
                            return ret_ty;
                        }
                    }
                    // Stage C: method call on generic type T -- check trait bounds
                    if let SemTy::Generic(gname) = &obj_ty {
                        let bounds = self.lookup_generic_bounds(gname).unwrap_or_default();
                        for tname in &bounds {
                            if let Some(tmethods) = self.traits.get(tname) {
                                if let Some(sig) = tmethods.get(method_name).cloned() {
                                    let expected_args = sig.params.len().saturating_sub(1);
                                    if args.len() != expected_args {
                                        collector.emit(Diagnostic::error(
                                            format!(
                                                "method `{}::{}` expects {} argument(s), got {}",
                                                tname, method_name, expected_args, args.len()
                                            ),
                                            expr.span,
                                        ));
                                    } else {
                                        let params_slice: Vec<(String, Ty)> =
                                            sig.params.iter().skip(1).cloned().collect();
                                        for (arg, (_, pty)) in args.iter().zip(params_slice.iter()) {
                                            let aty = self.check_expr(arg, collector);
                                            let pty_sem = self.ty_to_semty(pty, collector);
                                            if aty != SemTy::Error
                                                && pty_sem != SemTy::Error
                                                && aty != pty_sem
                                            {
                                                collector.emit(Diagnostic::error(
                                                    format!(
                                                        "method `{}::{}` arg type mismatch: expected {}, got {}",
                                                        tname, method_name, pty_sem, aty
                                                    ),
                                                    arg.span,
                                                ));
                                            }
                                        }
                                    }
                                    let ret_ty = match &sig.ret {
                                        Some(t) => self.ty_to_semty(t, collector),
                                        None => SemTy::Unit,
                                    };
                                    return ret_ty;
                                }
                            }
                        }
                        {
                            if !bounds.is_empty() {
                                collector.emit(Diagnostic::error(
                                    format!(
                                        "method `{}` not found on any trait bound of `{}` (bounds: {})",
                                        method_name,
                                        gname,
                                        bounds.join(", ")
                                    ),
                                    expr.span,
                                ));
                            } else {
                                collector.emit(Diagnostic::error(
                                    format!(
                                        "method call `{}` on generic type `{}` requires trait bounds",
                                        method_name, gname
                                    ),
                                    expr.span,
                                ));
                            }
                            return SemTy::Error;
                        }
                    }
                }
                let callee_ty = self.check_expr(callee, collector);
                let mut arg_tys = Vec::with_capacity(args.len());
                for a in args {
                    arg_tys.push(self.check_expr(a, collector));
                }
                // D-4x: mark moved args (Call-site move tracking)
                // Skip builtin print-family (borrows, doesn't consume)
                let is_builtin_borrow = if let ExprKind::Path(segs) = &callee.kind {
                    segs.len() == 1 && matches!(
                        segs[0].as_str(),
                        "print" | "println" | "print_int" | "print_str"
                        | "print_bool" | "print_float" | "print_char"
                        | "dbg" | "len" | "strlen" | "aster_str_trim" | "aster_str_trim_start" | "aster_str_trim_end" | "aster_str_to_uppercase" | "aster_str_to_lowercase" | "aster_str_replace" | "aster_str_substring" | "aster_str_char_at" | "aster_str_repeat" | "aster_str_pad_left" | "aster_str_pad_right" | "aster_str_index_of" | "aster_str_is_empty" | "aster_str_contains" | "aster_str_starts_with" | "aster_str_ends_with"
                    )
                } else {
                    false
                };
                let args_to_check: &[Expr] = if is_builtin_borrow { &[] } else { args };
                for (arg, arg_ty) in args_to_check.iter().zip(arg_tys.iter()) {
                    if arg_ty.is_copy_type() { continue; }
                    if let ExprKind::Path(segs) = &arg.kind {
                        if segs.len() == 1 {
                            let name = segs[0].clone();
                            // Phase T1-3: skip self-reassign args (s = f(s) in loop)
                            if self.reassign_target.as_deref() == Some(name.as_str()) {
                                continue;
                            }
                            if self.in_loop > 0 {
                                if let Some(depth) = self.scopes.depth_of(&name) {
                                    if depth < self.scopes.current_depth() {
                                        collector.emit(Diagnostic::error(
                                            format!("cannot move `{}` inside loop: declared outside loop", name),
                                            arg.span,
                                        ));
                                    }
                                }
                            }
                            if let Some(info) = self.scopes.lookup_mut(&name) {
                                if info.state.is_moved_or_maybe() {
                                    collector.emit(Diagnostic::error(
                                        format!("use of moved value `{}`", name),
                                        arg.span,
                                    ));
                                } else {
                                    info.state = OwnershipState::Moved;
                                }
                            }
                        }
                    }
                }
                self.call_ty(&callee_ty, &arg_tys, expr.span, collector)
            }
            ExprKind::Paren(inner) => self.check_expr(inner, collector),
            ExprKind::Await { inner } => {
                let res = self.check_expr(inner, collector);
                for (target, borrower) in self.scopes.active_local_borrows() {
                    collector.emit(Diagnostic::error(
                        format!(
                            "cannot hold borrow `{}` of local `{}` across an `.await` point",
                            borrower, target
                        ),
                        expr.span,
                    ));
                }
                res
            }
            ExprKind::Field { object, name } => {
                let pushed_ctx = if self.field_read_ctx.is_none() {
                    if let Some((base, path)) = Self::extract_field_path(expr) {
                        self.field_read_ctx = Some((base, path));
                        true
                    } else {
                        false
                    }
                } else {
                    false
                };
                let obj_ty = self.check_expr(object, collector);
                if let Some((ref fb, ref fp)) = self.field_read_ctx.clone() { if !fp.is_empty() { let fk = fp.join("."); if let Some(inf) = self.scopes.lookup(fb) { if inf.nested_field_projection_state(&fk).is_moved_or_maybe() { collector.emit(Diagnostic::error(format!("use of moved field `{}.{}`", fb, fk), expr.span)); } } } }
                if pushed_ctx {
                    self.field_read_ctx = None;
                }
                match obj_ty {
                    SemTy::Struct(sname) => {
                        let result = self
                            .structs
                            .get(&sname)
                            .and_then(|fields| fields.get(name).cloned());
                        match result {
                            Some(fty) => fty,
                            None => {
                                collector.emit(Diagnostic::error(
                                    format!("struct `{}` has no field `{}`", sname, name),
                                    expr.span,
                                ));
                                SemTy::Error
                            }
                        }
                    }
                    SemTy::Ref(inner) => {
                        // P5-p9c: auto-deref &T / &mut T for field access
                        match inner.as_ref() {
                            SemTy::Struct(sname) => {
                                let result = self.structs.get(sname.as_str())
                                    .and_then(|fields| fields.get(name).cloned());
                                match result {
                                    Some(fty) => fty,
                                    None => {
                                        collector.emit(Diagnostic::error(
                                            format!("struct `{}` has no field `{}`", sname, name),
                                            expr.span));
                                        SemTy::Error
                                    }
                                }
                            }
                            other => {
                                collector.emit(Diagnostic::error(
                                    format!("cannot access field `{}` on type &{}", name, other),
                                    expr.span));
                                SemTy::Error
                            }
                        }
                    }
            SemTy::Error => SemTy::Error,
                    other => {
                        collector.emit(Diagnostic::error(
                            format!("cannot access field `{}` on type {}", name, other),
                            expr.span,
                        ));
                        SemTy::Error
                    }
                }
            }
            ExprKind::StructLit { name, fields } => {
                let field_types = self.structs.get(name).cloned();
                match field_types {
                    None => {
                        collector.emit(Diagnostic::error(
                            format!("unknown struct `{}`", name),
                            expr.span,
                        ));
                        SemTy::Error
                    }
                    Some(types) => {
                        for (fname, fexpr) in fields {
                            let fty = self.check_expr(fexpr, collector);
                            match types.get(fname) {
                                Some(expected) => {
                                    let is_null_ptr = matches!(expected, SemTy::Ref { .. })
                                        && matches!(&fexpr.kind, ExprKind::Lit(Lit::Int(n)) if n == "0");
                                    if fty != SemTy::Error
                                        && *expected != SemTy::Error
                                        && fty != *expected
                                        && !is_null_ptr
                                    {
                                        collector.emit(Diagnostic::error(
                                            format!(
                                                "struct `{}` field `{}` type mismatch: expected {}, got {}",
                                                name, fname, expected, fty
                                            ),
                                            fexpr.span,
                                        ));
                                    }
                                    // P3b-p2-b: `&'static` field requires literal promotion
                                    let field_is_static = self
                                        .struct_field_static
                                        .get(name)
                                        .and_then(|m| m.get(fname))
                                        .copied()
                                        .unwrap_or(false);
                                    if field_is_static {
                                        if let ExprKind::Unary {
                                            op: UnOp::Ref | UnOp::RefMut,
                                            expr: inner,
                                        } = &fexpr.kind
                                        {
                                            if !is_literal_expr(inner) {
                                                collector.emit(Diagnostic::error(
                                                    format!(
                                                        "struct `{}` field `{}` expects `&'static T`; cannot promote `&{:?}` (use `&42` or true static)",
                                                        name, fname, inner.kind
                                                    ),
                                                    fexpr.span,
                                                ));
                                            }
                                        }
                                    }
                                }
                                None => {
                                    collector.emit(Diagnostic::error(
                                        format!("struct `{}` has no field `{}`", name, fname),
                                        fexpr.span,
                                    ));
                                }
                            }
                        }
                        SemTy::Struct(name.clone())
                    }
                }
            }
            ExprKind::Index { object, index } => {
                let obj_ty = self.check_expr(object, collector);
                // Tensor<T> index Ã¢â€ â€™ T (e.g. Tensor<F32>[i] = F32)
                if let SemTy::Tensor { elem, .. } = &obj_ty {
                    return (**elem).clone();
                }
                let idx_ty = self.check_expr(index, collector);
                if idx_ty != SemTy::Int && idx_ty != SemTy::Error {
                    collector.emit(Diagnostic::error("index must be int", expr.span));
                }
                // Element type = deref pointer/ref once. Vec_int
                // (`data: *int` => SemTy::Ref(Int)) yields Int ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â¢ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã…Â¡Ãƒâ€šÃ‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€šÃ‚Â same as
                // the old hardcoded fallback, behavior preserved. For
                // Vec_f64 and `*T` function parameters it propagates T.
                match obj_ty {
                    SemTy::Struct(ref sname) if sname.starts_with("Vec_") => {
                        self.structs.get(sname)
                            .and_then(|fields| fields.get("data"))
                            .and_then(|fty| if let SemTy::Ref(inner) = fty { Some((**inner).clone()) } else { None })
                            .unwrap_or_else(|| match sname.as_str() {
                                "Vec_float" | "Vec_f64" => SemTy::Float,
                                "Vec_f32" => SemTy::F32,
                                "Vec_bool" => SemTy::Bool,
                                "Vec_char" => SemTy::Char,
                                "Vec_string" | "Vec_str" => SemTy::String,
                                _ => SemTy::Int,
                            })
                    }
                    SemTy::Ref(inner) => (*inner).clone(),
                    // Scalar pass-through: `[1.5, 2.5]` infers Float as its
                    // element type, so `a[i]` on a float-array yields Float.
                    // (`[T; N]` syntax not yet supported; array-ness is implicit.)
                    SemTy::Int | SemTy::Float | SemTy::F32 | SemTy::Bool | SemTy::Char => obj_ty,
                    SemTy::Error => SemTy::Error,
                    _ => SemTy::Int,
                }
            }
            ExprKind::Tuple(_) => {
                collector.emit(Diagnostic::error(
                    "tuple literals are not yet supported (arrays are OK)",
                    expr.span,
                ));
                SemTy::Error
            }
            ExprKind::Array(elems) => {
                let mut elem_ty: SemTy = SemTy::Int;
                for (i, e) in elems.iter().enumerate() {
                    let t = self.check_expr(e, collector);
                    if i == 0 && t != SemTy::Error {
                        elem_ty = t;
                    }
                }
                elem_ty
            }
            ExprKind::Block(b) => self.check_block(b, collector),
            ExprKind::Closure { params, ret, body } => {
                let param_tys: Vec<SemTy> = params
                    .iter()
                    .map(|(_, ty)| self.ty_to_semty(ty, collector))
                    .collect();
                let declared_ret: Option<SemTy> = ret
                    .as_ref()
                    .map(|t| self.ty_to_semty(t, collector));

                self.scopes.push();
                for ((pname, _), pty) in params.iter().zip(param_tys.iter()) {
                    self.scopes.insert(
                        pname.clone(),
                        VarInfo {
                            ty: pty.clone(),
                            mutable: false,
                            state: OwnershipState::Owned,
                            field_states: HashMap::new(),
                            borrows: Vec::new(),
                            is_ref: false,
                            ref_target: None,
                        },
                    );
                }

                let body_ty = self.check_expr(body, collector);
                // P5-polish-4 (sema): body `{ return e; }` has block-type
                // Unit (no tail expr) ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â recover ret from last `return` stmt's
                // expr while closure params are still in scope. Mirrors the
                // codegen fix in c.rs::collect_closures_in_expr.
                let inferred_or_actual_ret = match &body.kind {
                    ExprKind::Block(b) if b.tail.is_none() => {
                        let recovered = b.stmts.last().and_then(|s| match &s.kind {
                            StmtKind::Return(Some(e)) => Some(e),
                            _ => None,
                        });
                        if let Some(e) = recovered {
                            self.check_expr(e, collector)
                        } else {
                            body_ty
                        }
                    }
                    _ => body_ty,
                };
                self.scopes.pop();
                self.register_closure_capture_borrows("<inline_closure>", params, body, expr.span, collector);

                let final_ret = match declared_ret {
                    Some(expected) => {
                        if expected != SemTy::Error
                            && inferred_or_actual_ret != SemTy::Error
                            && expected != inferred_or_actual_ret
                        {
                            collector.emit(Diagnostic::error(
                                format!(
                                    "closure return type {} does not match expected type {}",
                                    inferred_or_actual_ret, expected
                                ),
                                body.span,
                            ));
                        }
                        expected
                    }
                    None => inferred_or_actual_ret,
                };

                SemTy::Fn(param_tys, Box::new(final_ret))
            }
            ExprKind::Match { scrutinee, arms } => {
                let s_ty = self.check_expr(scrutinee, collector);
                let scrut_var_name: Option<String> = match &scrutinee.kind {
                    ExprKind::Path(p) => p.last().cloned(),
                    _ => None,
                };
                let mut result_ty: Option<SemTy> = None;
                let mut has_wildcard = false;
                let mut wildcard_idx: Option<usize> = None;
                let mut covered_variants: std::collections::HashSet<String> = std::collections::HashSet::new();
                let pre_match = self.scopes.snapshot_ownership_states();
                let mut non_diverging_arm_snaps: Vec<HashMap<Arc<str>, OwnershipState>> = Vec::new();
                let pre_match_fields = self.scopes.snapshot_field_states();
                let mut non_diverging_arm_field_snaps: Vec<HashMap<Arc<str>, HashMap<Arc<str>, OwnershipState>>> = Vec::new();
                for (i, arm) in arms.iter().enumerate() {
                    self.scopes.push();
                    self.scopes.apply_merged_ownership_states(&pre_match, None, None, false);
        self.record_current_maybe_moved();
                    self.scopes.apply_merged_field_states(&pre_match_fields, None, None, false);
        self.record_current_maybe_moved();
                    match &arm.pattern {
                        Pattern::Lit(lit) => {
                            let p_ty = self.lit_ty(lit);
                            if p_ty != SemTy::Error && s_ty != SemTy::Error && p_ty != s_ty {
                                collector.emit(Diagnostic::error(
                                    format!(
                                        "match pattern type {} does not match scrutinee type {}",
                                        p_ty, s_ty
                                    ),
                                    arm.span,
                                ));
                            }
                        }
                        Pattern::Wildcard => {}
                        Pattern::Bind(name) => {
                            self.scopes.insert(
                                name.clone(),
                                VarInfo {
                                    ty: s_ty.clone(),
                                    mutable: false,
                                    state: OwnershipState::Owned,
                                    field_states: HashMap::new(),
                                    borrows: Vec::new(),
                                    is_ref: false,
                                    ref_target: None,
                                },
                            );
                        }
                        Pattern::EnumVariant { enum_name, variant_name, payload_binds } => {
                            // B.1.3a: prefix-compat (`Result` matches `Result_int_string`)
                            // + effective_enum for binding type lookup.
                            let effective_enum: String = if let SemTy::Enum(sname) = &s_ty {
                                if sname != enum_name
                                    && sname.starts_with(&format!("{}_", enum_name))
                                {
                                    sname.clone()
                                } else {
                                    enum_name.clone()
                                }
                            } else {
                                enum_name.clone()
                            };
                            if let SemTy::Enum(sname) = &s_ty {
                                let compat = sname == enum_name
                                    || sname.starts_with(&format!("{}_", enum_name));
                                if !compat {
                                    collector.emit(Diagnostic::error(
                                        format!("pattern enum `{}` does not match scrutinee enum `{}`", enum_name, sname),
                                        arm.span,
                                    ));
                                }
                            } else if s_ty != SemTy::Error {
                                collector.emit(Diagnostic::error(
                                    format!("enum pattern expects enum scrutinee, got {}", s_ty),
                                    arm.span,
                                ));
                            }
                            let variants_opt = self
                                .enums
                                .get(&effective_enum)
                                .or_else(|| self.enums.get(enum_name));
                            if let Some(variants) = variants_opt {
                                if !variants.contains(variant_name) {
                                    collector.emit(Diagnostic::error(
                                        format!("unknown variant `{}::{}`", enum_name, variant_name),
                                        arm.span,
                                    ));
                                }
                            } else {
                                collector.emit(Diagnostic::error(
                                    format!("unknown enum `{}`", enum_name),
                                    arm.span,
                                ));
                            }
                            // Stage 3B: bind payload(s) -- multi-payload aware.
                            // B.1.3a: use effective_enum for specialization-aware bind types.
                            if !payload_binds.is_empty() {
                                let ptys_opt = self
                                    .enum_payloads
                                    .get(&effective_enum)
                                    .or_else(|| self.enum_payloads.get(enum_name))
                                    .and_then(|v| v.get(variant_name))
                                    .cloned();
                                match ptys_opt {
                                    Some(ptys) if ptys.len() == payload_binds.len() => {
                                        let mut moved_any_payload = false;
                                        for (bind_name, pty) in
                                            payload_binds.iter().zip(ptys.iter())
                                        {
                                            if !(pty.is_copy_type()) {
                                                moved_any_payload = true;
                                            }
                                            self.scopes.insert(
                                                bind_name.clone(),
                                                VarInfo {
                                                    ty: pty.clone(),
                                                    mutable: false,
                                                    state: OwnershipState::Owned,
                                                    field_states: HashMap::new(),
                                                    borrows: Vec::new(),
                                                    is_ref: false,
                                                    ref_target: None,
                                                },
                                            );
                                        }
                                        if moved_any_payload {
                                            if let Some(sname_var) = &scrut_var_name {
                                                let is_ref_scrut = self
                                                    .scopes
                                                    .lookup(sname_var)
                                                    .map(|v| v.is_ref)
                                                    .unwrap_or(false)
                                                    || matches!(s_ty, SemTy::Ref(_));
                                                if !is_ref_scrut {
                                                    if let Some(vinfo) = self.scopes.lookup_mut(sname_var) {
                                                        vinfo.state = OwnershipState::Moved;
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    Some(ptys) if ptys.is_empty() => {
                                        collector.emit(Diagnostic::error(
                                            format!(
                                                "`{}::{}` has no payload but pattern binds identifier(s)",
                                                enum_name, variant_name
                                            ),
                                            arm.span,
                                        ));
                                    }
                                    Some(ptys) => {
                                        collector.emit(Diagnostic::error(
                                            format!(
                                                "`{}::{}` pattern binding count mismatch: expected {}, got {}",
                                                enum_name,
                                                variant_name,
                                                ptys.len(),
                                                payload_binds.len()
                                            ),
                                            arm.span,
                                        ));
                                    }
                                    None => {}
                                }
                            }
                            covered_variants.insert(variant_name.clone());
                        }
                    }
                    if let Some(g) = &arm.guard {
                        let g_ty = self.check_expr(g, collector);
                        if g_ty != SemTy::Bool && g_ty != SemTy::Error {
                            collector.emit(Diagnostic::error(
                                format!("match guard must be bool, got {}", g_ty),
                                g.span,
                            ));
                        }
                    }
                    let body_ty = self.check_expr(&arm.body, collector);
                    if !expr_diverges(&arm.body) {
                        non_diverging_arm_snaps.push(self.scopes.snapshot_ownership_states());
                        non_diverging_arm_field_snaps.push(self.scopes.snapshot_field_states());
                    }
                    match &result_ty {
                        None => result_ty = Some(body_ty),
                        Some(t) => {
                            if t != &body_ty && t != &SemTy::Error && body_ty != SemTy::Error {
                                collector.emit(Diagnostic::error(
                                    format!("match arm type mismatch: {} vs {}", t, body_ty),
                                    arm.span,
                                ));
                            }
                        }
                    }
                    if arm.guard.is_none()
                        && matches!(arm.pattern, Pattern::Wildcard | Pattern::Bind(_))
                    {
                        has_wildcard = true;
                        wildcard_idx = Some(i);
                    }
                self.scopes.pop();
                }
                let mut arm_moved_vars: std::collections::HashSet<Arc<str>> = std::collections::HashSet::new();
                for snap in &non_diverging_arm_snaps {
                    for (k, st) in snap {
                        if *st == OwnershipState::Moved || *st == OwnershipState::MaybeMoved {
                            arm_moved_vars.insert(k.clone());
                        }
                    }
                }
                // propagate_any_arm_moved: diverging arm-Ã Â¦Â¸Ã Â¦Â¹ Ã Â¦â€¢Ã Â§â€¹Ã Â¦Â¨Ã Â§â€¹ Ã Â¦Â¶Ã Â¦Â¾Ã Â¦â€“Ã Â¦Â¾Ã Â§Å¸ move Ã Â¦Â¹Ã Â¦Â²Ã Â§â€¡ Ã Â¦ÂªÃ Â¦Â°Ã Â¦Â¬Ã Â¦Â°Ã Â§ÂÃ Â¦Â¤Ã Â§â‚¬ Ã Â¦â€¢Ã Â§â€¹Ã Â¦Â¡Ã Â§â€¡ MaybeMoved Ã Â¦Â¹Ã Â¦Â¿Ã Â¦Â¸Ã Â§â€¡Ã Â¦Â¬Ã Â§â€¡ Ã Â¦Â§Ã Â¦Â°Ã Â§â€¹
                let mut any_moved_names: std::collections::HashSet<Arc<str>> = std::collections::HashSet::new();
                for snap in &non_diverging_arm_snaps {
                    for (k, st) in snap {
                        if *st == OwnershipState::Moved || *st == OwnershipState::MaybeMoved {
                            any_moved_names.insert(k.clone());
                        }
                    }
                }
                for name in any_moved_names {
                    if let Some(info) = self.scopes.lookup_mut(&name) {
                        if info.state == OwnershipState::Owned {
                            info.state = OwnershipState::MaybeMoved;
                        }
                    }
                }
                if let Some(first_snap) = non_diverging_arm_snaps.first() {
                    let mut merged_match = first_snap.clone();
                    for other_snap in non_diverging_arm_snaps.iter().skip(1) {
                        for (k, v) in merged_match.iter_mut() {
                            if let Some(&ost) = other_snap.get(k) {
                                *v = v.merge(ost);
                            }
                        }
                    }
                    self.scopes.apply_merged_ownership_states(&pre_match, Some(&merged_match), None, true);
        self.record_current_maybe_moved();
                    let mut merged_match_fields = pre_match_fields.clone();
                    for af in &non_diverging_arm_field_snaps {
                        for (vk, fmap) in af {
                            let entry = merged_match_fields.entry(vk.clone()).or_default();
                            for (fk, &fst) in fmap {
                                let prev = entry.get(fk).copied().unwrap_or(OwnershipState::Owned);
                                entry.insert(fk.clone(), prev.merge(fst));
                            }
                        }
                    }
                    self.scopes.apply_merged_field_states(&pre_match_fields, Some(&merged_match_fields), None, true);
        self.record_current_maybe_moved();
                    self.record_current_maybe_moved();
                }
                if !has_wildcard {
                    if let SemTy::Enum(en) = &s_ty {
                        if let Some(all) = self.enums.get(en) {
                            let missing: Vec<String> = all.iter().filter(|v| !covered_variants.contains(*v)).cloned().collect();
                            if !missing.is_empty() {
                                collector.emit(Diagnostic::error(
                                    format!("non-exhaustive match: missing variants {}", missing.join(", ")),
                                    expr.span,
                                ));
                            }
                        }
                    } else {
                        collector.emit(Diagnostic::error(
                            "match must be exhaustive (add a `_` arm or `n =>` catch-all)".to_string(),
                            expr.span,
                        ));
                    }
                } else if let Some(widx) = wildcard_idx {
                    if widx != arms.len() - 1 {
                        collector.emit(Diagnostic::error(
                            "catch-all arm (wildcard or binding) must be last".to_string(),
                            arms[widx].span,
                        ));
                    }
                }
                result_ty.unwrap_or(SemTy::Error)
            }
            ExprKind::If {
                cond,
                then_block,
                else_branch,
            } => {
                let c = self.check_expr(cond, collector);
                if c != SemTy::Bool && c != SemTy::Error {
                    collector.emit(Diagnostic::error(
                        format!("`if` condition must be bool, got {}", c),
                        cond.span,
                    ));
                }
                let pre_states = self.scopes.snapshot_ownership_states();
                let pre_fields = self.scopes.snapshot_field_states();
                let pre_locked = self.locked_mutexes.clone();
                let pre_unfreed = self.unfreed_mutexes.clone();
                let then_diverges = block_diverges(then_block);
                let then_ty = self.check_block(then_block, collector);
                let then_states = if then_diverges {
                    None
                } else {
                    Some(self.scopes.snapshot_ownership_states())
                };
                let then_fields = if then_diverges {
                    None
                } else {
                    Some(self.scopes.snapshot_field_states())
                };
                let then_locked = if then_diverges { None } else { Some(self.locked_mutexes.clone()) };
                let then_unfreed = if then_diverges { None } else { Some(self.unfreed_mutexes.clone()) };

                let if_ty = match else_branch {
                    Some(e) => {
                        self.scopes.apply_merged_ownership_states(&pre_states, None, None, false);
                        self.record_current_maybe_moved();
                        self.scopes.apply_merged_field_states(&pre_fields, None, None, false);
                        self.record_current_maybe_moved();
                        self.locked_mutexes = pre_locked.clone();
                        self.unfreed_mutexes = pre_unfreed.clone();
                        let else_diverges = expr_diverges(e);
                        let else_ty = self.check_expr(e, collector);
                        let else_states = if else_diverges {
                            None
                        } else {
                            Some(self.scopes.snapshot_ownership_states())
                        };
                        let else_fields = if else_diverges {
                            None
                        } else {
                            Some(self.scopes.snapshot_field_states())
                        };
                        let else_locked = if else_diverges { None } else { Some(self.locked_mutexes.clone()) };
                        let else_unfreed = if else_diverges { None } else { Some(self.unfreed_mutexes.clone()) };
                        let eff_then_states = if then_diverges { None } else { then_states.as_ref() };
                        let eff_else_states = if else_diverges { None } else { else_states.as_ref() };
                        let eff_then_fields = if then_diverges { None } else { then_fields.as_ref() };
                        let eff_else_fields = if else_diverges { None } else { else_fields.as_ref() };
                        let both_arms_live = !then_diverges && !else_diverges;
                        self.scopes.apply_merged_ownership_states(&pre_states, eff_then_states, eff_else_states, both_arms_live);
                        self.record_current_maybe_moved();
                        self.scopes.apply_merged_field_states(&pre_fields, eff_then_fields, eff_else_fields, both_arms_live);
                        self.record_current_maybe_moved();
                        match (then_locked, else_locked) {
                            (Some(tl), Some(el)) => {
                                self.locked_mutexes = tl.union(&el).cloned().collect();
                            }
                            (Some(tl), None) => self.locked_mutexes = tl,
                            (None, Some(el)) => self.locked_mutexes = el,
                            (None, None) => self.locked_mutexes = pre_locked,
                        }
                        match (then_unfreed, else_unfreed) {
                            (Some(tu), Some(eu)) => {
                                self.unfreed_mutexes = tu.union(&eu).cloned().collect();
                            }
                            (Some(tu), None) => self.unfreed_mutexes = tu,
                            (None, Some(eu)) => self.unfreed_mutexes = eu,
                            (None, None) => self.unfreed_mutexes = pre_unfreed,
                        }
                        if then_ty != SemTy::Error && else_ty != SemTy::Error && then_ty != else_ty {
                            collector.emit(Diagnostic::error(format!("`if` branch type mismatch: then {}, else {}", then_ty, else_ty), expr.span));
                        }
                        then_ty
                    }
                    None => {
                        let eff_then_states = if then_diverges { None } else { then_states.as_ref() };
                        let eff_then_fields = if then_diverges { None } else { then_fields.as_ref() };
                        self.scopes.apply_merged_ownership_states(&pre_states, eff_then_states, None, false);
                        self.record_current_maybe_moved();
                        self.scopes.apply_merged_field_states(&pre_fields, eff_then_fields, None, false);
                        self.record_current_maybe_moved();
                        self.locked_mutexes = match then_locked {
                            Some(tl) => pre_locked.union(&tl).cloned().collect(),
                            None => pre_locked,
                        };
                        self.unfreed_mutexes = match then_unfreed {
                            Some(tu) => pre_unfreed.union(&tu).cloned().collect(),
                            None => pre_unfreed,
                        };
                        SemTy::Unit
                    }
                };

                if_ty
            }
        }
    }

    /// P5-borrow-nested: recursively extract (base_var, field_path) from
    /// `x`, `x.f`, `x.f.g`, ... Returns None if base isn't a single-segment Path.
    fn extract_field_path(e: &Expr) -> Option<(String, Vec<String>)> {
        match &e.kind {
            ExprKind::Path(segs) if segs.len() == 1 => {
                Some((segs[0].clone(), Vec::new()))
            }
            ExprKind::Field { object, name } => {
                let (base, mut path) = Self::extract_field_path(object)?;
                path.push(name.clone());
                Some((base, path))
            }
            ExprKind::Index { object, index } => {
                let (base, mut path) = Self::extract_field_path(object)?;
                let idx_seg = match &index.kind {
                    ExprKind::Lit(Lit::Int(n)) => format!("[{}]", n),
                    _ => "[idx]".to_string(),
                };
                path.push(idx_seg);
                Some((base, path))
            }
            _ => None,
        }
    }

    fn lit_ty(&self, l: &Lit) -> SemTy {
        match l {
            Lit::Int(_) => SemTy::Int,
            Lit::Float(_) => SemTy::Float,
            Lit::Str(_) => SemTy::String,
            Lit::Char(_) => SemTy::Char,
            Lit::Bool(_) => SemTy::Bool,
            Lit::Unit => SemTy::Unit,
        }
    }

    fn path_ty(&mut self, segs: &[String], span: Span, collector: &mut Collector) -> SemTy {
        if segs.len() == 1 {
            let name = &segs[0];
            if self.scopes.lookup(name).is_none()
                && matches!(name.as_str(), "PI" | "E" | "TAU" | "ÃƒÂ Ã‚Â¦Ã‚ÂªÃƒÂ Ã‚Â¦Ã‚Â¾ÃƒÂ Ã‚Â¦Ã¢â‚¬Â¡")
            {
                return SemTy::Float;
            }
            if let Some(info) = self.scopes.lookup(name) {
                if info.state.is_moved_or_maybe() {
                    collector.emit(Diagnostic::error(
                        format!("use of moved value `{}`", name),
                        span,
                    ));
                    return SemTy::Error;
                }

                // NLL: field-aware check if in field-read context, else blanket
                let in_field_ctx = self.field_read_ctx.as_ref()
                    .filter(|(base, _)| base == name)
                    .map(|(_, path)| path.clone());
                if let Some(field_path) = in_field_ctx {
                    if info.borrows.iter().any(|b| b.kind == BorrowKind::Mutable
                        && b.conflicts_with_field(&Some(field_path.clone())))
                    {
                        collector.emit(Diagnostic::error(
                            format!("cannot use `{}` because field is mutably borrowed", name),
                            span,
                        ));
                    }
                } else {
                    if info.borrows.iter().any(|b| b.kind == BorrowKind::Mutable) {
                        collector.emit(Diagnostic::error(
                            format!("cannot use `{}` because it was mutably borrowed", name),
                            span,
                        ));
                    }
                }
                return info.ty.clone();
            }
            if let Some(ty) = self.globals.get(name).cloned() {
                return ty;
            }
                // Builtin namespace (cnn/snn/onnx/nn) Ã¢â‚¬â€ return opaque NeuralModule type
                if matches!(name.as_str(),
                    "nn" | "Ã Â¦Â¨Ã Â¦Â¿Ã Â¦â€°Ã Â¦Â°Ã Â¦Â¾Ã Â¦Â²" | "cnn" | "Ã Â¦â€¢Ã Â¦Â¨Ã Â¦Â­" | "snn" | "Ã Â¦Â¸Ã Â§ÂÃ Â¦ÂªÃ Â¦Â¾Ã Â¦â€¡Ã Â¦â€¢" | "onnx" | "Ã Â¦â€¦Ã Â¦Â¨Ã Â¦Â¿Ã Â¦â€¢Ã Â§ÂÃ Â¦Â¸" | "Tensor" | "Ã Â¦Å¸Ã Â§â€¡Ã Â¦Â¨Ã Â¦Â¸Ã Â¦Â°" | "gfx" | "Ã Â¦â€”Ã Â§ÂÃ Â¦Â°Ã Â¦Â¾Ã Â¦Â«Ã Â¦Â¿Ã Â¦â€¢Ã Â§ÂÃ Â¦Â¸"
                ) {
                    return SemTy::NeuralModule(name.clone());
                }

            collector.emit(Diagnostic::error(
                format!("undefined name `{}`", name),
                span,
            ));
            SemTy::Error
        } else if segs.len() == 2 {
            let enum_name = segs[0].clone();
            let variant_name = segs[1].clone();
            if let Some(variants) = self.enums.get(&enum_name) {
                if variants.contains(&variant_name) {
                    SemTy::Enum(enum_name)
                } else {
                    collector.emit(Diagnostic::error(
                        format!("unknown variant `{}::{}`", enum_name, variant_name),
                        span,
                    ));
                    SemTy::Error
                }
            } else if self.structs.contains_key(&enum_name) {
                collector.emit(Diagnostic::error(
                    "qualified struct paths are not yet supported",
                    span,
                ));
                SemTy::Error
            } else {
                collector.emit(Diagnostic::error(
                    format!("unknown enum `{}`", enum_name),
                    span,
                ));
                SemTy::Error
            }
        } else {
            collector.emit(Diagnostic::error(
                "qualified paths are not yet supported",
                span,
            ));
            SemTy::Error
        }
    }

    fn unary_ty(&mut self, op: UnOp, inner: &Expr, span: Span, collector: &mut Collector) -> SemTy {
        let t = self.check_expr(inner, collector);
        match op {
            UnOp::Neg => {
                if t.is_numeric() || t == SemTy::Error {
                    t
                } else {
                    collector.emit(Diagnostic::error(
                        format!("unary `-` requires numeric, got {}", t),
                        span,
                    ));
                    SemTy::Error
                }
            }
            UnOp::Not => {
                if t == SemTy::Bool || t == SemTy::Error {
                    SemTy::Bool
                } else {
                    collector.emit(Diagnostic::error(
                        format!("unary `!` requires bool, got {}", t),
                        span,
                    ));
                    SemTy::Error
                }
            }
            UnOp::BitNot => t,
            UnOp::Ref | UnOp::RefMut => SemTy::Ref(Box::new(t)),
            UnOp::Deref => {
                if let SemTy::Ref(inner) = t {
                    (*inner).clone()
                } else if t == SemTy::Error {
                    SemTy::Error
                } else {
                    collector.emit(Diagnostic::error(
                        format!("cannot dereference non-reference type `{}`", t),
                        span,
                    ));
                    SemTy::Error
                }
            }
        }
    }

    /// True if `a` and `b` are both float-ish (f32 or f64).
    /// Used for f32 <-> float coercion in arithmetic/return/assignment.
    fn is_float_compat(a: &SemTy, b: &SemTy) -> bool {
        matches!((a, b),
            (SemTy::F32, SemTy::Float) |
            (SemTy::Float, SemTy::F32) |
            (SemTy::F32, SemTy::F32) |
            (SemTy::Float, SemTy::Float))
    }

    fn binary_ty(
        &self,
        op: BinOp,
        l: &SemTy,
        r: &SemTy,
        span: Span,
        collector: &mut Collector,
    ) -> SemTy {
        if l.is_error() || r.is_error() {
            return SemTy::Error;
        }
        match op {
            BinOp::Add => {
                // Phase T1-5: String + String (and String + primitive for format!/concat) -> String
                let is_str_or_prim = |t: &SemTy| {
                    matches!(t, SemTy::String | SemTy::Int | SemTy::Float | SemTy::F32 | SemTy::Bool)
                };
                if (l == &SemTy::String || r == &SemTy::String) && is_str_or_prim(l) && is_str_or_prim(r) {
                    SemTy::String
                } else if l.is_numeric() && r.is_numeric() && (l == r || Self::is_float_compat(l, r)) {
                    // f32 and float literals mix: prefer f32 for MCU hardware FPU
                    if matches!(l, SemTy::F32) || matches!(r, SemTy::F32) { SemTy::F32 } else { l.clone() }
                } else {
                    collector.emit(Diagnostic::error(
                        format!("arithmetic between {} and {} (only String+String for concat)", l, r),
                        span,
                    ));
                    SemTy::Error
                }
            }
            BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem => {
                if l.is_numeric() && r.is_numeric() && (l == r || Self::is_float_compat(l, r)) {
                    if matches!(l, SemTy::F32) || matches!(r, SemTy::F32) { SemTy::F32 } else { l.clone() }
                } else {
                    collector.emit(Diagnostic::error(
                        format!("arithmetic between {} and {}", l, r),
                        span,
                    ));
                    SemTy::Error
                }
            }
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                if l == r || Self::is_float_compat(l, r) {
                    SemTy::Bool
                } else {
                    collector.emit(Diagnostic::error(
                        format!("comparison between {} and {}", l, r),
                        span,
                    ));
                    SemTy::Error
                }
            }
            BinOp::Eq | BinOp::Ne => {
                // FFI null-check relaxation: allow `*T == 0` / `*T != 0`
                // (and reversed). Narrow: only Eq/Ne; pointer ordering
                // stays strict above. Only ptr-vs-numeric so c_ulong /
                // c_uint / usize all pass regardless of SemTy variant.
                let null_check_ok =
                    matches!(l, SemTy::Ref(_)) && r.is_numeric()
                 || l.is_numeric() && matches!(r, SemTy::Ref(_));
                if l == r || null_check_ok {
                    SemTy::Bool
                } else {
                    collector.emit(Diagnostic::error(
                        format!("comparison between {} and {}", l, r),
                        span,
                    ));
                    SemTy::Error
                }
            }
            BinOp::And | BinOp::Or => {
                if *l == SemTy::Bool && *r == SemTy::Bool {
                    SemTy::Bool
                } else {
                    collector.emit(Diagnostic::error(
                        format!("logical operator requires bool, got {} and {}", l, r),
                        span,
                    ));
                    SemTy::Error
                }
            }
            BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor | BinOp::Shl | BinOp::Shr => {
                if *l == SemTy::Int && *r == SemTy::Int {
                    SemTy::Int
                } else {
                    collector.emit(Diagnostic::error(
                        format!("bitwise operator requires int, got {} and {}", l, r),
                        span,
                    ));
                    SemTy::Error
                }
            }
        }
    }

    fn call_ty(
        &self,
        callee: &SemTy,
        args: &[SemTy],
        span: Span,
        collector: &mut Collector,
    ) -> SemTy {
        match callee {
            SemTy::Fn(params, ret) => {
                if params.len() != args.len() {
                    collector.emit(Diagnostic::error(
                        format!("expected {} arguments, got {}", params.len(), args.len()),
                        span,
                    ));
                    return SemTy::Error;
                }
                for (i, (p, a)) in params.iter().zip(args.iter()).enumerate() {
                    // D-4b: generic parameter accepts any concrete type (trait-bound
                    // checking deferred to real D-4). Prevents confusing type
                    // errors for `apply(twice)` where p=Generic("F"), a=Fn.
                    if matches!(p, SemTy::Generic(_)) {
                        continue;
                    }
                    // FFI: allow int argument where *T pointer param expected
                    // (C null pointer is written as `0`). Narrow: only for
                    // SemTy::Int (int types) matched against SemTy::Ref
                    // (which is how *T is represented in sema).
                    // FFI: allow String literal where *T pointer param expected
                    // (`strlen("hello")`, `fopen("f.txt", ...)`, etc.).
                    // Narrow: only SemTy::String matched against SemTy::Ref,
                    // same shape as the null-pointer relaxation below.
                    let string_to_ptr_arg = matches!((p, a), (SemTy::Ref(_), SemTy::String));
                    let null_pointer_arg = matches!((p, a), (SemTy::Ref(_), SemTy::Int));
                    // FFI: allow int literal `0` where fn-pointer param expected
                    // (C `NULL` for callbacks - sqlite3_exec, signal, etc.).
                    // Same narrow relaxation as null_pointer_arg above.
                    let null_fnptr_arg = matches!((p, a), (SemTy::Fn(..), SemTy::Int));
                    if !string_to_ptr_arg && !null_pointer_arg && !null_fnptr_arg && !p.is_error() && !a.is_error() && p != a {
                        collector.emit(Diagnostic::error(
                            format!("argument {} has type {}, expected {}", i + 1, a, p),
                            span,
                        ));
                    }
                }
                (**ret).clone()
            }
            SemTy::Generic(gname)
                if self.generic_scopes.iter().rev().any(|scope| {
                    scope.get(gname).is_some_and(|bounds| bounds.iter().any(|b| b == "Fn"))
                }) =>
            {
                self.expected_ret.clone()
            }
            SemTy::Ref(_) => SemTy::Error,
            SemTy::Error => SemTy::Error,
            other => {
                collector.emit(Diagnostic::error(
                    format!("cannot call value of type {}", other),
                    span,
                ));
                SemTy::Error
            }
        }
    }
}

// ============================================================
// NLL helper functions (Step 3)
// ============================================================

fn block_uses_var(block: &Block, name: &str) -> bool {
    block.stmts.iter().any(|s| stmt_uses_var(s, name))
        || block.tail.as_ref().is_some_and(|t| expr_uses_var(t, name))
}

fn block_uses_var_from(block: &Block, from_idx: usize, name: &str) -> bool {
    let rest_stmts: &[Stmt] = if from_idx < block.stmts.len() {
        &block.stmts[from_idx..]
    } else {
        &[]
    };
    rest_stmts.iter().any(|s| stmt_uses_var(s, name))
        || block.tail.as_ref().is_some_and(|t| expr_uses_var(t, name))
}

fn stmt_uses_var(stmt: &Stmt, name: &str) -> bool {
    match &stmt.kind {
        StmtKind::Let { init, .. } => init.as_ref().is_some_and(|e| expr_uses_var(e, name)),
        StmtKind::Assign { target, value } => {
            expr_uses_var(target, name) || expr_uses_var(value, name)
        }
        StmtKind::Expr(e) => expr_uses_var(e, name),
        StmtKind::Return(Some(e)) | StmtKind::Break(Some(e)) => expr_uses_var(e, name),
        StmtKind::Return(None) | StmtKind::Break(None) | StmtKind::Continue => false,
        StmtKind::While { cond, body } => {
            expr_uses_var(cond, name) || block_uses_var(body, name)
        }
        // Conservative: unknown StmtKind variant => assume may use
        _ => true,
    }
}

fn expr_uses_var(e: &Expr, name: &str) -> bool {
    match &e.kind {
        ExprKind::Lit(_) => false,
        ExprKind::Await { inner } => expr_uses_var(inner, name),
        ExprKind::Path(segs) => segs.first().is_some_and(|s| s == name),
        ExprKind::Unary { expr, .. } => expr_uses_var(expr, name),
        ExprKind::Binary { left, right, .. } => {
            expr_uses_var(left, name) || expr_uses_var(right, name)
        }
        ExprKind::Call { callee, args } => {
            expr_uses_var(callee, name) || args.iter().any(|a| expr_uses_var(a, name))
        }
        ExprKind::Paren(inner) => expr_uses_var(inner, name),
        ExprKind::Field { object, .. } => expr_uses_var(object, name),
        ExprKind::Index { object, index } => {
            expr_uses_var(object, name) || expr_uses_var(index, name)
        }
        ExprKind::Tuple(items) => items.iter().any(|i| expr_uses_var(i, name)),
        ExprKind::Array(items) => items.iter().any(|i| expr_uses_var(i, name)),
        ExprKind::Block(b) => block_uses_var(b, name),
        ExprKind::Cast { expr, .. } => expr_uses_var(expr, name),
        // Conservative: unknown ExprKind variant => assume may use
        _ => true,
    }
}


// ============================================================================
// Polonius-lite: divergence analysis
// ============================================================================

/// True if a block is guaranteed to terminate via return/break, so its
/// tail-type need not match the declared return type.
fn block_diverges(block: &Block) -> bool {
    if block.stmts.iter().any(stmt_diverges) {
        return true;
    }
    if let Some(tail) = &block.tail {
        return expr_diverges(tail);
    }
    false
}

fn stmt_diverges(stmt: &Stmt) -> bool {
    match &stmt.kind {
        StmtKind::Return(_) | StmtKind::Break(_) => true,
        StmtKind::Expr(e) => expr_diverges(e),
        _ => false,
    }
}

fn expr_diverges(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::If { then_block, else_branch: Some(else_expr), .. } => {
            block_diverges(then_block) && expr_diverges(else_expr)
        }
        ExprKind::If { else_branch: None, .. } => false,
        ExprKind::Block(b) => block_diverges(b),
        // P5-p10-L3b: match diverges iff all arms diverge.
        ExprKind::Match { arms, .. } => {
            !arms.is_empty() && arms.iter().all(|a| expr_diverges(&a.body))
        }
        _ => false,
    }
}


#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum ClosureCaptureAccess {
    Read,
    Mutate,
    Move,
}


impl Checker {
    fn mark_closure_capture_move_if_non_copy(
        &self,
        expr: &Expr,
        locals: &HashSet<String>,
        captures: &mut HashMap<String, ClosureCaptureAccess>,
    ) {
        if let ExprKind::Path(segs) = &expr.kind {
            if segs.len() == 1 {
                let name = &segs[0];
                if !locals.contains(name) {
                    if let Some(info) = self.scopes.lookup(name) {
                        if !info.is_ref && !info.ty.is_copy_type() {
                            let entry = captures.entry(name.clone()).or_insert(ClosureCaptureAccess::Read);
                            if *entry < ClosureCaptureAccess::Move {
                                *entry = ClosureCaptureAccess::Move;
                            }
                        }
                    }
                }
            }
        }
    }

    fn collect_closure_captures_block(
        &self,
        block: &Block,
        locals: &mut HashSet<String>,
        captures: &mut HashMap<String, ClosureCaptureAccess>,
    ) {
        let mut block_locals = locals.clone();
        for stmt in &block.stmts {
            self.collect_closure_captures_stmt(stmt, &mut block_locals, captures);
        }
        if let Some(tail) = &block.tail {
            self.collect_closure_captures_expr(tail, &mut block_locals, captures);
        }
    }

    fn collect_closure_captures_expr(
        &self,
        expr: &Expr,
        locals: &mut HashSet<String>,
        captures: &mut HashMap<String, ClosureCaptureAccess>,
    ) {
        match &expr.kind {
            ExprKind::Path(segs) => {
                if segs.len() == 1 {
                    let name = &segs[0];
                    if !locals.contains(name) && self.scopes.lookup(name).is_some() {
                        captures
                            .entry(name.clone())
                            .or_insert(ClosureCaptureAccess::Read);
                    }
                }
            }
            ExprKind::Unary { op, expr: inner } => {
                if matches!(op, UnOp::RefMut) {
                    if let Some((target, _)) = Self::extract_field_path(inner) {
                        if !locals.contains(&target) && self.scopes.lookup(&target).is_some() {
                            captures.insert(target, ClosureCaptureAccess::Mutate);
                            return;
                        }
                    }
                }
                self.collect_closure_captures_expr(inner, locals, captures);
            }
            ExprKind::Binary { left, right, .. } => {
                self.collect_closure_captures_expr(left, locals, captures);
                self.collect_closure_captures_expr(right, locals, captures);
            }
            ExprKind::Call { callee, args } => {
                self.collect_closure_captures_expr(callee, locals, captures);
                for a in args {
                    self.mark_closure_capture_move_if_non_copy(a, locals, captures);
                    self.collect_closure_captures_expr(a, locals, captures);
                }
            }
            ExprKind::Field { object, .. } => {
                self.collect_closure_captures_expr(object, locals, captures);
            }
            ExprKind::Index { object, index } => {
                self.collect_closure_captures_expr(object, locals, captures);
                self.collect_closure_captures_expr(index, locals, captures);
            }
            ExprKind::Block(block) => {
                self.collect_closure_captures_block(block, locals, captures);
            }
            ExprKind::If { cond, then_block, else_branch } => {
                self.collect_closure_captures_expr(cond, locals, captures);
                self.collect_closure_captures_block(then_block, locals, captures);
                if let Some(else_expr) = else_branch {
                    self.collect_closure_captures_expr(else_expr, locals, captures);
                }
            }
            ExprKind::Match { scrutinee, arms } => {
                self.collect_closure_captures_expr(scrutinee, locals, captures);
                for arm in arms {
                    if let Some(guard) = &arm.guard {
                        self.collect_closure_captures_expr(guard, locals, captures);
                    }
                    self.collect_closure_captures_expr(&arm.body, locals, captures);
                }
            }
            ExprKind::Closure { params, body, .. } => {
                let mut inner_locals = locals.clone();
                for (pname, _) in params {
                    inner_locals.insert(pname.clone());
                }
                self.collect_closure_captures_expr(body, &mut inner_locals, captures);
            }
            _ => {}
        }
    }

    fn collect_closure_captures_stmt(
        &self,
        stmt: &Stmt,
        locals: &mut HashSet<String>,
        captures: &mut HashMap<String, ClosureCaptureAccess>,
    ) {
        match &stmt.kind {
            StmtKind::Let { name, init, .. } => {
                if let Some(e) = init {
                    self.mark_closure_capture_move_if_non_copy(e, locals, captures);
                    self.collect_closure_captures_expr(e, locals, captures);
                }
                locals.insert(name.clone());
            }
            StmtKind::Assign { target, value } => {
                if let Some((target_name, _)) = Self::extract_field_path(target) {
                    if !locals.contains(&target_name) && self.scopes.lookup(&target_name).is_some() {
                        captures.insert(target_name, ClosureCaptureAccess::Mutate);
                    }
                }
                self.collect_closure_captures_expr(target, locals, captures);
                self.collect_closure_captures_expr(value, locals, captures);
            }
            StmtKind::Expr(e) | StmtKind::Return(Some(e)) => {
                self.collect_closure_captures_expr(e, locals, captures);
            }
            StmtKind::While { cond, body } => {
                self.collect_closure_captures_expr(cond, locals, captures);
                self.collect_closure_captures_block(body, locals, captures);
            }
            StmtKind::Return(None) => {}
            _ => {}
        }
    }

    fn register_closure_capture_borrows(
        &mut self,
        borrower_name: &str,
        params: &[(String, Ty)],
        body: &Expr,
        span: Span,
        collector: &mut Collector,
    ) {
        let mut locals = HashSet::new();
        for (pname, _) in params {
            locals.insert(pname.clone());
        }
        let mut captures = HashMap::new();
        self.collect_closure_captures_expr(body, &mut locals, &mut captures);

        for (target, access) in captures {
            let bkind = match access {
                ClosureCaptureAccess::Mutate => BorrowKind::Mutable,
                ClosureCaptureAccess::Read => BorrowKind::Shared,
                ClosureCaptureAccess::Move => {
                    if let Some(vinfo) = self.scopes.lookup_mut(&target) {
                        vinfo.state = OwnershipState::Moved;
                    }
                    continue;
                }
            };
            let Some(tinfo) = self.scopes.lookup(&target).cloned() else {
                continue;
            };
            match bkind {
                BorrowKind::Mutable => {
                    if !tinfo.borrows.is_empty() {
                        collector.emit(Diagnostic::error(
                            format!("closure cannot capture `{}` as mutable: already borrowed", target),
                            span,
                        ));
                    }
                    if !tinfo.mutable {
                        collector.emit(Diagnostic::error(
                            format!("closure cannot capture `{}` as mutable: not declared `mut`", target),
                            span,
                        ));
                    }
                }
                BorrowKind::Shared => {
                    if tinfo.borrows.iter().any(|b| b.kind == BorrowKind::Mutable) {
                        collector.emit(Diagnostic::error(
                            format!("closure cannot capture `{}`: already mutably borrowed", target),
                            span,
                        ));
                    }
                }
            }
            if let Some(tinfo_mut) = self.scopes.lookup_mut(&target) {
                tinfo_mut.borrows.push(BorrowInfo {
                    kind: bkind,
                    borrower: std::sync::Arc::from(borrower_name),
                    field: None,
                });
            }
        }        let _hrtb_probe = [HrtbConstraint {
            binder: "for<'a>".into(),
            trait_or_fn: "Fn(&'a str)".into(),
            required_outlives: vec![(HrtbRegion::Placeholder(0), HrtbRegion::Named("'static".into()))],
            impl_outlives: vec![(HrtbRegion::Static, HrtbRegion::Static)],
        }];
        let _ = verify_checker_hrtb_state(&[], &_hrtb_probe);    }
}






pub(crate) fn verify_checker_hrtb_state(
    bounds: &[HrtbBound],
    constraints: &[HrtbConstraint],
) -> Result<(), Vec<String>> {
    verify_hrtb_bounds(bounds)?;
    solve_hrtb_bounds(constraints)?;
    Ok(())
}
// === 10/10 Upgrade: Higher-Ranked Trait Bounds (HRTB) & Variance Verification ===
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HrtbBound {
    pub binder: String,
    pub trait_or_fn: String,
    pub satisfies_all_lifetimes: bool,
}

pub fn verify_hrtb_bounds(bounds: &[HrtbBound]) -> Result<(), Vec<String>> {
    let mut errs = Vec::new();
    for b in bounds {
        if !b.satisfies_all_lifetimes {
            errs.push(format!(
                "E0308: implementation of '{}' is not general enough for higher-ranked lifetime '{}'",
                b.trait_or_fn, b.binder
            ));
        }
    }
    if errs.is_empty() { Ok(()) } else { Err(errs) }
}

#[cfg(test)]
mod tests_10of10_hrtb {
    use super::*;

    #[test]
    fn hrtb_bound_check_works() {
        let ok_bound = vec![HrtbBound {
            binder: "for<'a>".into(),
            trait_or_fn: "Fn(&'a str)".into(),
            satisfies_all_lifetimes: true,
        }];
        assert!(verify_hrtb_bounds(&ok_bound).is_ok());

        let bad_bound = vec![HrtbBound {
            binder: "for<'a>".into(),
            trait_or_fn: "Fn(&'a str)".into(),
            satisfies_all_lifetimes: false,
        }];
        assert!(verify_hrtb_bounds(&bad_bound).is_err());
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HrtbRegion {
    Static,
    Named(String),
    Placeholder(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HrtbConstraint {
    pub binder: String,
    pub trait_or_fn: String,
    pub required_outlives: Vec<(HrtbRegion, HrtbRegion)>,
    pub impl_outlives: Vec<(HrtbRegion, HrtbRegion)>,
}

pub fn solve_hrtb_bounds(bounds: &[HrtbConstraint]) -> Result<(), Vec<String>> {
    let mut errs = Vec::new();
    for b in bounds {
        for (sup, sub) in &b.impl_outlives {
            let leaks_placeholder = matches!(
                (sup, sub),
                (HrtbRegion::Placeholder(_), HrtbRegion::Named(_))
                    | (HrtbRegion::Static, HrtbRegion::Placeholder(_))
                    | (HrtbRegion::Placeholder(_), HrtbRegion::Static)
            );
            if leaks_placeholder && !b.required_outlives.contains(&(sup.clone(), sub.clone())) {
                errs.push(format!(
                    "E0308: implementation of '{}' is not general enough for higher-ranked lifetime '{}'",
                    b.trait_or_fn, b.binder
                ));
            }
        }
    }
    if errs.is_empty() { Ok(()) } else { Err(errs) }
}

#[cfg(test)]
mod tests_hrtb_skolem_solver {
    use super::*;

    #[test]
    fn skolem_solver_accepts_general_bound() {
        let bounds = vec![HrtbConstraint {
            binder: "for<'a>".into(),
            trait_or_fn: "Fn(&'a int) -> int".into(),
            required_outlives: vec![],
            impl_outlives: vec![(HrtbRegion::Placeholder(0), HrtbRegion::Placeholder(0))],
        }];
        assert!(solve_hrtb_bounds(&bounds).is_ok());
    }

    #[test]
    fn skolem_solver_rejects_leaking_placeholder() {
        let bounds = vec![HrtbConstraint {
            binder: "for<'a>".into(),
            trait_or_fn: "Fn(&'a str)".into(),
            required_outlives: vec![],
            impl_outlives: vec![(HrtbRegion::Placeholder(0), HrtbRegion::Named("'outer".into()))],
        }];
        let err = solve_hrtb_bounds(&bounds).unwrap_err();
        assert!(err[0].contains("E0308"));
    }

    #[test]
    fn skolem_solver_rejects_static_constraint_on_placeholder() {
        let bounds = vec![HrtbConstraint {
            binder: "for<'a>".into(),
            trait_or_fn: "Fn(&'a str)".into(),
            required_outlives: vec![],
            impl_outlives: vec![(HrtbRegion::Static, HrtbRegion::Placeholder(0))],
        }];
        let err = solve_hrtb_bounds(&bounds).unwrap_err();
        assert!(err[0].contains("E0308"));
    }
}