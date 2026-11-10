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
    eprintln!("  build         build the current package");
    eprintln!("  run           build then run");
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

fn cmd_build(_args: &[String]) -> ExitCode {
    let project_dir = match std::env::current_dir() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("error: cannot determine current directory: {}", e);
            return ExitCode::from(1);
        }
    };
    match build::build(&project_dir) {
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

fn cmd_run(_args: &[String]) -> ExitCode {
    let project_dir = match std::env::current_dir() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("error: cannot determine current directory: {}", e);
            return ExitCode::from(1);
        }
    };
    let exe = match build::build(&project_dir) {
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
