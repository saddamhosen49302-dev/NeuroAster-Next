//! Formatting: content -> Vec<TextEdit>.
//!
//! Single whole-document replace. Editors apply the edit; for 200-byte
//! files this is instant. Incremental formatting is deferred.

use aster_compiler::format::format_file;
use aster_compiler::parser;
use tower_lsp::lsp_types::{Position, Range, TextEdit};

use crate::position::end_of_doc;

pub fn format_content(content: &str) -> Option<Vec<TextEdit>> {
    let file = parser::parse_source(content).ok()?;
    let formatted = format_file(&file).ok()?;
    if formatted == content {
        return Some(Vec::new());
    }
    Some(vec![TextEdit {
        range: Range {
            start: Position { line: 0, character: 0 },
            end: end_of_doc(content),
        },
        new_text: formatted,
    }])
}
