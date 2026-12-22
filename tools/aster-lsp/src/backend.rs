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
fn line_range(line_idx: usize, line: &str) -> Range {
    let end_char = line.encode_utf16().count() as u32;
    Range::new(
        Position::new(line_idx as u32, 0),
        Position::new(line_idx as u32, end_char),
    )
}

fn extract_symbols_from_text(uri: &Url, text: &str, query: Option<&str>) -> Vec<SymbolInformation> {
    let q = query.map(|s| s.to_lowercase());
    let mut out = Vec::new();
    for (line_idx, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        let parsed = if let Some(rest) = trimmed
            .strip_prefix("fn ")
            .or_else(|| trimmed.strip_prefix("pub fn "))
            .or_else(|| trimmed.strip_prefix("async fn "))
            .or_else(|| trimmed.strip_prefix("ফাংশন "))
        {
            rest.split('(').next().map(|n| (SymbolKind::FUNCTION, n.trim()))
        } else if let Some(rest) = trimmed
            .strip_prefix("struct ")
            .or_else(|| trimmed.strip_prefix("pub struct "))
            .or_else(|| trimmed.strip_prefix("স্ট্রাক্ট "))
        {
            rest.split(|c: char| c.is_whitespace() || c == '{' || c == '<')
                .next()
                .map(|n| (SymbolKind::STRUCT, n.trim()))
        } else if let Some(rest) = trimmed
            .strip_prefix("enum ")
            .or_else(|| trimmed.strip_prefix("pub enum "))
            .or_else(|| trimmed.strip_prefix("ইনাম "))
        {
            rest.split(|c: char| c.is_whitespace() || c == '{' || c == '<')
                .next()
                .map(|n| (SymbolKind::ENUM, n.trim()))
        } else {
            None
        };

        if let Some((kind, name)) = parsed {
            if name.is_empty() {
                continue;
            }
            if let Some(ref needle) = q {
                if !needle.is_empty() && !name.to_lowercase().contains(needle) {
                    continue;
                }
            }
            #[allow(deprecated)]
            out.push(SymbolInformation {
                name: name.to_string(),
                kind,
                tags: None,
                deprecated: None,
                location: Location::new(uri.clone(), line_range(line_idx, line)),
                container_name: None,
            });
        }
    }
    out
}
fn find_symbol_across_docs<'a, I>(
    current_uri: &Url,
    current_text: &str,
    other_docs: I,
    symbol_name: &str,
) -> Option<Location>
where
    I: IntoIterator<Item = (&'a Url, &'a str)>,
{
    let current_matches = extract_symbols_from_text(current_uri, current_text, Some(symbol_name));
    if let Some(found) = current_matches.into_iter().find(|s| s.name == symbol_name) {
        return Some(found.location);
    }

    for (uri, text) in other_docs {
        if uri == current_uri {
            continue;
        }
        let matches = extract_symbols_from_text(uri, text, Some(symbol_name));
        if let Some(found) = matches.into_iter().find(|s| s.name == symbol_name) {
            return Some(found.location);
        }
    }

    None
}
fn ident_at_offset(text: &str, offset: usize) -> Option<&str> {
    if text.is_empty() {
        return None;
    }
    let mut clamped = offset.min(text.len());
    while clamped > 0 && !text.is_char_boundary(clamped) {
        clamped -= 1;
    }
    let is_ident_char = |c: char| c.is_alphanumeric() || c == '_';

    let mut start = clamped;
    for (idx, ch) in text[..clamped].char_indices().rev() {
        if is_ident_char(ch) {
            start = idx;
        } else {
            break;
        }
    }

    let mut end = clamped;
    for (idx, ch) in text[clamped..].char_indices() {
        if is_ident_char(ch) {
            end = clamped + idx + ch.len_utf8();
        } else {
            break;
        }
    }

    if start < end {
        Some(&text[start..end])
    } else {
        None
    }
}
#[derive(Clone)]
pub struct DocumentState {
    pub text: String,
    pub version: i32,
}

