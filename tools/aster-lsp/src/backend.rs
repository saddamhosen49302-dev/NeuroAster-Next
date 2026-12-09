//! Backend — tower-lsp LanguageServer impl with diagnostics + formatting
//! + hover + go-to-definition.

use dashmap::DashMap;
use tower_lsp::jsonrpc::Result;
use tower_lsp::lsp_types::{
    CompletionParams, CompletionResponse,
    DidChangeTextDocumentParams, DidCloseTextDocumentParams, DidOpenTextDocumentParams,
    DocumentFormattingParams, GotoDefinitionParams, GotoDefinitionResponse, Hover,
    HoverContents, HoverParams, HoverProviderCapability, InitializeParams,
    InitializeResult, InitializedParams, MarkupContent, MarkupKind,
    MessageType, OneOf, ServerCapabilities, ServerInfo, TextDocumentSyncCapability,
    TextDocumentSyncKind, TextEdit, Url,
};
use tower_lsp::{Client, LanguageServer};

use crate::diagnostics::check_content;
use crate::formatting::format_content;
use crate::goto_def::location_at;
use crate::hover::hover_at;
use crate::position::byte_to_position;
use crate::signature::signature_help;
use tower_lsp::lsp_types::{SignatureHelp, SignatureHelpParams};

pub struct Backend {
    client: Client,
    docs: DashMap<Url, String>,
}

impl Backend {
    pub fn new(client: Client) -> Self {
        Self { client, docs: DashMap::new() }
    }

