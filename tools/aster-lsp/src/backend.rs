//! Backend — tower-lsp LanguageServer trait implementation.
//!
//! Session 1 scope: initialize, initialized, shutdown.
//! No request handlers yet (diagnostics + formatting arrive in session 2).

use tower_lsp::jsonrpc::Result;
use tower_lsp::lsp_types::{
    InitializeParams, InitializeResult, InitializedParams, MessageType,
    ServerCapabilities, ServerInfo,
};
use tower_lsp::{Client, LanguageServer};

pub struct Backend {
    client: Client,
}

impl Backend {
    pub fn new(client: Client) -> Self {
        Self { client }
    }
}

#[tower_lsp::async_trait]
impl LanguageServer for Backend {
    async fn initialize(&self, _: InitializeParams) -> Result<InitializeResult> {
        Ok(InitializeResult {
            server_info: Some(ServerInfo {
                name: "aster-lsp".to_string(),
                version: Some(env!("CARGO_PKG_VERSION").to_string()),
            }),
            capabilities: ServerCapabilities::default(),
            ..Default::default()
        })
    }

    async fn initialized(&self, _: InitializedParams) {
        self.client
            .log_message(MessageType::INFO, "aster-lsp ready (session 1 skeleton)")
            .await;
    }

    async fn shutdown(&self) -> Result<()> {
        Ok(())
    }
}
