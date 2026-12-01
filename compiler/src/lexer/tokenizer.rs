//! The `Lexer` implementation.

use std::sync::Arc;

use super::keywords;
use super::span::Span;
use super::token::{Token, TokenKind};

/// UTF-8 aware lexer for NeuroAster source.
pub struct Lexer {
    src: Arc<str>,
    byte_pos: usize,
    line: u32,
    col: u32,
}

impl Lexer {
    /// Create a lexer over `source`.
    pub fn new(source: &str) -> Self {
        // Strip a leading UTF-8 BOM if present. Windows PowerShell 5.1's
        // `Set-Content -Encoding UTF8` and Notepad add one by default; the
        // lexer must not treat it as source input.
        let source = source.strip_prefix('\u{FEFF}').unwrap_or(source);
        Self {
            src: Arc::from(source),
            byte_pos: 0,
            line: 1,
            col: 1,
        }
    }

    /// Current 1-based line.
    pub fn line(&self) -> u32 {
        self.line
    }

    /// Current 1-based column.
    pub fn col(&self) -> u32 {
        self.col
    }

    /// Bytes consumed so far.
    pub fn byte_pos(&self) -> usize {
        self.byte_pos
    }

    #[inline]
    fn peek_byte(&self) -> Option<u8> {
        self.src.as_bytes().get(self.byte_pos).copied()
    }

    #[inline]
    fn peek_byte_at(&self, offset: usize) -> Option<u8> {
        self.src.as_bytes().get(self.byte_pos + offset).copied()
    }

    #[inline]
    fn peek(&self) -> Option<char> {
        let bytes = self.src.as_bytes();
        let &b = bytes.get(self.byte_pos)?;
        if b < 0x80 {
            Some(b as char)
        } else {
            self.src[self.byte_pos..].chars().next()
        }
    }

    #[inline]
    fn peek_nth(&self, n: usize) -> Option<char> {
        let bytes = self.src.as_bytes();
        let mut idx = self.byte_pos;
        for _ in 0..n {
            let &b = bytes.get(idx)?;
            if b < 0x80 {
                idx += 1;
            } else {
                let ch = self.src[idx..].chars().next()?;
                idx += ch.len_utf8();
            }
        }
        let &b = bytes.get(idx)?;
        if b < 0x80 {
            Some(b as char)
        } else {
            self.src[idx..].chars().next()
        }
    }

    #[inline]
    fn bump(&mut self) -> Option<char> {
        let bytes = self.src.as_bytes();
        let &b = bytes.get(self.byte_pos)?;
        if b < 0x80 {
            self.byte_pos += 1;
            if b == b'\n' {
                self.line = self.line.saturating_add(1);
                self.col = 1;
            } else {
                self.col = self.col.saturating_add(1);
            }
            Some(b as char)
        } else {
            let c = self.src[self.byte_pos..].chars().next()?;
            self.byte_pos += c.len_utf8();
            self.col = self.col.saturating_add(1);
            Some(c)
        }
    }

    #[inline]
    fn bump_ascii(&mut self, len: usize) {
        self.byte_pos += len;
        self.col = self.col.saturating_add(len as u32);
    }

    #[inline]
    fn span_from(&self, start: usize) -> Span {
        Span::new(start, self.byte_pos)
    }

    #[inline]
    fn eat(&mut self, expected: char) -> bool {
        if self.peek() == Some(expected) {
            self.bump();
            true
        } else {
            false
        }
    }