pub struct AsterBackend {
    pub client: Client,
    pub documents: std::sync::Arc<dashmap::DashMap<Url, DocumentState>>,
    pub active_board: DashMap<String, String>,
    pub diagnostic_tasks: tokio::sync::Mutex<std::collections::HashMap<Url, tokio::task::JoinHandle<()>>>,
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
                document_symbol_provider: Some(OneOf::Left(true)),
                workspace_symbol_provider: Some(OneOf::Left(true)),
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
                        let diag_uri = uri.clone();
            let diag_text = change.text.clone();
            let diag_client = self.client.clone();
            let diag_docs = std::sync::Arc::clone(&self.documents);
            let diag_board = self
                .active_board
                .get("target")
                .map(|b| b.clone())
                .unwrap_or_else(|| "native".to_string());
            let mut tasks = self.diagnostic_tasks.lock().await;
            if let Some(prev) = tasks.remove(&diag_uri) {
                prev.abort();
            }
            let handle = tokio::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                publish_diagnostics_for_document(diag_client, diag_docs, diag_board, diag_uri, diag_text, version).await;
            });
            tasks.insert(uri, handle);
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
        if let Some(ident) = ident_at_offset(&doc.text, offset) {
            let others: Vec<(Url, String)> = self
                .documents
                .iter()
                .filter(|entry| entry.key() != &uri)
                .map(|entry| (entry.key().clone(), entry.value().text.clone()))
                .collect();
            let other_refs = others.iter().map(|(u, t)| (u, t.as_str()));
            if let Some(loc) = find_symbol_across_docs(&uri, &doc.text, other_refs, ident) {
                return Ok(Some(GotoDefinitionResponse::Scalar(loc)));
            }
        }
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

    async fn document_symbol(
        &self,
        params: DocumentSymbolParams,
    ) -> Result<Option<DocumentSymbolResponse>> {
        let uri = params.text_document.uri;
        let Some(doc) = self.documents.get(&uri) else {
            return Ok(None);
        };
        let items = extract_symbols_from_text(&uri, &doc.text, None);
        if items.is_empty() {
            Ok(None)
        } else {
            Ok(Some(DocumentSymbolResponse::Flat(items)))
        }
    }

    async fn symbol(
        &self,
        params: WorkspaceSymbolParams,
    ) -> Result<Option<Vec<SymbolInformation>>> {
        let mut out = Vec::new();
        for entry in self.documents.iter() {
            let uri = entry.key().clone();
            let items = extract_symbols_from_text(&uri, &entry.value().text, Some(&params.query));
            out.extend(items);
        }
        if out.is_empty() {
            Ok(None)
        } else {
            Ok(Some(out))
        }
    }

    async fn shutdown(&self) -> Result<()> {
        Ok(())
    }
}

