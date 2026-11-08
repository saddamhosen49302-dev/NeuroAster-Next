//! Keyword lookup tables.

use super::token::TokenKind;

/// Map an identifier to a keyword, if any.
pub fn lookup(s: &str) -> Option<TokenKind> {
    use TokenKind::*;
    Some(match s {
        // English
        "let" => Let, "fn" => Fn, "if" => If, "else" => Else,
        "while" => While, "for" => For, "return" => Return,
        "struct" => Struct, "enum" => Enum, "trait" => Trait,
        "impl" => Impl, "use" => Use, "mod" => Mod,
        "extern" => Extern, "unsafe" => Unsafe, "pub" => Pub,
        "self" => SelfTok, "super" => Super, "as" => As, "in" => In,
        "type" => Type, "ref" => Ref, "mut" => Mut, "move" => Move,
        "static" => Static, "const" => Const, "async" => Async,
        "await" => Await, "loop" => Loop, "break" => Break,
        "continue" => Continue, "match" => Match, "crate" => Crate,
        "union" => Union,
        "true" => BoolLit(true), "false" => BoolLit(false),

        // RTL
        "module" => Module, "endmodule" => Endmodule,
        "input" => Input, "output" => Output, "inout" => Inout,
        "wire" => Wire, "reg" => Reg, "assign" => HwAssign,
        "always" => Always, "posedge" => Posedge, "negedge" => Negedge,
        "parameter" => Parameter, "localparam" => LocalParam,

        // Bangla
        "ফাংশন" => FnBangla, "যদি" => IfBangla, "নাহলে" => ElseBangla,
        "যতক্ষণ" => WhileBangla, "জন্য" => ForBangla, "ফিরাও" => ReturnBangla, "ফেরত" => ReturnBangla,
        "সংরক্ষণ" => LetBangla, "দেখাও" => PrintBangla,
        "ব্লিঙ্ক" => BlinkBangla, "চেষ্টা" => TryBangla, "ধরা" => CatchBangla,
        "নিক্ষেপ" => ThrowBangla, "সত্য" => TrueBangla, "মিথ্যা" => FalseBangla,
        "গঠন" => StructBangla, "তালিকা" => EnumBangla,
        "বাস্তবায়ন" => ImplBangla, "ব্যবহার" => UseBangla,
        "মডিউল" => ModBangla, "লুপ" => LoopBangla, "থামাও" => BreakBangla,
        "চালিয়ে_যাও" => ContinueBangla,

        _ => return None,
    })
}