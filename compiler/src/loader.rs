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
