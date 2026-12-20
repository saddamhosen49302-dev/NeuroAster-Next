use dashmap::DashMap;
use std::process::Command;
use tower_lsp::jsonrpc::Result;
use tower_lsp::lsp_types::*;
use tower_lsp::{Client, LanguageServer};

fn pos_to_byte_offset(src: &str, pos: Position) -> usize {
    let mut line_idx: u32 = 0;
    let mut line_start: usize = 0;
    for line in src.split_inclusive('\n') {
        if line_idx == pos.line {
            let mut utf16_seen: u32 = 0;
            let mut byte_in_line: usize = 0;
            for ch in line.chars() {
                if ch == '\n' {
                    break;
                }
                if utf16_seen >= pos.character {
                    break;
                }
                utf16_seen += ch.len_utf16() as u32;
                byte_in_line += ch.len_utf8();
            }
            return line_start + byte_in_line;
        }
        line_start += line.len();
        line_idx += 1;
    }
    src.len()
}
pub struct DocumentState {
    pub text: String,
    pub version: i32,
}

pub struct AsterBackend {
    pub client: Client,
    pub documents: DashMap<Url, DocumentState>,
    pub active_board: DashMap<String, String>,
}

#[tower_lsp::async_trait]
impl LanguageServer for AsterBackend {
    async fn initialize(&self, params: InitializeParams) -> Result<InitializeResult> {
        let board = params
            .initialization_options
            .as_ref()
            .and_then(|v| v.get("board"))
            .and_then(|v| v.as_str())
            .unwrap_or("native")
            .to_string();
        self.active_board.insert("target".to_string(), board);

        Ok(InitializeResult {
            capabilities: ServerCapabilities {
                text_document_sync: Some(TextDocumentSyncCapability::Kind(
                    TextDocumentSyncKind::FULL,
                )),
                completion_provider: Some(CompletionOptions {
                    trigger_characters: Some(vec![":".into(), ".".into()]),
                    ..Default::default()
                }),
                hover_provider: Some(HoverProviderCapability::Simple(true)),
                definition_provider: Some(OneOf::Left(true)),
                signature_help_provider: Some(SignatureHelpOptions {
                    trigger_characters: Some(vec!["(".into(), ",".into()]),
                    ..Default::default()
                }),
                document_formatting_provider: Some(OneOf::Left(true)),
..Default::default()
            },
            server_info: Some(ServerInfo {
                name: "aster-lsp".to_string(),
                version: Some("0.1.0".to_string()),
            }),
        })
    }

    async fn initialized(&self, _: InitializedParams) {
        let board = self
            .active_board
            .get("target")
            .map(|b| b.clone())
            .unwrap_or_else(|| "native".to_string());
        self.client
            .log_message(
                MessageType::INFO,
                format!("Aster LSP ready (target: {})", board),
            )
            .await;
    }

    async fn did_open(&self, params: DidOpenTextDocumentParams) {
        let uri = params.text_document.uri;
        let text = params.text_document.text;
        let version = params.text_document.version;
        self.documents.insert(
            uri.clone(),
            DocumentState {
                text: text.clone(),
                version,
            },
        );
        self.analyze_and_publish(uri, &text, version).await;
    }

    async fn did_change(&self, params: DidChangeTextDocumentParams) {
        let uri = params.text_document.uri;
        let version = params.text_document.version;
        if let Some(change) = params.content_changes.into_iter().last() {
            self.documents.insert(
                uri.clone(),
                DocumentState {
                    text: change.text.clone(),
                    version,
                },
            );
            self.analyze_and_publish(uri, &change.text, version).await;
        }
    }

    async fn completion(&self, params: CompletionParams) -> Result<Option<CompletionResponse>> {
        let uri = &params.text_document_position.text_document.uri;
        let board = self
            .active_board
            .get("target")
            .map(|b| b.clone())
            .unwrap_or_else(|| "native".to_string());

        let mut items = vec![
            CompletionItem::new_simple("fn".into(), "Function declaration (ফাংশন)".into()),
            CompletionItem::new_simple("ফাংশন".into(), "Bangla function declaration".into()),
            CompletionItem::new_simple("let".into(), "Variable binding (ধরি)".into()),
            CompletionItem::new_simple("ধরি".into(), "Bangla variable binding".into()),
            CompletionItem::new_simple("if".into(), "Conditional branch (যদি)".into()),
            CompletionItem::new_simple("যদি".into(), "Bangla conditional branch".into()),
            CompletionItem::new_simple("return".into(), "Return value (ফেরত)".into()),
            CompletionItem::new_simple("ফেরত".into(), "Bangla return value".into()),
            CompletionItem::new_simple("gfx::init_window".into(), "Initialize Raylib 2D/3D window".into()),
            CompletionItem::new_simple("math::sin".into(), "Builtin sine function".into()),
            CompletionItem::new_simple("gpio::write".into(), format!("MCU digital pin write [{}]", board)),
            CompletionItem::new_simple("onnx::run".into(), "Run ONNX inference session".into()),
            CompletionItem::new_simple("snn::step".into(), "Advance SNN timestep".into()),
        ];

        if let Some(doc) = self.documents.get(uri) {
            for line in doc.text.lines() {
                let trimmed = line.trim();
                for prefix in ["fn ", "ফাংশন ", "let ", "ধরি "] {
                    if let Some(rest) = trimmed.strip_prefix(prefix) {
                        let ident: String = rest
                            .chars()
                            .take_while(|c| c.is_alphanumeric() || *c == '_')
                            .collect();
                        if !ident.is_empty() {
                            items.push(CompletionItem::new_simple(
                                ident,
                                format!("Local symbol (v{})", doc.version),
                            ));
                        }
                    }
                }
            }
        }

        Ok(Some(CompletionResponse::Array(items)))
    }

