//! Byte offset -> LSP Position conversion (UTF-16 aware).
//!
//! LSP `Position.character` is in UTF-16 code units, not chars. For BMP
//! characters this equals char count; for astral plane each char is 2 units.

use tower_lsp::lsp_types::Position;

/// Convert a byte offset in `src` to an LSP Position (line, utf-16 character).
pub fn byte_to_position(src: &str, offset: usize) -> Position {
    let end = offset.min(src.len());
    let mut line = 0u32;
    let mut utf16_col = 0u32;
    let mut seen_bytes = 0usize;
    for c in src.chars() {
        if seen_bytes >= end {
            break;
        }
        if c == '\n' {
            line += 1;
            utf16_col = 0;
        } else {
            utf16_col += c.len_utf16() as u32;
        }
        seen_bytes += c.len_utf8();
    }
    Position { line, character: utf16_col }
}

/// End-of-document position (for whole-doc formatting edits).
pub fn end_of_doc(src: &str) -> Position {
    byte_to_position(src, src.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(l: u32, c: u32) -> Position {
        Position { line: l, character: c }
    }

    #[test]
    fn ascii_start() {
        let src = "fn main() -> int {\n    return 0;\n}\n";
        assert_eq!(byte_to_position(src, 0), p(0, 0));
    }

    #[test]
    fn ascii_mid_line() {
        let src = "fn main() -> int {\n    return 0;\n}\n";
        assert_eq!(byte_to_position(src, 3), p(0, 3));
    }

    #[test]
    fn after_newline() {
        let src = "a\nb\nc";
        assert_eq!(byte_to_position(src, 2), p(1, 0));
        assert_eq!(byte_to_position(src, 4), p(2, 0));
    }

    #[test]
    fn utf16_bmp() {
        // é = 2 utf8 bytes, 1 utf16 unit
        let src = "aé";
        assert_eq!(byte_to_position(src, 1), p(0, 1));
        assert_eq!(byte_to_position(src, 3), p(0, 2));
    }

    #[test]
    fn utf16_astral() {
        // 😀 = 4 utf8 bytes, 2 utf16 units
        let src = "a😀";
        assert_eq!(byte_to_position(src, 1), p(0, 1));
        assert_eq!(byte_to_position(src, 5), p(0, 3));
    }

    #[test]
    fn eof_pos() {
        let src = "a\nbc";
        assert_eq!(end_of_doc(src), p(1, 2));
    }
}
