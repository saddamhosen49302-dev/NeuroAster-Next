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
mod manifest;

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

fn cmd_new(_args: &[String]) -> ExitCode {
    eprintln!("error: `asterpkg new` not yet implemented (v0.1 scaffold)");
    ExitCode::from(1)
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
    eprintln!("error: `asterpkg run` not yet implemented (v0.1 scaffold)");
    ExitCode::from(1)
}
