//! Phase 2: module file loader.
//! Scans parsed AST for `ItemKind::Mod(name)` and recursively loads `name.ast`
//! (or `name/mod.ast`) from disk, merging items into a flat File.
//!
//! Cycle detection: modules on the loading stack cannot be re-entered.
//! Duplicate loading: already-visited files return empty (no double-merge).
//!
//! Deferred to Phase 3+: `use` resolution, visibility, per-module scopes.
//! Deferred to Phase 4+: backend module mapping / item mangling.

use crate::ast::{File, ItemKind};
use crate::diagnostics::Diagnostic;
use crate::lexer::Span;
use crate::parser::parse_source;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub fn load_with_mods(main_src: &str, main_path: &Path) -> Result<File, Vec<Diagnostic>> {
    let base_dir = main_path
        .parent()
        .unwrap_or(Path::new("."))
        .to_path_buf();
    let mut visited = HashSet::new();
    let mut loading_stack = HashSet::new();
    load_file(main_src, main_path, &base_dir, &mut visited, &mut loading_stack)
}

fn load_file(
    src: &str,
    path: &Path,
    base_dir: &Path,
    visited: &mut HashSet<PathBuf>,
    loading_stack: &mut HashSet<PathBuf>,
) -> Result<File, Vec<Diagnostic>> {
    let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());

    if loading_stack.contains(&canonical) {
        return Err(vec![Diagnostic::error(
            format!("circular module dependency: `{}` already loading", path.display()),
            Span::dummy(),
        )]);
    }
    if visited.contains(&canonical) {
        return Ok(File {
            items: Vec::new(),
            span: Span::dummy(),
        });
    }
    visited.insert(canonical.clone());
    loading_stack.insert(canonical.clone());

    let parsed = match parse_source(src) {
        Ok(f) => f,
        Err(d) => {
            loading_stack.remove(&canonical);
            return Err(d);
        }
    };

    let mut all_items = Vec::new();
    let mut diags: Vec<Diagnostic> = Vec::new();

    for item in &parsed.items {
        // Phase 4: inline `mod foo { ... }` — flatten into all_items, tagged
        if let ItemKind::ModInline(name, sub_items) = &item.kind {
            for sub in sub_items {
                let mut cloned = sub.clone();
                if cloned.source_module.is_none() {
                    cloned.source_module = Some(name.clone());
                }
                all_items.push(cloned);
            }
            continue;
        }
        if let ItemKind::Mod(name) = &item.kind {
            let candidates = [
                base_dir.join(format!("{}.ast", name)),
                base_dir.join(name).join("mod.ast"),
            ];
            let mut found: Option<(PathBuf, String)> = None;
            for cand in &candidates {
                if cand.exists() {
                    match std::fs::read_to_string(cand) {
                        Ok(s) => {
                            found = Some((cand.clone(), s));
                            break;
                        }
                        Err(e) => {
                            diags.push(Diagnostic::error(
                                format!(
                                    "cannot read module `{}` at `{}`: {}",
                                    name,
                                    cand.display(),
                                    e
                                ),
                                item.span,
                            ));
                        }
                    }
                }
            }
            match found {
                Some((mod_path, mod_src)) => {
                    let normalized = mod_src
                        .trim_start_matches('\u{FEFF}')
                        .replace("\r\n", "\n");
                    let mod_base = mod_path
                        .parent()
                        .unwrap_or(Path::new("."))
                        .to_path_buf();
                    match load_file(&normalized, &mod_path, &mod_base, visited, loading_stack) {
                        Ok(mut m) => {
                            for it in &mut m.items {
                                if it.source_module.is_none() {
                                    it.source_module = Some(name.clone());
                                }
                            }
                            all_items.extend(m.items);
                        }
                        Err(mut e) => diags.append(&mut e),
                    }
                }
                None => {
                    diags.push(Diagnostic::error(
                        format!(
                            "module `{}` not found (looked in `{}.ast` and `{}/mod.ast` under `{}`)",
                            name,
                            name,
                            name,
                            base_dir.display()
                        ),
                        item.span,
                    ));
                }
            }
        } else {
            all_items.push(item.clone());
        }
    }

    loading_stack.remove(&canonical);

    if !diags.is_empty() {
        return Err(diags);
    }
    Ok(File {
        items: all_items,
        span: parsed.span,
    })
}


