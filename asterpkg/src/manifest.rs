//! `aster.toml` manifest parser (v0.2).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, serde::Deserialize)]
pub struct BindgenSpec {
    pub header: String,
    #[serde(default)]
    pub out: Option<String>,
    #[serde(default)]
    pub lib: Option<String>,
    #[serde(default)]
    pub clang: bool,
}

#[derive(Debug, serde::Deserialize)]
pub struct Manifest {
    pub package: Package,
    #[serde(default)]
    pub entry: Entry,
    #[serde(default)]
    pub dependencies: BTreeMap<String, Dependency>,
    #[serde(default)]
    pub bindgen: BTreeMap<String, BindgenSpec>,
}

#[derive(Debug, serde::Deserialize)]
#[allow(dead_code)] // version/authors read by tests only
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

fn default_main() -> String { "src/main.ast".into() }

impl Default for Entry {
    fn default() -> Self { Entry { main: default_main() } }
}

#[derive(Debug, serde::Deserialize)]
#[serde(untagged)]
pub enum Dependency {
    Ffi { lib: String, header: String },
    LibOnly { lib: String },
    Path { path: String },
}

impl Dependency {
    pub fn path(&self) -> Option<&str> {
        match self {
            Dependency::Path { path } => Some(path),
            _ => None,
        }
    }
    pub fn ffi(&self) -> Option<(&str, Option<&str>)> {
        match self {
            Dependency::Ffi { lib, header } => Some((lib, Some(header))),
            Dependency::LibOnly { lib } => Some((lib, None)),
            _ => None,
        }
    }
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
    }
    #[test]
    fn parse_with_path_deps() {
        let src = "[package]\nname = \"d\"\nversion = \"0.1\"\n\n[dependencies]\nh = { path = \"../h\" }\n";
        let m = parse_str(src).expect("parse");
        assert_eq!(m.dependencies["h"].path(), Some("../h"));
    }
    #[test]
    fn parse_with_ffi_deps() {
        let src = "[package]\nname = \"d\"\nversion = \"0.1\"\n\n[dependencies]\nv = { lib = \"libvec.a\", header = \"vec.ast\" }\n";
        let m = parse_str(src).expect("parse");
        let (lib, h) = m.dependencies["v"].ffi().expect("ffi");
        assert_eq!(lib, "libvec.a");
        assert_eq!(h, Some("vec.ast"));
    }
    #[test]
    fn parse_with_lib_only() {
        let src = "[package]\nname = \"d\"\nversion = \"0.1\"\n\n[dependencies]\ns = { lib = \"-lsqlite3\" }\n";
        let m = parse_str(src).expect("parse");
        let (lib, h) = m.dependencies["s"].ffi().expect("ffi");
        assert_eq!(lib, "-lsqlite3");
        assert!(h.is_none());
    }
}