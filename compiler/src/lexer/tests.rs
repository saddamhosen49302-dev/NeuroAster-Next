//! Lexer unit tests.

use super::{Lexer, TokenKind};

fn kinds(src: &str) -> Vec<TokenKind> {
    let mut lx = Lexer::new(src);
    let mut out = Vec::new();
    loop {
        let t = lx.next_token();
        if t.kind == TokenKind::Eof {
            out.push(TokenKind::Eof);
            break;
        }
        out.push(t.kind);
    }
    out
}

fn one(src: &str) -> TokenKind {
    let v = kinds(src);
    assert_eq!(v.len(), 2, "expected one token, got {:?}", v);
    v[0].clone()
}

#[test]
fn bom_is_skipped() {
    let src = "\u{FEFF}fn main() {}";
    let ks = kinds(src);
    assert_eq!(ks[0], TokenKind::Fn);
    assert_eq!(ks.last(), Some(&TokenKind::Eof));
}

#[test]
fn empty_input() {
    assert_eq!(kinds(""), vec![TokenKind::Eof]);
}

#[test]
fn all_english_keywords() {
    for (src, want) in [
        ("let", TokenKind::Let),
        ("fn", TokenKind::Fn),
        ("if", TokenKind::If),
        ("else", TokenKind::Else),
        ("while", TokenKind::While),
        ("for", TokenKind::For),
        ("return", TokenKind::Return),
        ("struct", TokenKind::Struct),
        ("enum", TokenKind::Enum),
        ("trait", TokenKind::Trait),
        ("impl", TokenKind::Impl),
        ("use", TokenKind::Use),
        ("mod", TokenKind::Mod),
        ("extern", TokenKind::Extern),
        ("unsafe", TokenKind::Unsafe),
        ("pub", TokenKind::Pub),
        ("self", TokenKind::SelfTok),
        ("super", TokenKind::Super),
        ("as", TokenKind::As),
        ("in", TokenKind::In),
        ("type", TokenKind::Type),
        ("ref", TokenKind::Ref),
        ("mut", TokenKind::Mut),
        ("move", TokenKind::Move),
        ("static", TokenKind::Static),
        ("const", TokenKind::Const),
        ("async", TokenKind::Async),
        ("await", TokenKind::Await),
        ("loop", TokenKind::Loop),
        ("break", TokenKind::Break),
        ("continue", TokenKind::Continue),
        ("match", TokenKind::Match),
        ("crate", TokenKind::Crate),
        ("union", TokenKind::Union),
    ] {
        assert_eq!(one(src), want, "keyword {}", src);
    }
}

#[test]
fn all_bangla_keywords() {
    for (src, want) in [
        ("ফাংশন", TokenKind::FnBangla),
        ("যদি", TokenKind::IfBangla),
        ("নাহলে", TokenKind::ElseBangla),
        ("যতক্ষণ", TokenKind::WhileBangla),
        ("জন্য", TokenKind::ForBangla),
        ("ফিরাও", TokenKind::ReturnBangla),
        ("সংরক্ষণ", TokenKind::LetBangla),
        ("দেখাও", TokenKind::PrintBangla),
        ("ব্লিঙ্ক", TokenKind::BlinkBangla),
        ("চেষ্টা", TokenKind::TryBangla),
        ("ধরা", TokenKind::CatchBangla),
        ("নিক্ষেপ", TokenKind::ThrowBangla),
        ("সত্য", TokenKind::TrueBangla),
        ("মিথ্যা", TokenKind::FalseBangla),
        ("গঠন", TokenKind::StructBangla),
        ("তালিকা", TokenKind::EnumBangla),
        ("বাস্তবায়ন", TokenKind::ImplBangla),
        ("ব্যবহার", TokenKind::UseBangla),
        ("মডিউল", TokenKind::ModBangla),
        ("লুপ", TokenKind::LoopBangla),
        ("থামাও", TokenKind::BreakBangla),
        ("চালিয়ে_যাও", TokenKind::ContinueBangla),
    ] {
        assert_eq!(one(src), want, "Bangla keyword {}", src);
    }
}

#[test]
fn bangla_identifiers_with_combining_marks() {
    assert!(matches!(one("কি"), TokenKind::Ident(s) if s == "কি"));
    assert!(matches!(one("নাম"), TokenKind::Ident(s) if s == "নাম"));
    assert!(matches!(one("বাংলা_ভেরিয়েবল"), TokenKind::Ident(s) if s == "বাংলা_ভেরিয়েবল"));
}

#[test]
fn identifiers() {
    for s in ["foo", "bar", "_x", "x_", "a1", "Hello_World"] {
        assert!(
            matches!(one(s), TokenKind::Ident(ref t) if t == s),
            "ident {}",
            s
        );
    }
}

#[test]
fn underscore_alone() {
    assert_eq!(one("_"), TokenKind::Underscore);
}

#[test]
fn int_literals() {
    for (s, want) in [
        ("0", "0"),
        ("42", "42"),
        ("1_000_000", "1_000_000"),
        ("0xFF", "0xFF"),
        ("0xdead_beef", "0xdead_beef"),
        ("0b1010", "0b1010"),
        ("0o755", "0o755"),
    ] {
        assert!(
            matches!(one(s), TokenKind::IntLit(ref t) if t == want),
            "int {}",
            s
        );
    }
}

#[test]
fn float_literals() {
    for (s, want) in [
        ("3.14", "3.14"),
        ("0.5", "0.5"),
        ("1e10", "1e10"),
        ("1.5e-3", "1.5e-3"),
        ("2E+5", "2E+5"),
    ] {
        assert!(
            matches!(one(s), TokenKind::FloatLit(ref t) if t == want),
            "float {}",
            s
        );
    }
}