    /// Produce the next token.
    pub fn next_token(&mut self) -> Token {
        self.skip_trivia();
        let start = self.byte_pos;
        let b = match self.peek_byte() {
            Some(b) => b,
            None => return Token::new(TokenKind::Eof, self.span_from(start)),
        };

        let kind = if b.is_ascii_alphabetic() || b == b'_' {
            self.lex_ident(start)
        } else if b.is_ascii_digit() {
            self.lex_number(start)
        } else if b >= 0x80 {
            let c = self.peek().expect("invariant: peek_byte returned Some");
            if is_ident_start(c) {
                self.lex_ident(start)
            } else {
                self.bump();
                TokenKind::Error(format!("unexpected character: {:?}", c))
            }
        } else {
            match b {
                b'"' => self.lex_string(),
                b'\'' => self.lex_char(),
                b'+' => self.lex_plus(),
                b'-' => self.lex_minus(),
                b'*' => self.lex_star(),
                b'/' => self.lex_slash(),
                b'%' => self.lex_percent(),
                b'^' => self.lex_caret(),
                b'&' => self.lex_amp(),
                b'|' => self.lex_pipe(),
                b'!' => self.lex_bang(),
                b'~' => {
                    self.bump_ascii(1);
                    TokenKind::Tilde
                }
                b'=' => self.lex_eq(),
                b'<' => self.lex_lt(),
                b'>' => self.lex_gt(),
                b'.' => self.lex_dot(),
                b':' => self.lex_colon(),
                b'?' => {
                    self.bump_ascii(1);
                    TokenKind::Question
                }
                b'@' => {
                    self.bump_ascii(1);
                    TokenKind::At
                }
                b'(' => {
                    self.bump_ascii(1);
                    TokenKind::LParen
                }
                b')' => {
                    self.bump_ascii(1);
                    TokenKind::RParen
                }
                b'{' => {
                    self.bump_ascii(1);
                    TokenKind::LBrace
                }
                b'}' => {
                    self.bump_ascii(1);
                    TokenKind::RBrace
                }
                b'[' => {
                    self.bump_ascii(1);
                    TokenKind::LBracket
                }
                b']' => {
                    self.bump_ascii(1);
                    TokenKind::RBracket
                }
                b'#' => {
                    self.bump_ascii(1);
                    TokenKind::Hash
                }
                b',' => {
                    self.bump_ascii(1);
                    TokenKind::Comma
                }
                b';' => {
                    self.bump_ascii(1);
                    TokenKind::Semicolon
                }
                _ => {
                    let c = self.bump().expect("invariant: peek_byte returned Some");
                    TokenKind::Error(format!("unexpected character: {:?}", c))
                }
            }
        };
        Token::new(kind, self.span_from(start))
    }

    fn skip_trivia(&mut self) {
        loop {
            while let Some(b) = self.peek_byte() {
                match b {
                    b' ' | b'\t' | b'\r' => {
                        self.byte_pos += 1;
                        self.col = self.col.saturating_add(1);
                    }
                    b'\n' => {
                        self.byte_pos += 1;
                        self.line = self.line.saturating_add(1);
                        self.col = 1;
                    }
                    _ => break,
                }
            }
            match self.peek_byte() {
                Some(b'/') if self.peek_byte_at(1) == Some(b'/') => {
                    self.bump_ascii(2);
                    while let Some(b) = self.peek_byte() {
                        if b == b'\n' {
                            break;
                        }
                        if b < 0x80 {
                            self.bump_ascii(1);
                        } else {
                            self.bump();
                        }
                    }
                }
                Some(b'/') if self.peek_byte_at(1) == Some(b'*') => self.skip_block_comment(),
                Some(b) if b >= 0x80 => {
                    if let Some(c) = self.peek() {
                        if c.is_whitespace() {
                            self.bump();
                            continue;
                        }
                    }
                    break;
                }
                _ => break,
            }
        }
    }

    fn skip_block_comment(&mut self) {
        self.bump_ascii(2);
        let mut depth = 1u32;
        while depth > 0 {
            match self.peek_byte() {
                Some(b'*') if self.peek_byte_at(1) == Some(b'/') => {
                    self.bump_ascii(2);
                    depth -= 1;
                }
                Some(b'/') if self.peek_byte_at(1) == Some(b'*') => {
                    self.bump_ascii(2);
                    depth += 1;
                }
                Some(_) => {
                    self.bump();
                }
                None => break,
            }
        }
    }

    fn lex_ident(&mut self, start: usize) -> TokenKind {
        self.bump().expect("invariant: caller checked peek");
        while let Some(b) = self.peek_byte() {
            if b.is_ascii_alphanumeric() || b == b'_' {
                self.bump_ascii(1);
            } else if b >= 0x80 {
                let c = self.peek().expect("invariant: byte_pos valid");
                if is_ident_continue(c) {
                    self.bump();
                } else {
                    break;
                }
            } else {
                break;
            }
        }
        let slice = &self.src[start..self.byte_pos];
        if slice == "_" {
            return TokenKind::Underscore;
        }
        keywords::lookup(slice).unwrap_or_else(|| TokenKind::Ident(slice.to_owned()))
    }

