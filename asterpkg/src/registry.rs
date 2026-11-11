//! Package registry (v0.1, local filesystem).
//!
//! Registry layout:
//!   ~/.asterpkg/registry/
//!     index.json
//!     packages/<name>/<version>/{aster.toml, src/, README.md, LICENSE}
//!
//! Override registry location with `ASTERPKG_REGISTRY` env var.

use std::cmp::Ordering;
use std::fs;
use std::path::{Path, PathBuf};

use crate::build::display_path;
use crate::manifest;

#[derive(serde::Serialize, serde::Deserialize, Debug, Default)]
pub struct Index {
    #[serde(default = "default_index_version")]
    pub version: u32,
    #[serde(default)]
    pub packages: Vec<PackageEntry>,
}

fn default_index_version() -> u32 { 1 }

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct PackageEntry {
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    pub path: String,
}

pub fn registry_root() -> Result<PathBuf, String> {
    if let Ok(p) = std::env::var("ASTERPKG_REGISTRY") {
        return Ok(PathBuf::from(p));
    }
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .ok_or_else(|| "cannot determine home directory (USERPROFILE/HOME)".to_string())?;
    Ok(PathBuf::from(home).join(".asterpkg").join("registry"))
}

pub fn publish(project_dir: &Path) -> Result<PackageEntry, String> {
    let manifest_path = project_dir.join("aster.toml");
    if !manifest_path.exists() {
        return Err(format!(
            "{} not found - run from a package directory",
            display_path(&manifest_path)
        ));
    }
    let manifest = manifest::parse_file(&manifest_path)?;
    let name = &manifest.package.name;
    let version = &manifest.package.version;

    if name.is_empty() || name.contains('/') || name.contains('\\') {
        return Err(format!("invalid package name `{}` (no slashes)", name));
    }
    if version.is_empty() {
        return Err("package version is empty".into());
    }

    let lib_ast = project_dir.join("src").join("lib.ast");
    if !lib_ast.exists() {
        return Err(
            "`src/lib.ast` required for publish (dependency consumers include this file). \
             Create an empty file if your package has no public items yet."
                .to_string(),
        );
    }

    let root = registry_root()?;
    let pkg_dir = root.join("packages").join(name).join(version);
    if pkg_dir.exists() {
        return Err(format!(
            "package `{}` v{} already published at {}",
            name, version, display_path(&pkg_dir)
        ));
    }
    fs::create_dir_all(pkg_dir.join("src"))
        .map_err(|e| format!("cannot create registry directory: {}", e))?;

    fs::copy(&manifest_path, pkg_dir.join("aster.toml"))
        .map_err(|e| format!("cannot copy aster.toml: {}", e))?;
    copy_dir_recursive(&project_dir.join("src"), &pkg_dir.join("src"))
        .map_err(|e| format!("cannot copy src/: {}", e))?;
    for f in &["README.md", "LICENSE"] {
        let sf = project_dir.join(f);
        if sf.exists() {
            let _ = fs::copy(&sf, pkg_dir.join(f));
        }
    }

    let mut idx = load_index()?;
    let entry = PackageEntry {
        name: name.clone(),
        version: version.clone(),
        description: read_description(project_dir),
        path: format!("{}/{}", name, version),
    };
    idx.packages.push(entry.clone());
    save_index(&idx)?;
    Ok(entry)
}

pub fn search(query: &str) -> Result<Vec<PackageEntry>, String> {
    let idx = load_index()?;
    let q = query.trim().to_lowercase();
    let mut out: Vec<PackageEntry> = idx.packages
        .into_iter()
        .filter(|p| q.is_empty() || p.name.to_lowercase().contains(&q))
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| compare_versions(&b.version, &a.version)));
    Ok(out)
}