#[test]
fn number_then_ident_is_not_one_token() {
    assert_eq!(
        kinds("1x"),
        vec![
            TokenKind::IntLit("1".into()),
            TokenKind::Ident("x".into()),
            TokenKind::Eof
        ]
    );
}

#[test]
fn string_literals() {
    assert_eq!(one(r#""hello""#), TokenKind::StringLit("hello".into()));
    assert_eq!(one(r#""""#), TokenKind::StringLit("".into()));
    assert_eq!(one(r#""a\nb\tc""#), TokenKind::StringLit("a\nb\tc".into()));
    assert_eq!(
        one(r#""unicode: \u{1F600}""#),
        TokenKind::StringLit("unicode: 😀".into())
    );
    assert_eq!(one("\"হ্যালো\""), TokenKind::StringLit("হ্যালো".into()));
}

#[test]
fn char_literals() {
    assert_eq!(one("'a'"), TokenKind::CharLit('a'));
    assert_eq!(one(r"'\n'"), TokenKind::CharLit('\n'));
    assert_eq!(one(r"'\''"), TokenKind::CharLit('\''));
}

#[test]
fn line_comment_is_skipped() {
    assert_eq!(kinds("// hi\nlet"), vec![TokenKind::Let, TokenKind::Eof]);
}

#[test]
fn block_comment_is_skipped() {
    assert_eq!(
        kinds("/* a /* b */ c */ let"),
        vec![TokenKind::Let, TokenKind::Eof]
    );
}

#[test]
fn operators_full_matrix() {
    let cases = [
        ("+", TokenKind::Plus),
        ("+=", TokenKind::AddAssign),
        ("-", TokenKind::Minus),
        ("-=", TokenKind::SubAssign),
        ("->", TokenKind::Arrow),
        ("*", TokenKind::Star),
        ("*=", TokenKind::MulAssign),
        ("/", TokenKind::Slash),
        ("/=", TokenKind::DivAssign),
        ("%", TokenKind::Percent),
        ("%=", TokenKind::ModAssign),
        ("^", TokenKind::Xor),
        ("^=", TokenKind::XorAssign),
        ("&", TokenKind::And),
        ("&=", TokenKind::AndAssign),
        ("&&", TokenKind::AndAnd),
        ("|", TokenKind::Or),
        ("|=", TokenKind::OrAssign),
        ("||", TokenKind::OrOr),
        ("!", TokenKind::Not),
        ("!=", TokenKind::Neq),
        ("=", TokenKind::Assign),
        ("==", TokenKind::Eq),
        ("=>", TokenKind::FatArrow),
        ("<", TokenKind::Lt),
        ("<=", TokenKind::Le),
        ("<<", TokenKind::LeftShift),
        ("<<=", TokenKind::ShlAssign),
        (">", TokenKind::Gt),
        (">=", TokenKind::Ge),
        (">>", TokenKind::RightShift),
        (">>=", TokenKind::ShrAssign),
        (".", TokenKind::Dot),
        ("..", TokenKind::DotDot),
        ("...", TokenKind::DotDotDot),
        ("::", TokenKind::PathSep),
        ("(", TokenKind::LParen),
        (")", TokenKind::RParen),
        ("{", TokenKind::LBrace),
        ("}", TokenKind::RBrace),
        ("[", TokenKind::LBracket),
        ("]", TokenKind::RBracket),
        (",", TokenKind::Comma),
        (";", TokenKind::Semicolon),
        (":", TokenKind::Colon),
    ];
    for (src, want) in cases {
        let got = one(src);
        assert_eq!(&got, &want, "operator {}", src);
    }
}

#[test]
fn longest_match_first() {
    assert_eq!(one("<<="), TokenKind::ShlAssign);
    assert_eq!(one("..."), TokenKind::DotDotDot);
    assert_eq!(one("&&"), TokenKind::AndAnd);
}

#[test]
fn mixed_full_program() {
    let src = r#"
        fn add(a: int, b: int) -> int { return a + b; }
        ফাংশন main() -> int {
            সংরক্ষণ x = add(1, 2);
            দেখাও("x = ", x);
            return 0;
        }
    "#;
    let ks = kinds(src);
    assert!(ks.contains(&TokenKind::Fn));
    assert!(ks.contains(&TokenKind::FnBangla));
    assert!(ks.contains(&TokenKind::LetBangla));
    assert!(ks.contains(&TokenKind::PrintBangla));
    assert!(ks.contains(&TokenKind::Arrow));
    assert_eq!(ks.last(), Some(&TokenKind::Eof));
}

#[test]
fn error_on_unterminated_string() {
    let mut lx = Lexer::new("\"abc");
    assert!(matches!(lx.next_token().kind, TokenKind::Error(_)));
}

#[test]
fn error_on_unknown_char() {
    // `#` is now TokenKind::Hash (attribute marker, see parser/mod.rs:307).
    // The _ => fallback fires only for characters that cannot begin any token.
    assert!(matches!(one("\u{00A7}"), TokenKind::Error(_)));
}

#[test]
fn span_tracks_bytes() {
    let mut lx = Lexer::new("let x");
    let t1 = lx.next_token();
    assert_eq!(t1.kind, TokenKind::Let);
    assert_eq!((t1.span.start, t1.span.end), (0, 3));
    let t2 = lx.next_token();
    assert!(matches!(t2.kind, TokenKind::Ident(ref s) if s == "x"));
    assert_eq!((t2.span.start, t2.span.end), (4, 5));
}

#[test]
fn span_tracks_bytes_for_bangla() {
    let mut lx = Lexer::new("যদি x");
    let t1 = lx.next_token();
    assert_eq!(t1.kind, TokenKind::IfBangla);
    assert_eq!(t1.span.start, 0);
    assert_eq!(t1.span.end, "যদি".len());
}
