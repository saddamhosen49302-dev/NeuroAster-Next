//! `asterpkg` — Aster package manager (v0.1 scaffold).
//!
//! Commands:
//!   asterpkg new <name>   scaffold a package (not yet implemented)
//!   asterpkg build        build (not yet implemented)
//!   asterpkg run          build + run (not yet implemented)
//!
//! This session ships the manifest parser; build/run land next session.

mod build;
mod dep_graph;
mod lock;
mod manifest;
mod registry;
mod scaffold;

use std::env;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        print_usage();
        return ExitCode::from(1);
    }
    match args[0].as_str() {
        "new" => cmd_new(&args[1..]),
        "build" => cmd_build(&args[1..]),
        "run" => cmd_run(&args[1..]),
        "flash" => cmd_flash(&args[1..]),
        "publish" => cmd_publish(&args[1..]),
        "add" => cmd_add(&args[1..]),
        "search" => cmd_search(&args[1..]),
        "-h" | "--help" | "help" => {
            print_usage();
            ExitCode::SUCCESS
        }
        other => {
            eprintln!("error: unknown command `{}`", other);
            print_usage();
            ExitCode::from(1)
        }
    }
}

fn print_usage() {
    eprintln!("usage: asterpkg <command> [args]");
    eprintln!();
    eprintln!("commands:");
    eprintln!("  new <name>    scaffold a new Aster package");
    eprintln!("  build [--target <name>]  build (host | stm32f4 | avr-elf)");
    eprintln!("  run   [--target <name>]  build + run (default: host)");
    eprintln!("  flash --target <name>    flash built .elf to target (stm32f4)");
    eprintln!("  publish                 publish current package to registry");
    eprintln!("  add <name>[@version]    add a registry dependency");
    eprintln!("  search [query]          search registry");
}

fn cmd_new(args: &[String]) -> ExitCode {
    let name = match args.first() {
        Some(n) => n.as_str(),
        None => {
            eprintln!("error: `asterpkg new` requires a package name");
            eprintln!("usage: asterpkg new <name>");
            return ExitCode::from(1);
        }
    };
    let cwd = match std::env::current_dir() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("error: cannot determine current directory: {}", e);
            return ExitCode::from(1);
        }
    };
    match scaffold::new_project(name, &cwd) {
        Ok(()) => {
            println!("created package `{}` at ./{}/", name, name);
            println!("  next: cd {} && asterpkg build", name);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {}", e);
            ExitCode::from(1)
        }
    }
}

fn parse_target_arg(args: &[String]) -> &str {
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--target" && i + 1 < args.len() {
            return &args[i + 1];
        }
        i += 1;
    }
    "host"
}

fn cmd_build(args: &[String]) -> ExitCode {
    let target = parse_target_arg(args);
    let project_dir = match std::env::current_dir() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("error: cannot determine current directory: {}", e);
            return ExitCode::from(1);
        }
    };
    match build::build(&project_dir, target) {
        Ok(exe) => {
            println!("success: {}", exe.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {}", e);
            ExitCode::from(1)
        }
    }
}

fn cmd_run(args: &[String]) -> ExitCode {
    let target = parse_target_arg(args);
    let project_dir = match std::env::current_dir() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("error: cannot determine current directory: {}", e);
            return ExitCode::from(1);
        }
    };
    let exe = match build::build(&project_dir, target) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: build failed: {}", e);
            return ExitCode::from(1);
        }
    };
    println!();
    println!("--- running {} ---", build::display_path(&exe));
    let status = match std::process::Command::new(&exe).status() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: failed to run {}: {}", build::display_path(&exe), e);
            return ExitCode::from(1);
        }
    };
    ExitCode::from(status.code().unwrap_or(1) as u8)
}

