//! Dependency graph resolution (path-only, v0.1).
//!
//! Walks the root manifest's `[dependencies]`, recursively resolves each
//! path, detects cycles, and collects source locations to copy during build.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::manifest::{self, Manifest};

#[derive(Debug, Clone)]
#[allow(dead_code)] // `deps` reserved for future cycle-report logging
pub struct DepNode {
    pub name: String,
    /// Source `.ast` file on disk (e.g. `../helper/src/lib.ast`)
    pub source: PathBuf,
    /// Copy destination under `.asterpkg/build/`
    pub build_target: PathBuf,
    /// Names of direct dependencies of this dep (for logging)
    pub deps: Vec<String>,
}

#[derive(Debug)]
pub struct DepGraph {
    pub nodes: Vec<DepNode>,
}

pub fn resolve(root_manifest: &Manifest, project_dir: &Path) -> Result<DepGraph, String> {
    let project_dir = project_dir
        .canonicalize()
        .map_err(|e| format!("cannot canonicalize project dir: {}", e))?;
    let build_dir = project_dir.join(".asterpkg").join("build");

    let mut nodes = Vec::new();
    let mut visited: HashSet<PathBuf> = HashSet::new();
    let mut visiting: HashSet<PathBuf> = HashSet::new();

    resolve_recursive(
        root_manifest,
        &project_dir,
        &build_dir,
        &mut nodes,
        &mut visited,
        &mut visiting,
        &[],
    )?;

    Ok(DepGraph { nodes })
}

fn resolve_recursive(
    manifest: &Manifest,
    parent_dir: &Path,
    build_dir: &Path,
    nodes: &mut Vec<DepNode>,
    visited: &mut HashSet<PathBuf>,
    visiting: &mut HashSet<PathBuf>,
    stack: &[String],
) -> Result<(), String> {
    for (name, dep) in &manifest.dependencies {
        let path_str = match dep.path() {
            Some(p) => p,
            None => continue,
        };
        let dep_dir_rel = PathBuf::from(path_str);
        let dep_dir = if dep_dir_rel.is_absolute() {
            dep_dir_rel
        } else {
            parent_dir.join(dep_dir_rel)
        };
        let dep_dir = dep_dir.canonicalize().map_err(|e| {
            format!(
                "dependency `{}` path `{}` (resolved: `{}`): {}",
                name, path_str, dep_dir.display(), e
            )
        })?;

        if visiting.contains(&dep_dir) {
            let cycle = format!("{} -> {}", stack.join(" -> "), name);
            return Err(format!("circular dependency: {}", cycle));
        }
        if visited.contains(&dep_dir) {
            continue;
        }

        let dep_manifest_path = dep_dir.join("aster.toml");
        let dep_manifest = manifest::parse_file(&dep_manifest_path)
            .map_err(|e| format!("dependency `{}` (`{}`): {}", name, dep_dir.display(), e))?;

        let lib_ast = dep_dir.join("src").join("lib.ast");
        if !lib_ast.exists() {
            let shown = lib_ast.display().to_string();
            let shown = shown.strip_prefix(r"\\?\").unwrap_or(&shown).to_string();
            return Err(format!(
                "dependency `{}`: expected `{}` not found (packages must provide `src/lib.ast`)",
                name, shown
            ));
        }

        let build_target = build_dir.join(format!("{}.ast", name));
        let dep_names: Vec<String> = dep_manifest.dependencies.keys().cloned().collect();

        visiting.insert(dep_dir.clone());
        nodes.push(DepNode {
            name: name.clone(),
            source: lib_ast,
            build_target,
            deps: dep_names,
        });

        let mut new_stack = stack.to_vec();
        new_stack.push(name.clone());
        resolve_recursive(
            &dep_manifest,
            &dep_dir,
            build_dir,
            nodes,
            visited,
            visiting,
            &new_stack,
        )?;

        visiting.remove(&dep_dir);
        visited.insert(dep_dir);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, content: &str) {
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p).ok();
        }
        std::fs::write(path, content).unwrap();
    }

    fn tmpdir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("asterpkg_depgraph_{}_{}", name, std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn resolve_no_deps() {
        let root = tmpdir("nodeps");
        write(&root.join("aster.toml"), "[package]\nname=\"a\"\nversion=\"0.1.0\"\n");
        let m = manifest::parse_file(&root.join("aster.toml")).unwrap();
        let g = resolve(&m, &root).unwrap();
        assert_eq!(g.nodes.len(), 0);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn resolve_one_dep() {
        let root = tmpdir("onedep");
        write(&root.join("lib/aster.toml"), "[package]\nname=\"lib\"\nversion=\"0.1.0\"\n");
        write(&root.join("lib/src/lib.ast"), "pub fn x() -> int { 1 }\n");
        write(&root.join("aster.toml"),
            "[package]\nname=\"a\"\nversion=\"0.1.0\"\n\n[dependencies]\nlib = { path = \"lib\" }\n");
        let m = manifest::parse_file(&root.join("aster.toml")).unwrap();
        let g = resolve(&m, &root).unwrap();
        assert_eq!(g.nodes.len(), 1);
        assert_eq!(g.nodes[0].name, "lib");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn resolve_two_level() {
        let root = tmpdir("twolevel");
        write(&root.join("a/aster.toml"), "[package]\nname=\"a\"\nversion=\"0.1.0\"\n\n[dependencies]\nb = { path = \"../b\" }\n");
        write(&root.join("a/src/lib.ast"), "pub fn fa() -> int { 1 }\n");
        write(&root.join("b/aster.toml"), "[package]\nname=\"b\"\nversion=\"0.1.0\"\n");
        write(&root.join("b/src/lib.ast"), "pub fn fb() -> int { 2 }\n");
        write(&root.join("aster.toml"),
            "[package]\nname=\"root\"\nversion=\"0.1.0\"\n\n[dependencies]\na = { path = \"a\" }\n");
        let m = manifest::parse_file(&root.join("aster.toml")).unwrap();
        let g = resolve(&m, &root).unwrap();
        assert_eq!(g.nodes.len(), 2);
        let names: Vec<&str> = g.nodes.iter().map(|n| n.name.as_str()).collect();
        assert!(names.contains(&"a"));
        assert!(names.contains(&"b"));
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn resolve_missing_path() {
        let root = tmpdir("missing");
        write(&root.join("aster.toml"),
            "[package]\nname=\"a\"\nversion=\"0.1.0\"\n\n[dependencies]\nnope = { path = \"does_not_exist\" }\n");
        let m = manifest::parse_file(&root.join("aster.toml")).unwrap();
        let r = resolve(&m, &root);
        assert!(r.is_err());
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn resolve_missing_lib_ast() {
        let root = tmpdir("nolib");
        write(&root.join("lib/aster.toml"), "[package]\nname=\"lib\"\nversion=\"0.1.0\"\n");
        // Note: no lib/src/lib.ast
        write(&root.join("aster.toml"),
            "[package]\nname=\"a\"\nversion=\"0.1.0\"\n\n[dependencies]\nlib = { path = \"lib\" }\n");
        let m = manifest::parse_file(&root.join("aster.toml")).unwrap();
        let r = resolve(&m, &root);
        assert!(r.is_err());
        std::fs::remove_dir_all(&root).ok();
    }
}