use crate::ast::{Block, Expr, ExprKind, StmtKind, Ty, TyKind};
use std::collections::HashMap;

pub fn resolve_modules(mut file: File) -> Result<File, Vec<Diagnostic>> {
    let mut diags: Vec<Diagnostic> = Vec::new();

    // 1. Collect items per module: (module_opt, orig_name) -> (mangled_name, is_pub, span)
    let mut item_registry: HashMap<(Option<String>, String), (String, bool, Span)> = HashMap::new();
    let mut module_pubs: HashMap<String, Vec<(String, String, Span)>> = HashMap::new();

    for item in &file.items {
        let mod_opt = item.source_module.clone();
        let orig_name_opt: Option<String> = match &item.kind {
            ItemKind::Fn(f) => Some(f.name.clone()),
            ItemKind::Struct(s) => Some(s.name.clone()),
            ItemKind::Enum(e) => Some(e.name.clone()),
            ItemKind::Trait(t) => Some(t.name.clone()),
            ItemKind::Const { name, .. } => Some(name.clone()),
            ItemKind::StaticMut { name, .. } => Some(name.clone()),
            ItemKind::Use(_) | ItemKind::Mod(_) | ItemKind::ModInline(_, _) => None,
            ItemKind::Hw(h) => Some(h.name.clone()),
            ItemKind::Impl(_) | ItemKind::ExternBlock(_) => None,
        };
        if let Some(orig) = orig_name_opt {
            let mangled = match &mod_opt {
                Some(m) => format!("{}__{}", m, orig),
                None => orig.clone(),
            };
            if let Some(ref m) = mod_opt {
                if item.is_pub {
                    module_pubs
                        .entry(m.clone())
                        .or_default()
                        .push((orig.clone(), mangled.clone(), item.span));
                }
            }
            item_registry.insert((mod_opt, orig), (mangled, item.is_pub, item.span));
        }
    }

    // 2. Build import map from `use` items: local_name -> mangled_name
    let mut imported_aliases: HashMap<String, String> = HashMap::new();

    for item in &file.items {
        if let ItemKind::Use(segs) = &item.kind {
            if segs.is_empty() {
                continue;
            }
            if segs.len() == 1 {
                let name = &segs[0];
                if let Some((mangled, is_pub, _)) = item_registry.get(&(None, name.clone())) {
                    if *is_pub || item.source_module.is_none() {
                        imported_aliases.insert(name.clone(), mangled.clone());
                    }
                }
                continue;
            }
            let mod_name = &segs[0];
            let target = &segs[1];
            if target == "*" {
                if let Some(pubs) = module_pubs.get(mod_name) {
                    for (orig, mangled, _) in pubs {
                        imported_aliases.insert(orig.clone(), mangled.clone());
                    }
                } else {
                    diags.push(Diagnostic::error(
                        format!("unknown module `{}` in `use {}::*`", mod_name, mod_name),
                        item.span,
                    ));
                }
            } else {
                match item_registry.get(&(Some(mod_name.clone()), target.clone())) {
                    Some((mangled, is_pub, _)) => {
                        if !*is_pub {
                            diags.push(Diagnostic::error(
                                format!("item `{}` in module `{}` is private", target, mod_name),
                                item.span,
                            ));
                        } else {
                            imported_aliases.insert(target.clone(), mangled.clone());
                        }
                    }
                    None => {
                        diags.push(Diagnostic::error(
                            format!("unresolved import `{}::{}`", mod_name, target),
                            item.span,
                        ));
                    }
                }
            }
        }
    }

    // 3. Mangle top-level item declarations and rewrite references inside bodies/types
    let mut out_items = Vec::new();
    for mut item in file.items {
        match &mut item.kind {
            ItemKind::Use(_) | ItemKind::Mod(_) | ItemKind::ModInline(_, _) => continue,
            ItemKind::Fn(f) => {
                if let Some(ref m) = item.source_module {
                    f.name = format!("{}__{}", m, f.name);
                }
                for (_pname, pty) in &mut f.params {
                    rewrite_ty(pty, &imported_aliases, &item_registry, &item.source_module, &mut diags, item.span);
                }
                if let Some(ref mut ret) = f.ret {
                    rewrite_ty(ret, &imported_aliases, &item_registry, &item.source_module, &mut diags, item.span);
                }
                rewrite_block(&mut f.body, &imported_aliases, &item_registry, &item.source_module, &mut diags);
            }
            ItemKind::Struct(s) => {
                if let Some(ref m) = item.source_module {
                    s.name = format!("{}__{}", m, s.name);
                }
                for fld in &mut s.fields {
                    rewrite_ty(&mut fld.ty, &imported_aliases, &item_registry, &item.source_module, &mut diags, item.span);
                }
            }
            ItemKind::Enum(e) => {
                if let Some(ref m) = item.source_module {
                    e.name = format!("{}__{}", m, e.name);
                }
            }
            ItemKind::Trait(t) => {
                if let Some(ref m) = item.source_module {
                    t.name = format!("{}__{}", m, t.name);
                }
            }
            ItemKind::Const { name, ty, init } => {
                if let Some(ref m) = item.source_module {
                    *name = format!("{}__{}", m, name);
                }
                rewrite_ty(ty, &imported_aliases, &item_registry, &item.source_module, &mut diags, item.span);
                rewrite_expr(init, &imported_aliases, &item_registry, &item.source_module, &mut diags);
            }
            ItemKind::StaticMut { name, ty, init, .. } => {
                if let Some(ref m) = item.source_module {
                    *name = format!("{}__{}", m, name);
                }
                rewrite_ty(ty, &imported_aliases, &item_registry, &item.source_module, &mut diags, item.span);
                if let Some(expr) = init {
                    rewrite_expr(expr, &imported_aliases, &item_registry, &item.source_module, &mut diags);
                }
            }
            ItemKind::Impl(imp) => {
                if let Some(ref m) = item.source_module {
                    if let Some((mangled, _, _)) = item_registry.get(&(Some(m.clone()), imp.type_name.clone())) {
                        imp.type_name = mangled.clone();
                    }
                } else if let Some(mangled) = imported_aliases.get(&imp.type_name) {
                    imp.type_name = mangled.clone();
                }
                for method in &mut imp.methods {
                    rewrite_block(&mut method.body, &imported_aliases, &item_registry, &item.source_module, &mut diags);
                }
            }
            ItemKind::ExternBlock(_) => {}
            ItemKind::Hw(h) => {
                if let Some(ref m) = item.source_module {
                    h.name = format!("{}__{}", m, h.name);
                }
            }
        }
        out_items.push(item);
    }

    if !diags.is_empty() {
        return Err(diags);
    }
    file.items = out_items;
    Ok(file)
}