async fn publish_diagnostics_for_document(
    client: Client,
    documents: std::sync::Arc<dashmap::DashMap<Url, DocumentState>>,
    board: String,
    uri: Url,
    source: String,
    version: i32,
) {
    let _ = board;
    let mut diagnostics = Vec::new();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    std::hash::Hash::hash(&uri, &mut hasher);
    let temp_file = std::env::temp_dir().join(format!("aster_lsp_{:x}.aster", std::hash::Hasher::finish(&hasher)));
    if std::fs::write(&temp_file, &source).is_ok() {
        let asterc_bin = if std::path::Path::new("target/release/asterc.exe").exists() {
            "target/release/asterc.exe"
        } else {
            "asterc"
        };
        if let Ok(output) = std::process::Command::new(asterc_bin)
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
                let mut line_num: u32 = 0;
                let mut col_num: u32 = 0;
                for part in first_err.split(':') {
                    if let Ok(n) = part.trim().parse::<u32>() {
                        if line_num == 0 && n > 0 {
                            line_num = n.saturating_sub(1);
                        } else if col_num == 0 && n > 0 {
                            col_num = n.saturating_sub(1);
                            break;
                        }
                    }
                }
                diagnostics.push(Diagnostic {
                    range: Range::new(Position::new(line_num, col_num), Position::new(line_num, col_num.saturating_add(1))),
                    severity: Some(DiagnosticSeverity::ERROR),
                    source: Some("asterc".into()),
                    message: first_err.to_string(),
                    ..Default::default()
                });
            }
        }
        let _ = std::fs::remove_file(&temp_file);
    }
    let _ = version;
    if let Some(current) = documents.get(&uri) {
        if current.version != version {
            return;
        }
    } else {
        return;
    }
    client.publish_diagnostics(uri, diagnostics, Some(version)).await;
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
    #[test]
    fn extract_symbols_supports_english_and_bangla_keywords() {
        let uri = Url::parse("file:///demo.ast").unwrap();
        let src = "pub fn main() {}\nstruct Node {}\nফাংশন হিসাব(x) {}\nস্ট্রাক্ট ক্যানভাস {}\n";
        let all = extract_symbols_from_text(&uri, src, None);
        assert_eq!(all.len(), 4);
        assert_eq!(all[0].name, "main");
        assert_eq!(all[2].name, "হিসাব");

        let filtered = extract_symbols_from_text(&uri, src, Some("ক্যান"));
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].name, "ক্যানভাস");
    }
    #[test]
    fn find_symbol_across_docs_prefers_current_doc_then_cross_file() {
        let current_uri = Url::parse("file:///main.ast").unwrap();
        let other_uri = Url::parse("file:///math.ast").unwrap();
        let current_text = "pub fn main() {}\n";
        let other_text = "pub fn helper_fn() {}\nফাংশন যোগ(a, b) {}\n";

        let others = vec![(&other_uri, other_text)];
        let loc = find_symbol_across_docs(&current_uri, current_text, others.clone(), "যোগ")
            .expect("should find symbol in other doc");
        assert_eq!(loc.uri, other_uri);

        let local_text = "pub fn main() {}\npub fn যোগ() {}\n";
        let local_loc = find_symbol_across_docs(&current_uri, local_text, others, "যোগ")
            .expect("should prefer current doc symbol");
        assert_eq!(local_loc.uri, current_uri);
    }
    #[test]
    fn ident_at_offset_handles_ascii_and_bangla_idents() {
        let src = "let total_sum = হিসাব(x);\n";
        let sum_off = src.find("total_sum").unwrap() + 3;
        assert_eq!(ident_at_offset(src, sum_off), Some("total_sum"));

        let bn_off = src.find("হিসাব").unwrap() + 2;
        assert_eq!(ident_at_offset(src, bn_off), Some("হিসাব"));

        let space_off = src.find('=').unwrap() + 1;
        assert_eq!(ident_at_offset(src, space_off), None);
    }

#[test]
fn stale_diagnostic_version_is_detected() {
    let docs = std::sync::Arc::new(dashmap::DashMap::<tower_lsp::lsp_types::Url, DocumentState>::new());
    let uri = tower_lsp::lsp_types::Url::parse("file:///test.aster").expect("valid uri");
    let latest_version = 2_i32;
    let stale_version = 1_i32;

    docs.insert(
        uri.clone(),
        DocumentState {
            text: "fn main() {}".to_string(),
            version: latest_version,
        },
    );

    let is_current_stale = docs
        .get(&uri)
        .map(|entry| entry.version != stale_version)
        .unwrap_or(true);
    assert!(is_current_stale, "older version must be treated as stale");

    let is_latest_fresh = docs
        .get(&uri)
        .map(|entry| entry.version != latest_version)
        .unwrap_or(true);
    assert!(!is_latest_fresh, "latest version must be allowed");

    docs.remove(&uri);
    let is_closed_stale = docs
        .get(&uri)
        .map(|entry| entry.version != latest_version)
        .unwrap_or(true);
    assert!(is_closed_stale, "closed document diagnostics must be skipped");
}
}