//! aster-lsp — LSP server for the Aster language.
//!
//! Session 1: skeleton only (initialize, initialized, shutdown).
//! Diagnostics + formatting arrive in session 2 per docs/LSP_design.md.

#[allow(dead_code)]
mod safety_and_stdlib;
use tower_lsp::LspService;
use tower_lsp::Server;

mod autocomplete;
mod backend;
mod diagnostics;
mod formatting;
mod goto_def;
mod builtins;
mod hover;
mod position;
mod signature;

use backend::Backend;

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("usage: aster-lsp [--help] [--version]");
        println!();
        println!("Aster language server (LSP over stdio).");
        println!();
        println!("Normally launched by an editor (VSCode, Neovim, etc.), not");
        println!("invoked by hand. Configure your editor's LSP client to run");
        println!("`aster-lsp` for `.ast` files.");
        return;
    }

    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("aster-lsp {}", env!("CARGO_PKG_VERSION"));
        return;
    }

    let stdin = tokio::io::stdin();
    let stdout = tokio::io::stdout();

    let (service, socket) = LspService::new(Backend::new);
    Server::new(stdin, stdout, socket).serve(service).await;
}

