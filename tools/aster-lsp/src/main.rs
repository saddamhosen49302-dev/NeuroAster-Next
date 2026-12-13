mod backend;

use backend::AsterBackend;
use dashmap::DashMap;
use tower_lsp::{LspService, Server};

#[tokio::main]
async fn main() {
    let stdin = tokio::io::stdin();
    let stdout = tokio::io::stdout();

    let (service, socket) = LspService::new(|client| AsterBackend {
        client,
        documents: DashMap::new(),
        active_board: DashMap::new(),
    });

    Server::new(stdin, stdout, socket).serve(service).await;
}