    fn lex_number(&mut self, start: usize) -> TokenKind {
        if self.peek_byte() == Some(b'0') {
            match self.peek_byte_at(1) {
                Some(b'x' | b'X') => return self.lex_radix(start, "0x", 16),
                Some(b'b' | b'B') => return self.lex_radix(start, "0b", 2),
                Some(b'o' | b'O') => return self.lex_radix(start, "0o", 8),
                _ => {}
            }
        }
        let mut is_float = false;
        while let Some(b) = self.peek_byte() {
            if b.is_ascii_digit() || b == b'_' {
                self.bump_ascii(1);
            } else if b == b'.'
                && !is_float
                && self.peek_byte_at(1).is_some_and(|n| n.is_ascii_digit())
            {
                is_float = true;
                self.bump_ascii(1);
            } else if (b == b'e' || b == b'E') && self.byte_pos > start {
                let n1 = self.peek_byte_at(1);
                let n2 = self.peek_byte_at(2);
                let ok = n1.is_some_and(|n| n.is_ascii_digit())
                    || ((n1 == Some(b'+') || n1 == Some(b'-'))
                        && n2.is_some_and(|n| n.is_ascii_digit()));
                if !ok {
                    break;
                }
                is_float = true;
                self.bump_ascii(1);
                if matches!(self.peek_byte(), Some(b'+' | b'-')) {
                    self.bump_ascii(1);
                }
                while let Some(d) = self.peek_byte() {
                    if d.is_ascii_digit() || d == b'_' {
                        self.bump_ascii(1);
                    } else {
                        break;
                    }
                }
                break;
            } else {
                break;
            }
        }
        let slice = self.src[start..self.byte_pos].to_owned();
        if is_float {
            TokenKind::FloatLit(slice)
        } else {
            TokenKind::IntLit(slice)
        }
    }

    fn lex_radix(&mut self, start: usize, prefix: &str, radix: u32) -> TokenKind {
        self.bump_ascii(2);
        let mut any = false;
        while let Some(c) = self.peek() {
            if c == '_' || c.is_digit(radix) {
                self.bump();
                any = true;
            } else {
                break;
            }
        }
        if any {
            TokenKind::IntLit(self.src[start..self.byte_pos].to_owned())
        } else {
            TokenKind::Error(format!("radix prefix `{}` without digits", prefix))
        }
    }

    fn lex_string(&mut self) -> TokenKind {
        self.bump_ascii(1);
        let mut out = String::new();
        loop {
            match self.bump() {
                Some('"') => return TokenKind::StringLit(out),
                Some('\\') => match self.lex_escape() {
                    Ok(Some(c)) => out.push(c),
                    Ok(None) => {}
                    Err(msg) => return TokenKind::Error(msg),
                },
                Some(c) => out.push(c),
                None => return TokenKind::Error("unterminated string literal".into()),
            }
        }
    }

    fn lex_char(&mut self) -> TokenKind {
        self.bump_ascii(1);
        // Disambiguate: `'a'` (char literal) vs `'a` (lifetime identifier)
        // Rule: ident-start char followed by NOT-a-quote -> lifetime
        let first = match self.peek() {
            Some(c) => c,
            None => return TokenKind::Error("unterminated char literal".into()),
        };
        if (first.is_alphabetic() || first == '_') && self.peek_nth(1) != Some('\'') {
            let name_start = self.byte_pos;
            while let Some(c) = self.peek() {
                if c.is_alphanumeric() || c == '_' {
                    self.bump();
                } else {
                    break;
                }
            }
            return TokenKind::Lifetime(self.src[name_start..self.byte_pos].to_owned());
        }
        let ch = match self.bump() {
            Some('\\') => match self.lex_escape() {
                Ok(Some(c)) => c,
                Ok(None) => return TokenKind::Error("invalid char escape".into()),
                Err(msg) => return TokenKind::Error(msg),
            },
            Some(c) => c,
            None => return TokenKind::Error("unterminated char literal".into()),
        };
        match self.bump() {
            Some('\'') => TokenKind::CharLit(ch),
            _ => TokenKind::Error("expected closing `'`".into()),
        }
    }

    fn lex_escape(&mut self) -> Result<Option<char>, String> {
        match self.bump() {
            Some('n') => Ok(Some('\n')),
            Some('t') => Ok(Some('\t')),
            Some('r') => Ok(Some('\r')),
            Some('0') => Ok(Some('\0')),
            Some('\\') => Ok(Some('\\')),
            Some('\'') => Ok(Some('\'')),
            Some('"') => Ok(Some('"')),
            Some('x') => {
                let hi = self.bump().ok_or("EOF in \\x escape")?;
                let lo = self.bump().ok_or("EOF in \\x escape")?;
                let h = hi
                    .to_digit(16)
                    .ok_or_else(|| format!("invalid hex `\\x{}{}`", hi, lo))?;
                let l = lo
                    .to_digit(16)
                    .ok_or_else(|| format!("invalid hex `\\x{}{}`", hi, lo))?;
                Ok(Some(((h << 4) | l) as u8 as char))
            }
            Some('u') => {
                if self.bump() != Some('{') {
                    return Err("expected `{` after \\u".into());
                }
                let hex_start = self.byte_pos;
                while let Some(c) = self.peek() {
                    if c == '}' {
                        break;
                    }
                    if !c.is_ascii_hexdigit() {
                        return Err("invalid hex digit in \\u{}".into());
                    }
                    self.bump_ascii(1);
                }
                let hex_end = self.byte_pos;
                if self.bump() != Some('}') {
                    return Err("unterminated \\u{}".into());
                }
                let hex = &self.src[hex_start..hex_end];
                let v =
                    u32::from_str_radix(hex, 16).map_err(|_| format!("invalid \\u{{{}}}", hex))?;
                let ch =
                    char::from_u32(v).ok_or_else(|| format!("invalid code point U+{:X}", v))?;
                Ok(Some(ch))
            }
            Some(other) => Ok(Some(other)),
            None => Err("unterminated escape".into()),
        }
    }

