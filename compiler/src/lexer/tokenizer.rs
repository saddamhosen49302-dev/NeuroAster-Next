//! The `Lexer` implementation.

use super::keywords;
use super::span::Span;
use super::token::{Token, TokenKind};

/// UTF-8 aware lexer for NeuroAster source.
pub struct Lexer {
    chars: Vec<char>,
    pos: usize,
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
            chars: source.chars().collect(),
            pos: 0,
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
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    #[inline]
    fn peek_nth(&self, n: usize) -> Option<char> {
        self.chars.get(self.pos + n).copied()
    }

    #[inline]
    fn bump(&mut self) -> Option<char> {
        let c = self.chars.get(self.pos).copied()?;
        self.pos += 1;
        self.byte_pos += c.len_utf8();
        if c == '\n' {
            self.line = self.line.saturating_add(1);
            self.col = 1;
        } else {
            self.col = self.col.saturating_add(1);
        }
        Some(c)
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
        let c = match self.peek() {
            Some(c) => c,
            None => return Token::new(TokenKind::Eof, self.span_from(start)),
        };

        let kind = if is_ident_start(c) {
            self.lex_ident()
        } else if c.is_ascii_digit() {
            self.lex_number()
        } else {
            match c {
                '"' => self.lex_string(),
                '\'' => self.lex_char(),
                '+' => self.lex_plus(),
                '-' => self.lex_minus(),
                '*' => self.lex_star(),
                '/' => self.lex_slash(),
                '%' => self.lex_percent(),
                '^' => self.lex_caret(),
                '&' => self.lex_amp(),
                '|' => self.lex_pipe(),
                '!' => self.lex_bang(),
                '~' => {
                    self.bump();
                    TokenKind::Tilde
                }
                '=' => self.lex_eq(),
                '<' => self.lex_lt(),
                '>' => self.lex_gt(),
                '.' => self.lex_dot(),
                ':' => self.lex_colon(),
                '?' => {
                    self.bump();
                    TokenKind::Question
                }
                '@' => {
                    self.bump();
                    TokenKind::At
                }
                '(' => {
                    self.bump();
                    TokenKind::LParen
                }
                ')' => {
                    self.bump();
                    TokenKind::RParen
                }
                '{' => {
                    self.bump();
                    TokenKind::LBrace
                }
                '}' => {
                    self.bump();
                    TokenKind::RBrace
                }
                '[' => {
                    self.bump();
                    TokenKind::LBracket
                }
                ']' => {
                    self.bump();
                    TokenKind::RBracket
                }
                '#' => {
                    self.bump();
                    TokenKind::Hash
                }
                ',' => {
                    self.bump();
                    TokenKind::Comma
                }
                ';' => {
                    self.bump();
                    TokenKind::Semicolon
                }
                _ => {
                    self.bump();
                    TokenKind::Error(format!("unexpected character: {:?}", c))
                }
            }
        };
        Token::new(kind, self.span_from(start))
    }

    fn skip_trivia(&mut self) {
        loop {
            match self.peek() {
                Some(c) if c.is_whitespace() => {
                    self.bump();
                }
                Some('/') if self.peek_nth(1) == Some('/') => {
                    self.bump();
                    self.bump();
                    while let Some(c) = self.peek() {
                        if c == '\n' {
                            break;
                        }
                        self.bump();
                    }
                }
                Some('/') if self.peek_nth(1) == Some('*') => self.skip_block_comment(),
                _ => break,
            }
        }
    }

    fn skip_block_comment(&mut self) {
        self.bump();
        self.bump();
        let mut depth = 1u32;
        while depth > 0 {
            match self.peek() {
                Some('*') if self.peek_nth(1) == Some('/') => {
                    self.bump();
                    self.bump();
                    depth -= 1;
                }
                Some('/') if self.peek_nth(1) == Some('*') => {
                    self.bump();
                    self.bump();
                    depth += 1;
                }
                Some(_) => {
                    self.bump();
                }
                None => break,
            }
        }
    }