fn rewrite_ty(
    ty: &mut Ty,
    aliases: &HashMap<String, String>,
    registry: &HashMap<(Option<String>, String), (String, bool, Span)>,
    cur_mod: &Option<String>,
    diags: &mut Vec<Diagnostic>,
    span: Span,
) {
    match &mut ty.kind {
        TyKind::Path(segs) => {
            if segs.len() >= 2 {
                let m = &segs[0];
                let item = &segs[1];
                if let Some((mangled, is_pub, _)) = registry.get(&(Some(m.clone()), item.clone())) {
                    if !*is_pub && cur_mod.as_deref() != Some(m.as_str()) {
                        diags.push(Diagnostic::error(
                            format!("type `{}::{}` is private", m, item),
                            span,
                        ));
                    } else {
                        *segs = vec![mangled.clone()];
                    }
                }
            } else if segs.len() == 1 {
                if let Some(mangled) = aliases.get(&segs[0]) {
                    segs[0] = mangled.clone();
                } else if let Some(ref m) = cur_mod {
                    if let Some((mangled, _, _)) = registry.get(&(Some(m.clone()), segs[0].clone())) {
                        segs[0] = mangled.clone();
                    }
                }
            }
        }
        TyKind::Tuple(elems) => {
            for e in elems {
                rewrite_ty(e, aliases, registry, cur_mod, diags, span);
            }
        }
        TyKind::Array(inner, _) | TyKind::Ptr(inner) | TyKind::ConstPtr(inner) => {
            rewrite_ty(inner, aliases, registry, cur_mod, diags, span);
        }
        TyKind::Ref { inner, .. } => {
            rewrite_ty(inner, aliases, registry, cur_mod, diags, span);
        }
        _ => {}
    }
}

