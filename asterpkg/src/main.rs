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
    eprintln!("  build [--target <name>]  build (default: host)");
    eprintln!("  run   [--target <name>]  build + run (default: host)");
    eprintln!("  flash --target <name>    flash built .elf to target (stm32f4)");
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