    fn lex_ident(&mut self) -> TokenKind {
        let mut s = String::new();
        let c = self.bump().expect("invariant: caller checked peek");
        s.push(c);
        while let Some(c) = self.peek() {
            if !is_ident_continue(c) {
                break;
            }
            s.push(c);
            self.bump();
        }
        if s == "_" {
            return TokenKind::Underscore;
        }
        keywords::lookup(&s).unwrap_or(TokenKind::Ident(s))
    }

    fn lex_number(&mut self) -> TokenKind {
        if self.peek() == Some('0') {
            match self.peek_nth(1) {
                Some('x') | Some('X') => return self.lex_radix("0x", 16),
                Some('b') | Some('B') => return self.lex_radix("0b", 2),
                Some('o') | Some('O') => return self.lex_radix("0o", 8),
                _ => {}
            }
        }
        let mut s = String::new();
        let mut is_float = false;
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() || c == '_' {
                s.push(c);
                self.bump();
            } else if c == '.' && !is_float && self.peek_nth(1).is_some_and(|n| n.is_ascii_digit())
            {
                is_float = true;
                s.push('.');
                self.bump();
            } else if (c == 'e' || c == 'E') && !s.is_empty() {
                let n1 = self.peek_nth(1);
                let n2 = self.peek_nth(2);
                let ok = n1.is_some_and(|n| n.is_ascii_digit())
                    || ((n1 == Some('+') || n1 == Some('-'))
                        && n2.is_some_and(|n| n.is_ascii_digit()));
                if !ok {
                    break;
                }
                is_float = true;
                s.push(c);
                self.bump();
                if let Some(sg @ ('+' | '-')) = self.peek() {
                    s.push(sg);
                    self.bump();
                }
                while let Some(d) = self.peek() {
                    if d.is_ascii_digit() || d == '_' {
                        s.push(d);
                        self.bump();
                    } else {
                        break;
                    }
                }
                break;
            } else {
                break;
            }
        }
        if is_float {
            TokenKind::FloatLit(s)
        } else {
            TokenKind::IntLit(s)
        }
    }

    fn lex_radix(&mut self, prefix: &str, radix: u32) -> TokenKind {
        let mut s = String::from(prefix);
        self.bump();
        self.bump();
        let mut any = false;
        while let Some(c) = self.peek() {
            if c == '_' || c.is_digit(radix) {
                s.push(c);
                self.bump();
                any = true;
            } else {
                break;
            }
        }
        if any {
            TokenKind::IntLit(s)
        } else {
            TokenKind::Error(format!("radix prefix `{}` without digits", prefix))
        }
    }

    fn lex_string(&mut self) -> TokenKind {
        self.bump();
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
        self.bump();
        // Disambiguate: `'a'` (char literal) vs `'a` (lifetime identifier)
        // Rule: ident-start char followed by NOT-a-quote -> lifetime
        let first = match self.peek() {
            Some(c) => c,
            None => return TokenKind::Error("unterminated char literal".into()),
        };
        if (first.is_alphabetic() || first == '_') && self.peek_nth(1) != Some('\'') {
            let mut name = String::new();
            while let Some(c) = self.peek() {
                if c.is_alphanumeric() || c == '_' {
                    name.push(c);
                    self.bump();
                } else {
                    break;
                }
            }
            return TokenKind::Lifetime(name);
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
                let hex: String = [hi, lo].iter().collect();
                let v = u8::from_str_radix(&hex, 16)
                    .map_err(|_| format!("invalid hex `\\x{}`", hex))?;
                Ok(Some(v as char))
            }
            Some('u') => {
                if self.bump() != Some('{') {
                    return Err("expected `{` after \\u".into());
                }
                let mut hex = String::new();
                while let Some(c) = self.peek() {
                    if c == '}' {
                        break;
                    }
                    if !c.is_ascii_hexdigit() {
                        return Err("invalid hex digit in \\u{}".into());
                    }
                    hex.push(c);
                    self.bump();
                }
                if self.bump() != Some('}') {
                    return Err("unterminated \\u{}".into());
                }
                let v =
                    u32::from_str_radix(&hex, 16).map_err(|_| format!("invalid \\u{{{}}}", hex))?;
                let ch =
                    char::from_u32(v).ok_or_else(|| format!("invalid code point U+{:X}", v))?;
                Ok(Some(ch))
            }
            Some(other) => Ok(Some(other)),
            None => Err("unterminated escape".into()),
        }
    }

    fn lex_plus(&mut self) -> TokenKind {
        self.bump();
        if self.eat('=') {
            TokenKind::AddAssign
        } else {
            TokenKind::Plus
        }
    }
    fn lex_minus(&mut self) -> TokenKind {
        self.bump();
        match self.peek() {
            Some('=') => {
                self.bump();
                TokenKind::SubAssign
            }
            Some('>') => {
                self.bump();
                TokenKind::Arrow
            }
            _ => TokenKind::Minus,
        }
    }
    fn lex_star(&mut self) -> TokenKind {
        self.bump();
        if self.eat('=') {
            TokenKind::MulAssign
        } else {
            TokenKind::Star
        }
    }
    fn lex_slash(&mut self) -> TokenKind {
        self.bump();
        if self.eat('=') {
            TokenKind::DivAssign
        } else {
            TokenKind::Slash
        }
    }
    fn lex_percent(&mut self) -> TokenKind {
        self.bump();
        if self.eat('=') {
            TokenKind::ModAssign
        } else {
            TokenKind::Percent
        }
    }
    fn lex_caret(&mut self) -> TokenKind {
        self.bump();
        if self.eat('=') {
            TokenKind::XorAssign
        } else {
            TokenKind::Xor
        }
    }
    fn lex_amp(&mut self) -> TokenKind {
        self.bump();
        match self.peek() {
            Some('&') => {
                self.bump();
                TokenKind::AndAnd
            }
            Some('=') => {
                self.bump();
                TokenKind::AndAssign
            }
            _ => TokenKind::And,
        }
    }
    fn lex_pipe(&mut self) -> TokenKind {
        self.bump();
        match self.peek() {
            Some('|') => {
                self.bump();
                TokenKind::OrOr
            }
            Some('=') => {
                self.bump();
                TokenKind::OrAssign
            }
            _ => TokenKind::Or,
        }
    }
    fn lex_bang(&mut self) -> TokenKind {
        self.bump();
        if self.eat('=') {
            TokenKind::Neq
        } else {
            TokenKind::Not
        }
    }
    fn lex_eq(&mut self) -> TokenKind {
        self.bump();
        match self.peek() {
            Some('=') => {
                self.bump();
                TokenKind::Eq
            }
            Some('>') => {
                self.bump();
                TokenKind::FatArrow
            }
            _ => TokenKind::Assign,
        }
    }
    fn lex_lt(&mut self) -> TokenKind {
        self.bump();
        match self.peek() {
            Some('=') => {
                self.bump();
                TokenKind::Le
            }
            Some('<') => {
                self.bump();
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
        self.bump();
        match self.peek() {
            Some('=') => {
                self.bump();
                TokenKind::Ge
            }
            Some('>') => {
                self.bump();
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
        self.bump();
        match self.peek() {
            Some('.') => {
                self.bump();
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
        self.bump();
        if self.eat(':') {
            TokenKind::PathSep
        } else {
            TokenKind::Colon
        }
    }
}

#[inline]
fn is_ident_start(c: char) -> bool {
    c == '_' || unicode_ident::is_xid_start(c)
}

#[inline]
fn is_ident_continue(c: char) -> bool {
    unicode_ident::is_xid_continue(c)
}