fn cmd_flash(args: &[String]) -> ExitCode {
    let target = parse_target_arg(args);
    if target != "stm32f4" {
        eprintln!("error: flash only supports --target stm32f4 (got: {})", target);
        return ExitCode::from(1);
    }

    let project_dir = match std::env::current_dir() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("error: cannot determine current directory: {}", e);
            return ExitCode::from(1);
        }
    };

    let manifest_path = project_dir.join("aster.toml");
    let manifest = match crate::manifest::parse_file(&manifest_path) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("error: {}", e);
            return ExitCode::from(1);
        }
    };

    let elf = project_dir.join(format!("{}.elf", manifest.package.name));
    if !elf.exists() {
        eprintln!("error: {} not found. Run `asterpkg build --target stm32f4` first.", elf.display());
        return ExitCode::from(1);
    }

    // Find openocd
    let openocd = which_exe("openocd");
    let openocd = match openocd {
        Some(p) => p,
        None => {
            eprintln!("error: openocd not found in PATH.");
            eprintln!();
            eprintln!("Install OpenOCD:");
            eprintln!("  https://github.com/openocd-org/openocd/releases");
            eprintln!("  Extract and add bin/ to PATH");
            eprintln!();
            eprintln!("Alternatively, flash manually via ST-Link:");
            eprintln!("  st-flash write <elf>.bin 0x08000000");
            return ExitCode::from(1);
        }
    };

    println!("flashing: {}", crate::build::display_path(&elf));
    println!("using openocd: {}", crate::build::display_path(&openocd));

    let status = std::process::Command::new(&openocd)
        .args(["-f", "board/stm32f4discovery.cfg"])
        .arg("-c")
        .arg(format!("program {} verify reset exit", elf.display()))
        .status();

    match status {
        Ok(s) if s.success() => {
            println!("success: flashed {} to STM32F4", crate::build::display_path(&elf));
            ExitCode::SUCCESS
        }
        Ok(s) => {
            eprintln!("error: openocd exited with code {:?}", s.code());
            ExitCode::from(1)
        }
        Err(e) => {
            eprintln!("error: failed to run openocd: {}", e);
            ExitCode::from(1)
        }
    }
}

fn which_exe(name: &str) -> Option<std::path::PathBuf> {
    let exts: Vec<&str> = if cfg!(windows) { vec!["", ".exe", ".bat", ".cmd"] } else { vec![""] };
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        for ext in &exts {
            let full = dir.join(format!("{}{}", name, ext));
            if full.is_file() {
                return Some(full);
            }
        }
    }
    None
}
fn cmd_publish(_args: &[String]) -> ExitCode {
    let project_dir = match std::env::current_dir() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("error: cannot determine current directory: {}", e);
            return ExitCode::from(1);
        }
    };
    match crate::registry::publish(&project_dir) {
        Ok(entry) => {
            println!("published {} v{}", entry.name, entry.version);
            println!("  registry path: {}", entry.path);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {}", e);
            ExitCode::from(1)
        }
    }
}

fn cmd_add(args: &[String]) -> ExitCode {
    if args.is_empty() {
        eprintln!("error: `asterpkg add` requires a package name");
        eprintln!("usage: asterpkg add <name>[@version]");
        return ExitCode::from(1);
    }
    let spec = &args[0];
    let (name, version) = match spec.split_once('@') {
        Some((n, v)) => (n, Some(v)),
        None => (spec.as_str(), None),
    };
    let project_dir = match std::env::current_dir() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("error: cannot determine current directory: {}", e);
            return ExitCode::from(1);
        }
    };
    let entry = match crate::registry::find(name, version) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("error: {}", e);
            return ExitCode::from(1);
        }
    };
    let cache_rel = format!(".asterpkg/registry-cache/{}-{}", entry.name, entry.version);
    let cache_abs = project_dir.join(&cache_rel);
    if cache_abs.exists() {
        println!("cache already present: {}", crate::build::display_path(&cache_abs));
    } else {
        let src = match crate::registry::package_dir(&entry) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("error: {}", e);
                return ExitCode::from(1);
            }
        };
        if let Err(e) = copy_tree(&src, &cache_abs) {
            eprintln!("error: cannot materialize into cache: {}", e);
            return ExitCode::from(1);
        }
        println!(
            "materialized {} v{} into {}",
            entry.name,
            entry.version,
            crate::build::display_path(&cache_abs)
        );
    }
    if let Err(e) = crate::registry::add_dependency(&project_dir, &entry, &cache_rel) {
        eprintln!("error: {}", e);
        return ExitCode::from(1);
    }
    println!("added `{}` to aster.toml", entry.name);
    ExitCode::SUCCESS
}

fn cmd_search(args: &[String]) -> ExitCode {
    let query = args.first().map(|s| s.as_str()).unwrap_or("");
    match crate::registry::search(query) {
        Ok(list) => {
            if list.is_empty() {
                if query.is_empty() {
                    println!("registry is empty - no packages published yet");
                } else {
                    println!("no packages match \"{}\"", query);
                }
                return ExitCode::SUCCESS;
            }
            println!("{:<24} {:<10} DESCRIPTION", "NAME", "VERSION");
            for p in &list {
                println!("{:<24} {:<10} {}", p.name, p.version, p.description);
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {}", e);
            ExitCode::from(1)
        }
    }
}

fn copy_tree(src: &std::path::Path, dst: &std::path::Path) -> std::io::Result<()> {
    if src.is_file() {
        if let Some(p) = dst.parent() {
            std::fs::create_dir_all(p)?;
        }
        std::fs::copy(src, dst)?;
        return Ok(());
    }
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        copy_tree(&entry.path(), &dst.join(entry.file_name()))?;
    }
    Ok(())
}