    async fn hover(&self, params: HoverParams) -> Result<Option<Hover>> {
        let uri = &params.text_document_position_params.text_document.uri;
        let pos = params.text_document_position_params.position;
        let board = self
            .active_board
            .get("target")
            .map(|b| b.clone())
            .unwrap_or_else(|| "native".to_string());

        if let Some(doc) = self.documents.get(uri) {
            let line_text = doc.text.lines().nth(pos.line as usize).unwrap_or("");
            let info = format!(
                "**Aster Target:** `{}` | **Doc v{}** (Line {})\n```aster\n{}\n```",
                board,
                doc.version,
                pos.line + 1,
                line_text.trim()
            );
            return Ok(Some(Hover {
                contents: HoverContents::Markup(MarkupContent {
                    kind: MarkupKind::Markdown,
                    value: info,
                }),
                range: None,
            }));
        }
        Ok(None)
    }

    async fn goto_definition(
        &self,
        params: GotoDefinitionParams,
    ) -> Result<Option<GotoDefinitionResponse>> {
        let uri = params.text_document_position_params.text_document.uri;
        let pos = params.text_document_position_params.position;
        let Some(doc) = self.documents.get(&uri) else {
            return Ok(None);
        };
        let offset = pos_to_byte_offset(&doc.text, pos);
        let Some(loc) = crate::goto_def::location_at(&doc.text, offset, &uri) else {
            return Ok(None);
        };
        Ok(Some(GotoDefinitionResponse::Scalar(loc)))
    }

    async fn signature_help(
        &self,
        params: SignatureHelpParams,
    ) -> Result<Option<SignatureHelp>> {
        let uri = params.text_document_position_params.text_document.uri;
        let pos = params.text_document_position_params.position;
        let Some(doc) = self.documents.get(&uri) else {
            return Ok(None);
        };
        let offset = pos_to_byte_offset(&doc.text, pos);
        Ok(crate::signature::signature_help(&doc.text, offset))
    }

    async fn formatting(&self, params: DocumentFormattingParams) -> Result<Option<Vec<TextEdit>>> {
        let uri = params.text_document.uri;
        let Some(doc) = self.documents.get(&uri) else {
            return Ok(None);
        };
        Ok(crate::formatting::format_content(&doc.text))
    }

    async fn shutdown(&self) -> Result<()> {
        Ok(())
    }
}

impl AsterBackend {
    async fn analyze_and_publish(&self, uri: Url, source: &str, version: i32) {
        let mut diagnostics = Vec::new();
        let board = self
            .active_board
            .get("target")
            .map(|b| b.clone())
            .unwrap_or_else(|| "native".to_string());

        // অস্থায়ী ফাইলে কোড লিখে asterc দিয়ে চেক করুন (যদি PATH-এ বা target/release-এ থাকে)
        let temp_file = std::env::temp_dir().join("aster_lsp_check.aster");
        if std::fs::write(&temp_file, source).is_ok() {
            let asterc_bin = if std::path::Path::new("target/release/asterc.exe").exists() {
                "target/release/asterc.exe"
            } else {
                "asterc"
            };

            if let Ok(output) = Command::new(asterc_bin)
                .arg(&temp_file)
                .arg("--check")
                .output()
            {
                if !output.status.success() {
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    let first_err = stderr
                        .lines()
                        .find(|l| !l.trim().is_empty())
                        .unwrap_or("Aster compilation error");
                    diagnostics.push(Diagnostic {
                        range: Range::new(Position::new(0, 0), Position::new(0, 1)),
                        severity: Some(DiagnosticSeverity::ERROR),
                        source: Some("asterc".into()),
                        message: first_err.to_string(),
                        ..Default::default()
                    });
                }
            }
        }

        for (line_idx, line) in source.lines().enumerate() {
            if line.contains("panic!") && board != "native" {
                diagnostics.push(Diagnostic {
                    range: Range::new(
                        Position::new(line_idx as u32, 0),
                        Position::new(line_idx as u32, line.len() as u32),
                    ),
                    severity: Some(DiagnosticSeverity::WARNING),
                    source: Some("asterc".into()),
                    message: format!("Avoid raw panic! on MCU target '{}'", board),
                    ..Default::default()
                });
            }
        }

        self.client
            .publish_diagnostics(uri, diagnostics, Some(version))
            .await;
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pos_to_byte_offset_handles_ascii_and_eof() {
        let src = "fn main() {\n    let x = 1;\n}";
        assert_eq!(pos_to_byte_offset(src, Position::new(0, 0)), 0);
        let line1_start = src.find("let x").unwrap();
        assert_eq!(pos_to_byte_offset(src, Position::new(1, 4)), line1_start);
        assert_eq!(pos_to_byte_offset(src, Position::new(99, 0)), src.len());
    }

    #[test]
    fn pos_to_byte_offset_handles_utf16_astral() {
        let src = "// 😀 ok\n";
        let emoji_start = src.find('\u{1F600}').unwrap();
        let after_emoji = emoji_start + '\u{1F600}'.len_utf8();
        assert_eq!(pos_to_byte_offset(src, Position::new(0, 3)), emoji_start);
        assert_eq!(pos_to_byte_offset(src, Position::new(0, 5)), after_emoji);
    }
}
