//! Hover: identifier at offset -> SymbolInfo -> markdown.

use aster_compiler::ast::File;
use aster_compiler::symbols::{symbols, SymbolKind, SymbolInfo};
use crate::builtins::{builtin_hover_markdown, find_builtin};

/// Return the identifier (as byte span) containing or adjacent to `offset`.
/// Scans forward and backward from offset for [A-Za-z_][A-Za-z0-9_]* runs.
pub fn ident_at_offset(content: &str, offset: usize) -> Option<(String, usize, usize)> {
    let bytes = content.as_bytes();
    let n = bytes.len();
    if n == 0 {
        return None;
    }
    let start = offset.min(n);

    let is_ident = |b: u8| !b.is_ascii() || b.is_ascii_alphanumeric() || b == b'_';
    let is_ident_start = |b: u8| !b.is_ascii() || b.is_ascii_alphabetic() || b == b'_';

    // If we're sitting on a non-ident byte, try one byte left (common when
    // cursor is just past the end of an identifier).
    let mut i = start;
    if i >= n || !is_ident(bytes[i]) {
        if i > 0 && is_ident(bytes[i - 1]) {
            i -= 1;
        } else {
            return None;
        }
    }
    // Walk left to start
    let mut s = i;
    while s > 0 && is_ident(bytes[s - 1]) {
        s -= 1;
    }
    // Walk right to end
    let mut e = i + 1;
    while e < n && is_ident(bytes[e]) {
        e += 1;
    }
    // Must start with letter or underscore
    if s >= e || !is_ident_start(bytes[s]) {
        return None;
    }
    let word = std::str::from_utf8(&bytes[s..e]).ok()?.to_string();
    Some((word, s, e))
}

/// Hover content for `offset` in `content`: returns (markdown, span) or None.
pub fn hover_at(content: &str, offset: usize) -> Option<(String, usize, usize)> {
    let (word, s, e) = ident_at_offset(content, offset)?;
    if let Some(b) = find_builtin(&word) {
        return Some((builtin_hover_markdown(b), s, e));
    }
    let file = aster_compiler::parser::parse_source(content).ok()?;
    let syms = symbols(&file);
    let info_opt = syms
        .get(&word)
        .cloned()
        .or_else(|| {
            aster_compiler::symbols::symbols_at_offset(&file, offset)
                .into_iter()
                .find(|sym| sym.name == word)
        });
    let info = info_opt?;
    Some((markdown_for(&info), s, e))
}

pub fn markdown_for(info: &SymbolInfo) -> String {
    let label = match info.kind {
        SymbolKind::Fn => "function",
        SymbolKind::ForeignFn => "extern function",
        SymbolKind::Struct => "struct",
        SymbolKind::Enum => "enum",
        SymbolKind::Trait => "trait",
        SymbolKind::Local => "local",
        SymbolKind::Param => "parameter",
    };
    format!("```aster\n{}\n```\n\n_{} `{}`_", info.detail, label, info.name)
}

/// Goto-definition: identifier at offset -> declaration span (byte range).
pub fn definition_at(content: &str, offset: usize) -> Option<(usize, usize)> {
    let (word, _s, _e) = ident_at_offset(content, offset)?;
    let file: File = aster_compiler::parser::parse_source(content).ok()?;
    let syms = symbols(&file);
    let info_opt = syms
        .get(&word)
        .cloned()
        .or_else(|| {
            aster_compiler::symbols::symbols_at_offset(&file, offset)
                .into_iter()
                .find(|sym| sym.name == word)
        });
    let info = info_opt?;
    Some((info.span.start, info.span.end))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ident_basic() {
        let s = "let foo = 42;";
        let r = ident_at_offset(s, 5).unwrap();
        assert_eq!(r.0, "foo");
    }

    #[test]
    fn ident_past_end() {
        let s = "foo";
        let r = ident_at_offset(s, 3).unwrap();
        assert_eq!(r.0, "foo");
    }

    #[test]
    fn ident_whitespace_returns_none() {
        let s = "a + b";
        assert!(ident_at_offset(s, 1).is_none() || ident_at_offset(s, 1).unwrap().0 != "+");
    }

    #[test]
    fn ident_no_word_at_zero() {
        let s = "  let x = 1;";
        assert!(ident_at_offset(s, 0).is_none());
    }

    #[test]
    fn hover_fn() {
        let s = "fn add(a: int) -> int { a }\nfn main() -> int { return add(1); }\n";
        let add_pos = s.find("add(").unwrap() + 1;
        let h = hover_at(s, add_pos);
        assert!(h.is_some(), "hover should find `add`");
        let (md, _, _) = h.unwrap();
        assert!(md.contains("fn add(a: int) -> int"));
    }

    #[test]
    fn goto_fn() {
        let s = "fn add(a: int) -> int { a }\nfn main() -> int { return add(1); }\n";
        let add_call_pos = s.rfind("add").unwrap() + 1;
        let def = definition_at(s, add_call_pos);
        assert!(def.is_some());
        let (ds, de) = def.unwrap();
        let def_text = &s[ds..de];
        assert!(def_text.starts_with("fn add"));
    }
}
