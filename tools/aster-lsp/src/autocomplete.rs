//! Autocomplete: identifier prefix at offset -> CompletionItems.
//!
//! Includes keywords, builtins, bilingual `std::hal` / `std::io` / `std::math`
//! catalog, top-level symbols, and in-scope locals.

use aster_compiler::parser;
use aster_compiler::symbols::{symbols, symbols_at_offset, SymbolKind};
use tower_lsp::lsp_types::{
    CompletionItem, CompletionItemKind, Documentation, InsertTextFormat,
};
use crate::builtins::JSON_BUILTINS;
use crate::safety_and_stdlib::collect_stdlib_completions;

const KEYWORDS: &[&str] = &[
    "fn", "let", "mut", "if", "else", "while", "for", "in", "return",
    "match", "struct", "enum", "trait", "impl", "pub", "use", "mod",
    "extern", "async", "await", "true", "false", "self",
];

pub fn completions_at(content: &str, offset: usize) -> Vec<CompletionItem> {
    let prefix = current_prefix(content, offset);
    let mut items: Vec<CompletionItem> = Vec::new();

    for kw in KEYWORDS {
        if kw.starts_with(&prefix) {
            items.push(CompletionItem {
                label: kw.to_string(),
                kind: Some(CompletionItemKind::KEYWORD),
                ..Default::default()
            });
        }
    }

    for entry in collect_stdlib_completions() {
        if entry.label.starts_with(&prefix) {
            let kind = if entry.label.contains("::") && entry.detail.contains('(') {
                CompletionItemKind::FUNCTION
            } else {
                CompletionItemKind::MODULE
            };
            items.push(CompletionItem {
                label: entry.label.to_string(),
                kind: Some(kind),
                detail: Some(entry.detail.to_string()),
                documentation: Some(Documentation::String(entry.documentation.to_string())),
                insert_text: Some(entry.insert_text.to_string()),
                insert_text_format: Some(InsertTextFormat::SNIPPET),
                ..Default::default()
            });
        }
    }

    for b in JSON_BUILTINS {
        if b.name.starts_with(&prefix) {
            items.push(CompletionItem {
                label: b.name.to_string(),
                kind: Some(CompletionItemKind::FUNCTION),
                detail: Some(b.signature.to_string()),
                documentation: Some(Documentation::String(b.doc.to_string())),
                ..Default::default()
            });
        }
    }

    if let Ok(file) = parser::parse_source(content) {
        for (_name, info) in symbols(&file) {
            if info.name.starts_with(&prefix) {
                items.push(CompletionItem {
                    label: info.name.clone(),
                    kind: Some(kind_for(info.kind)),
                    detail: Some(info.detail.clone()),
                    ..Default::default()
                });
            }
        }
        for info in symbols_at_offset(&file, offset) {
            if info.name.starts_with(&prefix) {
                items.push(CompletionItem {
                    label: info.name.clone(),
                    kind: Some(kind_for(info.kind)),
                    detail: Some(info.detail.clone()),
                    ..Default::default()
                });
            }
        }
    }

    // Dedup by label (locals can shadow top-levels).
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    items.retain(|it| seen.insert(it.label.clone()));
    items
}

fn current_prefix(content: &str, offset: usize) -> String {
    let bytes = content.as_bytes();
    let end = offset.min(bytes.len());
    let mut start = end;
    while start > 0 {
        let b = bytes[start - 1];
        if !b.is_ascii() || b.is_ascii_alphanumeric() || b == b'_' || b == b':' {
            start -= 1;
        } else {
            break;
        }
    }
    String::from_utf8_lossy(&bytes[start..end]).to_string()
}

fn kind_for(k: SymbolKind) -> CompletionItemKind {
    match k {
        SymbolKind::Fn => CompletionItemKind::FUNCTION,
        SymbolKind::ForeignFn => CompletionItemKind::FUNCTION,
        SymbolKind::Struct => CompletionItemKind::STRUCT,
        SymbolKind::Enum => CompletionItemKind::ENUM,
        SymbolKind::Trait => CompletionItemKind::INTERFACE,
        SymbolKind::Local => CompletionItemKind::VARIABLE,
        SymbolKind::Param => CompletionItemKind::VARIABLE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefix_basic() {
        let s = "fn foo bar";
        assert_eq!(current_prefix(s, 6), "foo");
    }

    #[test]
    fn prefix_empty() {
        let s = "fn ";
        assert_eq!(current_prefix(s, 3), "");
    }

    #[test]
    fn prefix_after_punct() {
        let s = "x = abc";
        assert_eq!(current_prefix(s, 7), "abc");
    }

    #[test]
    fn kw_completions() {
        let s = "fn main() -> int { f";
        let offset = s.len();
        let items = completions_at(s, offset);
        assert!(items.iter().any(|i| i.label == "fn"));
        assert!(items.iter().any(|i| i.label == "for"));
    }

    #[test]
    fn local_included() {
        let s = "fn main() -> int {\n    let r = 42;\n    return r;\n}\n";
        let offset = s.find("return r").unwrap() + "return r".len();
        let items = completions_at(s, offset);
        assert!(
            items.iter().any(|i| i.label == "r"),
            "expected local r in completions, got: {:?}",
            items.iter().map(|i| &i.label).collect::<Vec<_>>()
        );
    }

    #[test]
    fn top_level_fn_included() {
        let s = "fn add(a: int) -> int { a }\nfn main() -> int {\n    add\n}\n";
        let offset = s.find("    add\n").unwrap() + "    add".len();
        let items = completions_at(s, offset);
        assert!(
            items.iter().any(|i| i.label == "add"),
            "expected add fn, got: {:?}",
            items.iter().map(|i| &i.label).collect::<Vec<_>>()
        );
    }

    #[test]
    fn bilingual_stdlib_path_completions() {
        let s = "fn main() {\n    std::hal::";
        let items = completions_at(s, s.len());
        assert!(items.iter().any(|i| i.label == "std::hal::digital_write"));
        assert!(items.iter().any(|i| i.label == "std::hal::ডিজিটাল_লিখুন"));
    }
}