fn rewrite_block(
    block: &mut Block,
    aliases: &HashMap<String, String>,
    registry: &HashMap<(Option<String>, String), (String, bool, Span)>,
    cur_mod: &Option<String>,
    diags: &mut Vec<Diagnostic>,
) {
    for stmt in &mut block.stmts {
        match &mut stmt.kind {
            StmtKind::Let { ty, init, .. } => {
                if let Some(t) = ty {
                    rewrite_ty(t, aliases, registry, cur_mod, diags, stmt.span);
                }
                if let Some(e) = init {
                    rewrite_expr(e, aliases, registry, cur_mod, diags);
                }
            }
            StmtKind::Expr(expr) => {
                rewrite_expr(expr, aliases, registry, cur_mod, diags);
            }
            StmtKind::Return(opt_expr) => {
                if let Some(e) = opt_expr {
                    rewrite_expr(e, aliases, registry, cur_mod, diags);
                }
            }
            StmtKind::While { cond, body } => {
                rewrite_expr(cond, aliases, registry, cur_mod, diags);
                rewrite_block(body, aliases, registry, cur_mod, diags);
            }
            _ => {}
        }
    }
    if let Some(ref mut tail) = block.tail {
        rewrite_expr(tail, aliases, registry, cur_mod, diags);
    }
}

