//! `asterpkg new <name>` — scaffold a package.

use std::fs;
use std::path::Path;

pub fn new_project(name: &str, parent: &Path) -> Result<(), String> {
    if name.is_empty() {
        return Err("package name cannot be empty".into());
    }
    let first = name.chars().next().unwrap();
    if !first.is_ascii_alphabetic() {
        return Err(format!("package name `{}` must start with a letter", name));
    }
    if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err(format!(
            "package name `{}` may only contain a-z, A-Z, 0-9, `-`, `_`",
            name
        ));
    }

    let root = parent.join(name);
    if root.exists() {
        return Err(format!("directory `{}` already exists", root.display()));
    }
    fs::create_dir_all(root.join("src"))
        .map_err(|e| format!("cannot create `{}`: {}", root.join("src").display(), e))?;

    let manifest = format!(
        r#"[package]
name = "{name}"
version = "0.1.0"
authors = []

# add dependencies like:
# helper = {{ path = "../helper" }}
"#,
        name = name
    );
    fs::write(root.join("aster.toml"), manifest)
        .map_err(|e| format!("cannot write aster.toml: {}", e))?;

    let main_ast = "fn main() -> int {\n    print_int(42);\n    return 0;\n}\n";
    fs::write(root.join("src").join("main.ast"), main_ast)
        .map_err(|e| format!("cannot write src/main.ast: {}", e))?;

    let lib_ast = "// public API for dependency consumers\n";
    fs::write(root.join("src").join("lib.ast"), lib_ast)
        .map_err(|e| format!("cannot write src/lib.ast: {}", e))?;

    let gitignore = "aster_modules/\n.asterpkg/\n*.exe\naster.lock\n";
    fs::write(root.join(".gitignore"), gitignore)
        .map_err(|e| format!("cannot write .gitignore: {}", e))?;

    Ok(())
}