pub fn find(name: &str, version: Option<&str>) -> Result<PackageEntry, String> {
    let idx = load_index()?;
    let matching: Vec<PackageEntry> = idx.packages
        .into_iter()
        .filter(|p| p.name == name)
        .collect();
    if matching.is_empty() {
        return Err(format!(
            "package `{}` not found in registry. Run `asterpkg search` to list.",
            name
        ));
    }
    if let Some(v) = version {
        return matching.into_iter()
            .find(|p| p.version == v)
            .ok_or_else(|| format!("package `{}` v{} not found", name, v));
    }
    let mut sorted = matching;
    sorted.sort_by(|a, b| compare_versions(&b.version, &a.version));
    Ok(sorted.into_iter().next().unwrap())
}

pub fn package_dir(entry: &PackageEntry) -> Result<PathBuf, String> {
    Ok(registry_root()?.join("packages").join(&entry.path))
}

pub fn add_dependency(
    project_dir: &Path,
    entry: &PackageEntry,
    cache_rel: &str,
) -> Result<(), String> {
    let manifest_path = project_dir.join("aster.toml");
    let content = fs::read_to_string(&manifest_path)
        .map_err(|e| format!("read {}: {}", display_path(&manifest_path), e))?;
    let mut value: toml::Value = toml::from_str(&content)
        .map_err(|e| format!("parse aster.toml: {}", e))?;

    let table = value
        .as_table_mut()
        .ok_or_else(|| "aster.toml root is not a table".to_string())?;

    let deps_value = table
        .entry("dependencies".to_string())
        .or_insert_with(|| toml::Value::Table(toml::Table::new()));
    let deps_table = deps_value
        .as_table_mut()
        .ok_or_else(|| "[dependencies] is not a table".to_string())?;

    let mut dep = toml::Table::new();
    dep.insert("path".to_string(), toml::Value::String(cache_rel.to_string()));
    deps_table.insert(entry.name.clone(), toml::Value::Table(dep));

    let new_content = toml::to_string_pretty(&value)
        .map_err(|e| format!("serialize aster.toml: {}", e))?;
    fs::write(&manifest_path, new_content)
        .map_err(|e| format!("write {}: {}", display_path(&manifest_path), e))?;
    Ok(())
}

fn load_index() -> Result<Index, String> {
    let path = registry_root()?.join("index.json");
    if !path.exists() {
        return Ok(Index::default());
    }
    let content = fs::read_to_string(&path)
        .map_err(|e| format!("read {}: {}", display_path(&path), e))?;
    serde_json::from_str(&content)
        .map_err(|e| format!("parse {}: {}", display_path(&path), e))
}

fn save_index(idx: &Index) -> Result<(), String> {
    let root = registry_root()?;
    fs::create_dir_all(&root)
        .map_err(|e| format!("create {}: {}", display_path(&root), e))?;
    let path = root.join("index.json");
    let content = serde_json::to_string_pretty(idx)
        .map_err(|e| format!("serialize index: {}", e))?;
    fs::write(&path, format!("{}\n", content))
        .map_err(|e| format!("write {}: {}", display_path(&path), e))?;
    Ok(())
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    if !src.exists() {
        return Ok(());
    }
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let path = entry.path();
        let target = dst.join(entry.file_name());
        if path.is_file() {
            fs::copy(&path, &target)?;
        } else if path.is_dir() {
            copy_dir_recursive(&path, &target)?;
        }
    }
    Ok(())
}

fn read_description(project_dir: &Path) -> String {
    let readme = project_dir.join("README.md");
    if let Ok(content) = fs::read_to_string(&readme) {
        for line in content.lines() {
            let trimmed = line.trim().trim_start_matches('#').trim();
            if !trimmed.is_empty() {
                return trimmed.chars().take(80).collect();
            }
        }
    }
    String::new()
}

fn compare_versions(a: &str, b: &str) -> Ordering {
    let pa: Vec<u64> = a.split('.').filter_map(|s| s.parse().ok()).collect();
    let pb: Vec<u64> = b.split('.').filter_map(|s| s.parse().ok()).collect();
    for i in 0..pa.len().max(pb.len()) {
        let va = pa.get(i).copied().unwrap_or(0);
        let vb = pb.get(i).copied().unwrap_or(0);
        match va.cmp(&vb) {
            Ordering::Equal => continue,
            ord => return ord,
        }
    }
    a.cmp(b)
}