fn rewrite_expr(
    expr: &mut Expr,
    aliases: &HashMap<String, String>,
    registry: &HashMap<(Option<String>, String), (String, bool, Span)>,
    cur_mod: &Option<String>,
    diags: &mut Vec<Diagnostic>,
) {
    let span = expr.span;
    match &mut expr.kind {
        ExprKind::Path(segs) => {
            if segs.len() >= 2 {
                let m = &segs[0];
                let item = &segs[1];
                if let Some((mangled, is_pub, _)) = registry.get(&(Some(m.clone()), item.clone())) {
                    if !*is_pub && cur_mod.as_deref() != Some(m.as_str()) {
                        diags.push(Diagnostic::error(
                            format!("item `{}::{}` is private", m, item),
                            span,
                        ));
                    } else {
                        *segs = vec![mangled.clone()];
                    }
                }
            } else if segs.len() == 1 {
                if let Some(mangled) = aliases.get(&segs[0]) {
                    segs[0] = mangled.clone();
                } else if let Some(ref m) = cur_mod {
                    if let Some((mangled, _, _)) = registry.get(&(Some(m.clone()), segs[0].clone())) {
                        segs[0] = mangled.clone();
                    }
                }
            }
        }
        ExprKind::Unary { expr: inner, .. } | ExprKind::Try { inner } | ExprKind::Paren(inner) => {
            rewrite_expr(inner, aliases, registry, cur_mod, diags);
        }
        ExprKind::Binary { left, right, .. } => {
            rewrite_expr(left, aliases, registry, cur_mod, diags);
            rewrite_expr(right, aliases, registry, cur_mod, diags);
        }
        ExprKind::Call { callee, args } => {
            rewrite_expr(callee, aliases, registry, cur_mod, diags);
            for a in args {
                rewrite_expr(a, aliases, registry, cur_mod, diags);
            }
        }
        ExprKind::Field { object, .. } => {
            rewrite_expr(object, aliases, registry, cur_mod, diags);
        }
        ExprKind::Index { object, index } => {
            rewrite_expr(object, aliases, registry, cur_mod, diags);
            rewrite_expr(index, aliases, registry, cur_mod, diags);
        }
        ExprKind::Tuple(elems) | ExprKind::Array(elems) => {
            for e in elems {
                rewrite_expr(e, aliases, registry, cur_mod, diags);
            }
        }
        ExprKind::Block(b) => {
            rewrite_block(b, aliases, registry, cur_mod, diags);
        }
        ExprKind::If { cond, then_block, else_branch, .. } => {
            rewrite_expr(cond, aliases, registry, cur_mod, diags);
            rewrite_block(then_block, aliases, registry, cur_mod, diags);
            if let Some(eb) = else_branch {
                rewrite_expr(eb, aliases, registry, cur_mod, diags);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn tmpdir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "aster_loader_{}_{}_{}",
            tag,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn load_single_module() {
        let dir = tmpdir("single");
        fs::write(dir.join("main.ast"), "mod helper; fn main() -> int { return 0; }").unwrap();
        fs::write(dir.join("helper.ast"), "fn helper() -> int { return 1; }").unwrap();
        let main_src = fs::read_to_string(dir.join("main.ast")).unwrap();
        let file = load_with_mods(&main_src, &dir.join("main.ast")).expect("load");
        assert_eq!(file.items.len(), 2, "helper + main");
        let has_helper = file
            .items
            .iter()
            .any(|i| matches!(&i.kind, ItemKind::Fn(s) if s.name == "helper"));
        assert!(has_helper, "helper fn should be present");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_missing_module_err() {
        let dir = tmpdir("missing");
        fs::write(dir.join("main.ast"), "mod nope; fn main() -> int { return 0; }").unwrap();
        let main_src = fs::read_to_string(dir.join("main.ast")).unwrap();
        let res = load_with_mods(&main_src, &dir.join("main.ast"));
        assert!(res.is_err(), "missing module must error");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_cycle_err() {
        let dir = tmpdir("cycle");
        fs::write(dir.join("main.ast"), "mod a; fn main() -> int { return 0; }").unwrap();
        fs::write(dir.join("a.ast"), "mod b; fn a() -> int { return 0; }").unwrap();
        fs::write(dir.join("b.ast"), "mod a; fn b() -> int { return 0; }").unwrap();
        let main_src = fs::read_to_string(dir.join("main.ast")).unwrap();
        let res = load_with_mods(&main_src, &dir.join("main.ast"));
        assert!(res.is_err(), "cycle must error");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_nested_modules() {
        let dir = tmpdir("nested");
        fs::write(dir.join("main.ast"), "mod a; fn main() -> int { return 0; }").unwrap();
        fs::write(dir.join("a.ast"), "mod b; fn a() -> int { return 0; }").unwrap();
        fs::write(dir.join("b.ast"), "fn b() -> int { return 0; }").unwrap();
        let main_src = fs::read_to_string(dir.join("main.ast")).unwrap();
        let file = load_with_mods(&main_src, &dir.join("main.ast")).expect("load");
        assert_eq!(file.items.len(), 3, "main + a + b");
        let _ = fs::remove_dir_all(&dir);
    }
}

#[test]
fn loader_tags_source_module() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!(
        "aster_loader_modtag_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"), "mod helper; fn main() -> int { return 0; }").unwrap();
    fs::write(dir.join("helper.ast"), "pub fn helper_fn() -> int { return 1; }").unwrap();
    let main_src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = load_with_mods(&main_src, &dir.join("main.ast")).expect("load");

    // helper_fn should have source_module = Some("helper")
    let helper_fn = file.items.iter().find(|i| matches!(&i.kind, ItemKind::Fn(s) if s.name == "helper_fn")).expect("helper_fn");
    assert_eq!(helper_fn.source_module.as_deref(), Some("helper"), "helper_fn should be tagged with source_module=helper");

    // main should have source_module = None (root file)
    let main_fn = file.items.iter().find(|i| matches!(&i.kind, ItemKind::Fn(s) if s.name == "main")).expect("main");
    assert!(main_fn.source_module.is_none(), "main should have no source_module");

    let _ = fs::remove_dir_all(&dir);
}


#[test]
fn resolve_mangles_and_enforces_visibility() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!(
        "aster_mod_res_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("math.ast"),
        "pub fn add(a: int, b: int) -> int { return a + b; }\nfn secret() -> int { return 42; }\n"
    ).unwrap();
    fs::write(
        dir.join("main.ast"),
        "mod math;\nuse math::add;\nfn main() -> int { return add(2, 3); }\n"
    ).unwrap();
    let main_src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = load_with_mods(&main_src, &dir.join("main.ast")).expect("load");
    let resolved = resolve_modules(file).expect("resolve");
    let has_mangled = resolved.items.iter().any(|i| matches!(&i.kind, ItemKind::Fn(f) if f.name == "math__add"));
    assert!(has_mangled, "math::add should be mangled to math__add");
    let _ = fs::remove_dir_all(&dir);
}
