
//! Signature help: when cursor is inside a fn call, show parameter hints.

use aster_compiler::parser;
use aster_compiler::symbols::symbols;
use tower_lsp::lsp_types::{
    Documentation, ParameterInformation, ParameterLabel, SignatureHelp, SignatureInformation,
};
use crate::builtins::find_builtin;

pub fn signature_help(content: &str, offset: usize) -> Option<SignatureHelp> {
    // Walk left from cursor to find enclosing `(`.
    let bytes = content.as_bytes();
    let end = offset.min(bytes.len());
    let mut depth = 0i32;
    let mut comma_count = 0i32;
    let mut open_paren: Option<usize> = None;

    let mut i = end;
    while i > 0 {
        i -= 1;
        let b = bytes[i];
        match b {
            b')' | b']' | b'}' => depth += 1,
            b'(' => {
                if depth == 0 {
                    open_paren = Some(i);
                    break;
                }
                depth -= 1;
            }
            b'[' | b'{' => {
                if depth > 0 { depth -= 1; }
            }
            b',' if depth == 0 => comma_count += 1,
            _ => {}
        }
    }

    let paren_pos = open_paren?;

    // Walk left from `(` past whitespace to find fn name.
    let mut j = paren_pos;
    while j > 0 && (bytes[j - 1] == b' ' || bytes[j - 1] == b'\t' || bytes[j - 1] == b'\n') {
        j -= 1;
    }
    let name_end = j;
    let mut name_start = j;
    while name_start > 0 {
        let b = bytes[name_start - 1];
        if !b.is_ascii() || b.is_ascii_alphanumeric() || b == b'_' || b == b':' {
            name_start -= 1;
        } else {
            break;
        }
    }
    if name_start >= name_end {
        return None;
    }
    let name = std::str::from_utf8(&bytes[name_start..name_end]).ok()?;
    // Strip module qualifier if any (`m::foo` -> `foo` for lookup fallback).
    let bare = name.rsplit("::").next().unwrap_or(name);

    if let Some(b) = find_builtin(bare).or_else(|| find_builtin(name)) {
        let params = parse_params(b.signature)?;
        let param_infos: Vec<ParameterInformation> = params
            .iter()
            .map(|p| ParameterInformation {
                label: ParameterLabel::Simple(p.clone()),
                documentation: None,
            })
            .collect();
        return Some(SignatureHelp {
            signatures: vec![SignatureInformation {
                label: b.signature.to_string(),
                documentation: Some(Documentation::String(b.doc.to_string())),
                parameters: Some(param_infos),
                active_parameter: None,
            }],
            active_parameter: Some(comma_count.max(0) as u32),
            active_signature: Some(0),
        });
    }

    // Look up fn symbol.
    let file = parser::parse_source(content).ok()?;
    let syms = symbols(&file);
    let info = syms.get(bare).or_else(|| syms.get(name))?;

    // Parse params from detail (format: "fn name(a: T, b: U) -> R").
    let params = parse_params(&info.detail)?;

    let param_infos: Vec<ParameterInformation> = params
        .iter()
        .map(|p| ParameterInformation {
            label: ParameterLabel::Simple(p.clone()),
            documentation: None,
        })
        .collect();

    Some(SignatureHelp {
        signatures: vec![SignatureInformation {
            label: info.detail.clone(),
            documentation: None,
            parameters: Some(param_infos),
            active_parameter: None,
        }],
        active_parameter: Some(comma_count.max(0) as u32),
        active_signature: Some(0),
    })
}

fn parse_params(detail: &str) -> Option<Vec<String>> {
    let open = detail.find('(')?;
    let close = detail.rfind(')')?;
    if close <= open { return None; }
    let inner = &detail[open + 1..close];
    if inner.trim().is_empty() {
        return Some(Vec::new());
    }
    Some(inner.split(',').map(|s| s.trim().to_string()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sig_basic_single_param() {
        let src = "fn one(x: int) -> int { x }\nfn main() -> int {\n    one(5);\n    return 0;\n}\n";
        let off = src.find("one(5)").unwrap() + 4; // after `(`
        let sig = signature_help(src, off);
        assert!(sig.is_some(), "expected signature help");
        let s = sig.unwrap();
        assert!(s.signatures[0].label.contains("one(x: int)"));
        assert_eq!(s.active_parameter, Some(0));
    }

    #[test]
    fn sig_second_param() {
        let src = "fn add(a: int, b: int) -> int { a + b }\nfn main() -> int {\n    add(1, 2);\n    return 0;\n}\n";
        let off = src.find("add(1, ").unwrap() + 7 + 1; // after `1, ` = second param
        let sig = signature_help(src, off);
        assert!(sig.is_some());
        let s = sig.unwrap();
        assert_eq!(s.active_parameter, Some(1));
        assert!(s.signatures[0].label.contains("add(a: int, b: int)"));
    }

    #[test]
    fn sig_no_fn_returns_none() {
        let src = "fn main() -> int {\n    let x = 5;\n    return x;\n}\n";
        let off = src.find("let x").unwrap() + "let x".len();
        let sig = signature_help(src, off);
        assert!(sig.is_none(), "no paren context, expect None");
    }

    #[test]
    fn sig_no_params() {
        let src = "fn greet() -> int { 42 }\nfn main() -> int {\n    greet();\n    return 0;\n}\n";
        let off = src.find("greet()").unwrap() + 6;
        let sig = signature_help(src, off);
        assert!(sig.is_some());
        assert_eq!(sig.unwrap().active_parameter, Some(0));
    }

    #[test]
    fn parse_params_extraction() {
        let p = parse_params("fn add(a: int, b: int) -> int");
        assert!(p.is_some());
        let ps = p.unwrap();
        assert_eq!(ps.len(), 2);
        assert_eq!(ps[0], "a: int");
        assert_eq!(ps[1], "b: int");
    }

    #[test]
    fn parse_params_empty() {
        let p = parse_params("fn greet() -> int");
        assert_eq!(p, Some(Vec::new()));
    }
}
