//! WebAssembly text (.wat) -> binary (.wasm) via wat2wasm.
#![allow(missing_docs)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn wat_to_wasm(wat_src: &str, wasm_out: &Path) -> Result<(), String> {
    if which("wat2wasm").is_none() {
        return Err(
            "wat2wasm not found in PATH\n  \
             install: pacman -S mingw-w64-ucrt-x86_64-wabt (MSYS2)\n  \
             or:      winget install WebAssembly.WABT"
                .into(),
        );
    }

    let tmp_root = std::env::temp_dir().join(format!("aster_wasm_{}", std::process::id()));
    if tmp_root.exists() {
        fs::remove_dir_all(&tmp_root).ok();
    }
    fs::create_dir_all(&tmp_root).map_err(|e| format!("cannot create temp dir: {}", e))?;
    let wat_path = tmp_root.join("aster.wat");
    fs::write(&wat_path, wat_src).map_err(|e| format!("cannot write .wat: {}", e))?;

    let output = Command::new("wat2wasm")
        .arg(&wat_path)
        .arg("-o")
        .arg(wasm_out)
        .output()
        .map_err(|e| format!("failed to spawn wat2wasm: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        fs::remove_dir_all(&tmp_root).ok();
        return Err(format!("wat2wasm failed:\n{}\n{}", stderr, stdout));
    }

    fs::remove_dir_all(&tmp_root).ok();
    Ok(())
}

fn which(name: &str) -> Option<PathBuf> {
    let exts: Vec<&str> = if cfg!(windows) { vec!["", ".exe", ".bat", ".cmd"] } else { vec![""] };
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        for ext in &exts {
            let full = dir.join(format!("{}{}", name, ext));
            if full.is_file() { return Some(full); }
        }
    }
    None
}