    async fn analyze_and_publish(&self, uri: Url, content: String) {
        let diags = check_content(&content);
        self.client.publish_diagnostics(uri, diags, None).await;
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
            capabilities: ServerCapabilities {
                text_document_sync: Some(TextDocumentSyncCapability::Kind(
                    TextDocumentSyncKind::FULL,
                )),
                document_formatting_provider: Some(OneOf::Left(true)),
                hover_provider: Some(HoverProviderCapability::Simple(true)),
                definition_provider: Some(OneOf::Left(true)),
                completion_provider: Some(tower_lsp::lsp_types::CompletionOptions {
                    trigger_characters: Some(vec!['.'.to_string(), ':'.to_string()]),
                    ..Default::default()
                }),
                signature_help_provider: Some(tower_lsp::lsp_types::SignatureHelpOptions {
                    trigger_characters: Some(vec!['('.to_string(), ','.to_string()]),
                    retrigger_characters: Some(vec![','.to_string()]),
                    ..Default::default()
                }),
                ..Default::default()
            },
        })
    }

    async fn initialized(&self, _: InitializedParams) {
        self.client
            .log_message(
                MessageType::INFO,
                "aster-lsp ready (diagnostics + formatting + hover + goto-def)",
            )
            .await;
    }

    async fn shutdown(&self) -> Result<()> {
        Ok(())
    }

    async fn did_open(&self, params: DidOpenTextDocumentParams) {
        let uri = params.text_document.uri;
        let text = params.text_document.text;
        self.docs.insert(uri.clone(), text.clone());
        self.analyze_and_publish(uri, text).await;
    }

    async fn did_change(&self, params: DidChangeTextDocumentParams) {
        let uri = params.text_document.uri;
        if let Some(change) = params.content_changes.into_iter().last() {
            self.docs.insert(uri.clone(), change.text.clone());
            self.analyze_and_publish(uri, change.text).await;
        }
    }

    async fn did_close(&self, params: DidCloseTextDocumentParams) {
        let uri = params.text_document.uri;
        self.docs.remove(&uri);
        self.client.publish_diagnostics(uri, Vec::new(), None).await;
    }

    async fn formatting(
        &self,
        params: DocumentFormattingParams,
    ) -> Result<Option<Vec<TextEdit>>> {
        let uri = params.text_document.uri;
        match self.docs.get(&uri) {
            Some(content) => Ok(format_content(&content)),
            None => Ok(None),
        }
    }

    async fn hover(&self, params: HoverParams) -> Result<Option<Hover>> {
        let uri = params.text_document_position_params.text_document.uri;
        let pos = params.text_document_position_params.position;
        let content = match self.docs.get(&uri) {
            Some(c) => c.clone(),
            None => return Ok(None),
        };
        // LSP Position (line, UTF-16 char) -> byte offset. For our small
        // files with ASCII content, character == byte on the same line.
        let mut byte_offset = 0usize;
        let mut cur_line = 0u32;
        let mut cur_char = 0u32;
        for (i, c) in content.char_indices() {
            if cur_line == pos.line && cur_char >= pos.character {
                byte_offset = i;
                break;
            }
            if cur_line > pos.line {
                byte_offset = i;
                break;
            }
            if c == '\n' {
                cur_line += 1;
                cur_char = 0;
            } else {
                cur_char += c.len_utf16() as u32;
            }
            byte_offset = i + c.len_utf8();
        }
        match hover_at(&content, byte_offset) {
            Some((md, s, e)) => {
                let start = byte_to_position(&content, s);
                let end = byte_to_position(&content, e);
                Ok(Some(Hover {
                    contents: HoverContents::Markup(MarkupContent {
                        kind: MarkupKind::Markdown,
                        value: md,
                    }),
                    range: Some(tower_lsp::lsp_types::Range { start, end }),
                }))
            }
            None => Ok(None),
        }
    }

    async fn completion(&self, params: CompletionParams) -> Result<Option<CompletionResponse>> {
        let uri = params.text_document_position.text_document.uri;
        let pos = params.text_document_position.position;
        let content = match self.docs.get(&uri) {
            Some(c) => c.clone(),
            None => return Ok(None),
        };
        let byte_offset = position_to_byte(&content, pos.line, pos.character);
        let items = crate::autocomplete::completions_at(&content, byte_offset);
        Ok(Some(CompletionResponse::Array(items)))
    }

    async fn signature_help(&self, params: SignatureHelpParams) -> Result<Option<SignatureHelp>> {
        let uri = params.text_document_position_params.text_document.uri;
        let pos = params.text_document_position_params.position;
        let content = match self.docs.get(&uri) {
            Some(c) => c.clone(),
            None => return Ok(None),
        };
        let byte_offset = position_to_byte(&content, pos.line, pos.character);
        Ok(signature_help(&content, byte_offset))
    }

    async fn goto_definition(
        &self,
        params: GotoDefinitionParams,
    ) -> Result<Option<GotoDefinitionResponse>> {
        let uri = params.text_document_position_params.text_document.uri;
        let pos = params.text_document_position_params.position;
        let content = match self.docs.get(&uri) {
            Some(c) => c.clone(),
            None => return Ok(None),
        };
        // Same byte-offset computation as hover.
        let mut byte_offset = 0usize;
        let mut cur_line = 0u32;
        let mut cur_char = 0u32;
        for (i, c) in content.char_indices() {
            if cur_line == pos.line && cur_char >= pos.character {
                byte_offset = i;
                break;
            }
            if cur_line > pos.line {
                byte_offset = i;
                break;
            }
            if c == '\n' {
                cur_line += 1;
                cur_char = 0;
            } else {
                cur_char += c.len_utf16() as u32;
            }
            byte_offset = i + c.len_utf8();
        }
        match location_at(&content, byte_offset, &uri) {
            Some(loc) => Ok(Some(GotoDefinitionResponse::Scalar(loc))),
            None => Ok(None),
        }
    }
}

fn position_to_byte(content: &str, line: u32, character: u32) -> usize {
    let mut cur_line = 0u32;
    let mut cur_char = 0u32;
    let mut offset = 0usize;
    for (i, c) in content.char_indices() {
        if cur_line == line && cur_char >= character {
            return i;
        }
        if cur_line > line {
            return i;
        }
        if c == '\n' {
            cur_line += 1;
            cur_char = 0;
        } else {
            cur_char += c.len_utf16() as u32;
        }
        offset = i + c.len_utf8();
    }
    offset
}