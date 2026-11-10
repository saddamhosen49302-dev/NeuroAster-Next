//! `aster.toml` manifest parser (v0.1).
//!
//! Supports:
//!   [package]  name, version, authors
//!   [entry]    main (default "src/main.ast")
//!   [dependencies]  each = { path = "..." }

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

#[derive(Debug, serde::Deserialize)]
pub struct Manifest {
    pub package: Package,
    #[serde(default)]
    pub entry: Entry,
    #[serde(default)]
    pub dependencies: BTreeMap<String, Dependency>,
}

#[derive(Debug, serde::Deserialize)]
pub struct Package {
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub authors: Vec<String>,
}

#[derive(Debug, serde::Deserialize)]
pub struct Entry {
    #[serde(default = "default_main")]
    pub main: String,
}

fn default_main() -> String {
    "src/main.ast".into()
}

impl Default for Entry {
    fn default() -> Self {
        Entry { main: default_main() }
    }
}

#[derive(Debug, serde::Deserialize)]
pub struct Dependency {
    pub path: String,
}

pub fn parse_file(path: &Path) -> Result<Manifest, String> {
    let content = fs::read_to_string(path)
        .map_err(|e| format!("cannot read {}: {}", path.display(), e))?;
    parse_str(&content).map_err(|e| format!("parse error in {}: {}", path.display(), e))
}

pub fn parse_str(content: &str) -> Result<Manifest, String> {
    toml::from_str(content).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_minimal() {
        let src = "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n";
        let m = parse_str(src).expect("parse");
        assert_eq!(m.package.name, "demo");
        assert_eq!(m.package.version, "0.1.0");
        assert_eq!(m.entry.main, "src/main.ast");
        assert!(m.dependencies.is_empty());
    }

    #[test]
    fn parse_with_authors_and_entry() {
        let src = r#"
[package]
name = "demo"
version = "0.1.0"
authors = ["Alice", "Bob"]

[entry]
main = "src/alt_main.ast"
"#;
        let m = parse_str(src).expect("parse");
        assert_eq!(m.package.authors, vec!["Alice", "Bob"]);
        assert_eq!(m.entry.main, "src/alt_main.ast");
    }

    #[test]
    fn parse_with_path_deps() {
        let src = r#"
[package]
name = "demo"
version = "0.1.0"

[dependencies]
helper = { path = "../helper" }
math   = { path = "../math" }
"#;
        let m = parse_str(src).expect("parse");
        assert_eq!(m.dependencies.len(), 2);
        assert_eq!(m.dependencies["helper"].path, "../helper");
        assert_eq!(m.dependencies["math"].path, "../math");
    }

    #[test]
    fn parse_rejects_missing_package() {
        let src = "[dependencies]\nfoo = { path = \"x\" }\n";
        assert!(parse_str(src).is_err());
    }

    #[test]
    fn parse_rejects_dep_without_path() {
        let src = r#"
[package]
name = "demo"
version = "0.1.0"

[dependencies]
broken = { git = "https://example.com/x" }
"#;
        assert!(parse_str(src).is_err());
    }
}
