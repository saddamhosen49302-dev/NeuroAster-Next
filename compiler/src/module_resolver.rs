use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Recursively resolves `import foo;`, `import "path/to/foo.ast";`, and `ইমপোর্ট মডিউল;`
/// directives relative to the importing `.ast` file, guarding against circular imports,
/// and produces a unified source buffer ready for lexing/parsing/sema/codegen.
pub fn bundle_ast_imports(entry_path: &Path) -> Result<String, String> {
    let mut visited = HashSet::new();
    let mut out = String::new();
    resolve_recursive(entry_path, &mut visited, &mut out)?;
    Ok(out)
}

fn resolve_recursive(
    file_path: &Path,
    visited: &mut HashSet<PathBuf>,
    out: &mut String,
) -> Result<(), String> {
    let canon = fs::canonicalize(file_path).unwrap_or_else(|_| file_path.to_path_buf());
    if !visited.insert(canon.clone()) {
        // Already imported — skip to prevent duplicate symbols & circular cycles
        return Ok(());
    }

    let src = fs::read_to_string(file_path)
        .map_err(|e| format!("failed to read module '{}': {}", file_path.display(), e))?;
    let base_dir = file_path.parent().unwrap_or_else(|| Path::new("."));

    let src = src.trim_start_matches('\u{FEFF}');
    for raw_line in src.lines() {
        let trimmed = raw_line.trim();
        if let Some(target) = parse_import_line(trimmed) {
            let resolved = locate_module_file(base_dir, &target).ok_or_else(|| {
                format!(
                    "module '{}' imported from '{}' not found",
                    target,
                    file_path.display()
                )
            })?;
            resolve_recursive(&resolved, visited, out)?;
        } else {
            out.push_str(raw_line);
            out.push('\n');
        }
    }
    Ok(())
}

fn parse_import_line(line: &str) -> Option<String> {
    let rest = if let Some(r) = line.strip_prefix("import ") {
        r.trim()
    } else if let Some(r) = line.strip_prefix("ইমপোর্ট ") {
        r.trim()
    } else {
        return None;
    };

    let clean = rest.trim_end_matches(';').trim();
    if clean.is_empty() {
        return None;
    }
    if (clean.starts_with('"') && clean.ends_with('"') && clean.len() >= 2)
        || (clean.starts_with('\'') && clean.ends_with('\'') && clean.len() >= 2)
    {
        return Some(clean[1..clean.len() - 1].to_string());
    }
    // Support `import foo::bar` -> `foo/bar`
    Some(clean.replace("::", "/"))
}

fn locate_module_file(base_dir: &Path, spec: &str) -> Option<PathBuf> {
    let direct = base_dir.join(spec);
    if direct.is_file() {
        return Some(direct);
    }
    if !spec.ends_with(".ast") {
        let with_ext = base_dir.join(format!("{}.ast", spec));
        if with_ext.is_file() {
            return Some(with_ext);
        }
        let mod_index = base_dir.join(spec).join("mod.ast");
        if mod_index.is_file() {
            return Some(mod_index);
        }
    }
    None
}
