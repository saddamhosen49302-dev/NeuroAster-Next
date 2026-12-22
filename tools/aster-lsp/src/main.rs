use aster_lsp::backend::AsterBackend;
use dashmap::DashMap;
use tower_lsp::{LspService, Server};

#[tokio::main]
async fn main() {
    let stdin = tokio::io::stdin();
    let stdout = tokio::io::stdout();

    let (service, socket) = LspService::new(|client| AsterBackend {
        client,
        documents: std::sync::Arc::new(DashMap::new()),
        active_board: DashMap::new(),
        diagnostic_tasks: tokio::sync::Mutex::new(std::collections::HashMap::new()),
    });

    Server::new(stdin, stdout, socket).serve(service).await;
}