    fn lex_plus(&mut self) -> TokenKind {
        self.bump_ascii(1);
        if self.eat('=') {
            TokenKind::AddAssign
        } else {
            TokenKind::Plus
        }
    }
    fn lex_minus(&mut self) -> TokenKind {
        self.bump_ascii(1);
        match self.peek_byte() {
            Some(b'=') => {
                self.bump_ascii(1);
                TokenKind::SubAssign
            }
            Some(b'>') => {
                self.bump_ascii(1);
                TokenKind::Arrow
            }
            _ => TokenKind::Minus,
        }
    }
    fn lex_star(&mut self) -> TokenKind {
        self.bump_ascii(1);
        if self.eat('=') {
            TokenKind::MulAssign
        } else {
            TokenKind::Star
        }
    }
    fn lex_slash(&mut self) -> TokenKind {
        self.bump_ascii(1);
        if self.eat('=') {
            TokenKind::DivAssign
        } else {
            TokenKind::Slash
        }
    }
    fn lex_percent(&mut self) -> TokenKind {
        self.bump_ascii(1);
        if self.eat('=') {
            TokenKind::ModAssign
        } else {
            TokenKind::Percent
        }
    }
    fn lex_caret(&mut self) -> TokenKind {
        self.bump_ascii(1);
        if self.eat('=') {
            TokenKind::XorAssign
        } else {
            TokenKind::Xor
        }
    }
    fn lex_amp(&mut self) -> TokenKind {
        self.bump_ascii(1);
        match self.peek_byte() {
            Some(b'&') => {
                self.bump_ascii(1);
                TokenKind::AndAnd
            }
            Some(b'=') => {
                self.bump_ascii(1);
                TokenKind::AndAssign
            }
            _ => TokenKind::And,
        }
    }
    fn lex_pipe(&mut self) -> TokenKind {
        self.bump_ascii(1);
        match self.peek_byte() {
            Some(b'|') => {
                self.bump_ascii(1);
                TokenKind::OrOr
            }
            Some(b'=') => {
                self.bump_ascii(1);
                TokenKind::OrAssign
            }
            _ => TokenKind::Or,
        }
    }
    fn lex_bang(&mut self) -> TokenKind {
        self.bump_ascii(1);
        if self.eat('=') {
            TokenKind::Neq
        } else {
            TokenKind::Not
        }
    }
    fn lex_eq(&mut self) -> TokenKind {
        self.bump_ascii(1);
        match self.peek_byte() {
            Some(b'=') => {
                self.bump_ascii(1);
                TokenKind::Eq
            }
            Some(b'>') => {
                self.bump_ascii(1);
                TokenKind::FatArrow
            }
            _ => TokenKind::Assign,
        }
    }
    fn lex_lt(&mut self) -> TokenKind {
        self.bump_ascii(1);
        match self.peek_byte() {
            Some(b'=') => {
                self.bump_ascii(1);
                TokenKind::Le
            }
            Some(b'<') => {
                self.bump_ascii(1);
                if self.eat('=') {
                    TokenKind::ShlAssign
                } else {
                    TokenKind::LeftShift
                }
            }
            _ => TokenKind::Lt,
        }
    }
    fn lex_gt(&mut self) -> TokenKind {
        self.bump_ascii(1);
        match self.peek_byte() {
            Some(b'=') => {
                self.bump_ascii(1);
                TokenKind::Ge
            }
            Some(b'>') => {
                self.bump_ascii(1);
                if self.eat('=') {
                    TokenKind::ShrAssign
                } else {
                    TokenKind::RightShift
                }
            }
            _ => TokenKind::Gt,
        }
    }
    fn lex_dot(&mut self) -> TokenKind {
        self.bump_ascii(1);
        match self.peek_byte() {
            Some(b'.') => {
                self.bump_ascii(1);
                if self.eat('.') {
                    TokenKind::DotDotDot
                } else {
                    TokenKind::DotDot
                }
            }
            _ => TokenKind::Dot,
        }
    }
    fn lex_colon(&mut self) -> TokenKind {
        self.bump_ascii(1);
        if self.eat(':') {
            TokenKind::PathSep
        } else {
            TokenKind::Colon
        }
    }
}

#[inline]
fn is_ident_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_' || unicode_ident::is_xid_start(c)
}

#[inline]
fn is_ident_continue(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || unicode_ident::is_xid_continue(c)
}