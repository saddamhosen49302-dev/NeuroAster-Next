//! `aster.lock` — record the resolved dependency graph.
//!
//! v0.1 format: JSON with version + package list (name + source path).
//! Rewritten on every successful `asterpkg build`. Later `--locked` flag
//! will fail if the lock would change.

use std::fs;
use std::path::Path;

use crate::dep_graph::DepGraph;

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Lockfile {
    pub version: u32,
    pub packages: Vec<LockPackage>,
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct LockPackage {
    pub name: String,
    pub source: String,
}

pub fn write(project_dir: &Path, graph: &DepGraph) -> Result<(), String> {
    let mut packages: Vec<LockPackage> = graph
        .nodes
        .iter()
        .map(|n| LockPackage {
            name: n.name.clone(),
            source: strip_ext_prefix(&n.source.display().to_string()),
        })
        .collect();
    packages.sort_by(|a, b| a.name.cmp(&b.name));

    let lf = Lockfile {
        version: 1,
        packages,
    };
    let json = serde_json::to_string_pretty(&lf)
        .map_err(|e| format!("serialize aster.lock: {}", e))?;
    let path = project_dir.join("aster.lock");
    fs::write(&path, format!("{}\n", json))
        .map_err(|e| format!("write {}: {}", path.display(), e))?;
    Ok(())
}

fn strip_ext_prefix(s: &str) -> String {
    s.strip_prefix(r"\\?\").unwrap_or(s).to_string()
}
