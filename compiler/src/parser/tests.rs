//! Parser integration tests.

use super::parse_source;
use crate::ast::{BinOp, ExprKind, ItemKind, Lit, StmtKind, TyKind};
use crate::diagnostics::Diagnostic;

fn parse_ok(src: &str) -> crate::ast::File {
    match parse_source(src) {
        Ok(f) => f,
        Err(diags) => panic!("expected Ok, got errors: {:#?}", diags),
    }
}

fn parse_err(src: &str) -> Vec<Diagnostic> {
    match parse_source(src) {
        Ok(f) => panic!("expected Err, got file: {:#?}", f),
        Err(diags) => diags,
    }
}

#[test]
fn empty_file() {
    let f = parse_ok("");
    assert!(f.items.is_empty());
}

#[test]
fn simple_fn() {
    let f = parse_ok("fn main() {}");
    assert_eq!(f.items.len(), 1);
    match &f.items[0].kind {
        ItemKind::Fn(sig) => {
            assert_eq!(sig.name, "main");
            assert!(sig.params.is_empty());
            assert!(sig.ret.is_none());
            assert!(sig.body.stmts.is_empty());
            assert!(sig.body.tail.is_none());
        }
        other => panic!("expected Fn, got {:?}", other),
    }
}

#[test]
fn fn_with_params_and_ret() {
    let f = parse_ok("fn add(a: int, b: int) -> int { a }");
    match &f.items[0].kind {
        ItemKind::Fn(sig) => {
            assert_eq!(sig.name, "add");
            assert_eq!(sig.params.len(), 2);
            assert_eq!(sig.params[0].0, "a");
            assert_eq!(sig.params[1].0, "b");
            assert!(sig.ret.is_some());
            assert!(sig.body.tail.is_some());
        }
        other => panic!("expected Fn, got {:?}", other),
    }
}

#[test]
fn struct_def() {
    let f = parse_ok("struct P { x: int, y: int }");
    match &f.items[0].kind {
        ItemKind::Struct(sd) => {
            assert_eq!(sd.name, "P");
            assert_eq!(sd.fields.len(), 2);
            assert_eq!(sd.fields[0].name, "x");
            assert_eq!(sd.fields[1].name, "y");
        }
        other => panic!("expected Struct, got {:?}", other),
    }
}

#[test]
fn enum_def() {
    let f = parse_ok("enum C { A, B(int), C(int, int) }");
    match &f.items[0].kind {
        ItemKind::Enum(ed) => {
            assert_eq!(ed.name, "C");
            assert_eq!(ed.variants.len(), 3);
            assert_eq!(ed.variants[0].payload.len(), 0);
            assert_eq!(ed.variants[1].payload.len(), 1);
            assert_eq!(ed.variants[2].payload.len(), 2);
        }
        other => panic!("expected Enum, got {:?}", other),
    }
}

#[test]
fn use_decl() {
    let f = parse_ok("use foo::bar::baz;");
    match &f.items[0].kind {
        ItemKind::Use(path) => {
            assert_eq!(path, &["foo", "bar", "baz"]);
        }
        other => panic!("expected Use, got {:?}", other),
    }
}

#[test]
fn let_stmt() {
    let f = parse_ok("fn f() { let x = 42; }");
    match &f.items[0].kind {
        ItemKind::Fn(sig) => {
            assert_eq!(sig.body.stmts.len(), 1);
            match &sig.body.stmts[0].kind {
                StmtKind::Let { name, ty, init, .. } => {
                    assert_eq!(name, "x");
                    assert!(ty.is_none());
                    assert!(init.is_some());
                }
                other => panic!("expected Let, got {:?}", other),
            }
        }
        _ => panic!(),
    }
}

#[test]
fn let_with_type() {
    let f = parse_ok("fn f() { let x: int = 42; }");
    match &f.items[0].kind {
        ItemKind::Fn(sig) => match &sig.body.stmts[0].kind {
            StmtKind::Let { ty, .. } => {
                assert!(matches!(
                    ty,
                    Some(t) if matches!(t.kind, TyKind::Path(ref v) if v[0] == "int")
                ));
            }
            other => panic!("expected Let, got {:?}", other),
        },
        _ => panic!(),
    }
}

#[test]
fn return_stmt() {
    let f = parse_ok("fn f() { return 42; }");
    match &f.items[0].kind {
        ItemKind::Fn(sig) => match &sig.body.stmts[0].kind {
            StmtKind::Return(Some(_)) => {}
            other => panic!("expected Return(Some), got {:?}", other),
        },
        _ => panic!(),
    }
}

#[test]
fn tail_expression() {
    let f = parse_ok("fn f() -> int { 42 }");
    match &f.items[0].kind {
        ItemKind::Fn(sig) => {
            assert!(sig.body.stmts.is_empty());
            assert!(sig.body.tail.is_some());
        }
        _ => panic!(),
    }
}

#[test]
fn if_expr_as_tail() {
    let f = parse_ok("fn f() -> int { if x { 1 } else { 0 } }");
    match &f.items[0].kind {
        ItemKind::Fn(sig) => {
            assert!(sig.body.stmts.is_empty());
            match sig.body.tail.as_deref().map(|e| &e.kind) {
                Some(ExprKind::If { .. }) => {}
                other => panic!("expected If tail, got {:?}", other),
            }
        }
        _ => panic!(),
    }
}

#[test]
fn if_else_chain() {
    let f = parse_ok("fn f() { let z = if x { 1 } else if y { 2 } else { 3 }; }");
    match &f.items[0].kind {
        ItemKind::Fn(sig) => {
            assert_eq!(sig.body.stmts.len(), 1);
            match &sig.body.stmts[0].kind {
                StmtKind::Let { init: Some(e), .. } => {
                    assert!(matches!(e.kind, ExprKind::If { .. }));
                }
                other => panic!("expected Let, got {:?}", other),
            }
        }
        _ => panic!(),
    }
}

#[test]
fn binary_precedence() {
    let f = parse_ok("fn f() { 1 + 2 * 3; }");
    match &f.items[0].kind {
        ItemKind::Fn(sig) => match &sig.body.stmts[0].kind {
            StmtKind::Expr(e) => match &e.kind {
                ExprKind::Binary { op, left, right } => {
                    assert_eq!(*op, BinOp::Add);
                    assert!(matches!(left.kind, ExprKind::Lit(_)));
                    assert!(matches!(
                        right.kind,
                        ExprKind::Binary { op: BinOp::Mul, .. }
                    ));
                }
                other => panic!("expected Binary, got {:?}", other),
            },
            other => panic!("expected Expr, got {:?}", other),
        },
        _ => panic!(),
    }
}

#[test]
fn fn_call() {
    let f = parse_ok("fn f() { g(1, 2); }");
    match &f.items[0].kind {
        ItemKind::Fn(sig) => match &sig.body.stmts[0].kind {
            StmtKind::Expr(e) => match &e.kind {
                ExprKind::Call { args, .. } => assert_eq!(args.len(), 2),
                other => panic!("expected Call, got {:?}", other),
            },
            _ => panic!(),
        },
        _ => panic!(),
    }
}

#[test]
fn field_access() {
    let f = parse_ok("fn f() { a.b; }");
    match &f.items[0].kind {
        ItemKind::Fn(sig) => match &sig.body.stmts[0].kind {
            StmtKind::Expr(e) => match &e.kind {
                ExprKind::Field { name, .. } => assert_eq!(name, "b"),
                other => panic!("expected Field, got {:?}", other),
            },
            _ => panic!(),
        },
        _ => panic!(),
    }
}

#[test]
fn index_expr() {
    let f = parse_ok("fn f() { a[0]; }");
    match &f.items[0].kind {
        ItemKind::Fn(sig) => match &sig.body.stmts[0].kind {
            StmtKind::Expr(e) => match &e.kind {
                ExprKind::Index { .. } => {}
                other => panic!("expected Index, got {:?}", other),
            },
            _ => panic!(),
        },
        _ => panic!(),
    }
}

#[test]
fn unary_neg() {
    let f = parse_ok("fn f() { -x; }");
    match &f.items[0].kind {
        ItemKind::Fn(sig) => match &sig.body.stmts[0].kind {
            StmtKind::Expr(e) => {
                assert!(matches!(e.kind, ExprKind::Unary { .. }));
            }
            _ => panic!(),
        },
        _ => panic!(),
    }
}

#[test]
fn tuple_literal() {
    let f = parse_ok("fn f() { (1, 2, 3); }");
    match &f.items[0].kind {
        ItemKind::Fn(sig) => match &sig.body.stmts[0].kind {
            StmtKind::Expr(e) => match &e.kind {
                ExprKind::Tuple(t) => assert_eq!(t.len(), 3),
                other => panic!("expected Tuple, got {:?}", other),
            },
            _ => panic!(),
        },
        _ => panic!(),
    }
}

#[test]
fn array_literal() {
    let f = parse_ok("fn f() { [1, 2, 3]; }");
    match &f.items[0].kind {
        ItemKind::Fn(sig) => match &sig.body.stmts[0].kind {
            StmtKind::Expr(e) => match &e.kind {
                ExprKind::Array(a) => assert_eq!(a.len(), 3),
                other => panic!("expected Array, got {:?}", other),
            },
            _ => panic!(),
        },
        _ => panic!(),
    }
}

#[test]
fn string_lit() {
    let f = parse_ok(r#"fn f() { "hello"; }"#);
    match &f.items[0].kind {
        ItemKind::Fn(sig) => match &sig.body.stmts[0].kind {
            StmtKind::Expr(e) => match &e.kind {
                ExprKind::Lit(Lit::Str(s)) => assert_eq!(s, "hello"),
                other => panic!("expected Str, got {:?}", other),
            },
            _ => panic!(),
        },
        _ => panic!(),
    }
}

#[test]
fn bangla_keyword_fn() {
    let f = parse_ok("ফাংশন main() {}");
    match &f.items[0].kind {
        ItemKind::Fn(sig) => assert_eq!(sig.name, "main"),
        _ => panic!(),
    }
}

#[test]
fn fn_type_in_param() {
    let f = parse_ok("fn apply(f: fn(int) -> int) {}");
    match &f.items[0].kind {
        ItemKind::Fn(sig) => {
            assert_eq!(sig.params.len(), 1);
            assert!(matches!(sig.params[0].1.kind, TyKind::Fn { .. }));
        }
        _ => panic!(),
    }
}

#[test]
fn error_missing_brace() {
    let diags = parse_err("fn f() {");
    assert!(!diags.is_empty());
}

#[test]
fn error_missing_ident() {
    let diags = parse_err("fn () {}");
    assert!(!diags.is_empty());
}

#[test]
fn error_bad_let() {
    let diags = parse_err("fn f() { let = 5; }");
    assert!(!diags.is_empty());
}

#[test]
fn let_mut_stmt() {
    let f = parse_ok("fn f() { let mut x = 5; }");
    match &f.items[0].kind {
        ItemKind::Fn(sig) => match &sig.body.stmts[0].kind {
            StmtKind::Let { mutable, name, .. } => {
                assert!(*mutable);
                assert_eq!(name, "x");
            }
            other => panic!("expected Let, got {:?}", other),
        },
        _ => panic!(),
    }
}

#[test]
fn assign_stmt() {
    let f = parse_ok("fn f() { x = 5; }");
    match &f.items[0].kind {
        ItemKind::Fn(sig) => match &sig.body.stmts[0].kind {
            StmtKind::Assign { .. } => {}
            other => panic!("expected Assign, got {:?}", other),
        },
        _ => panic!(),
    }
}

#[test]
fn while_stmt() {
    let f = parse_ok("fn f() { while true { } }");
    match &f.items[0].kind {
        ItemKind::Fn(sig) => match &sig.body.stmts[0].kind {
            StmtKind::While { .. } => {}
            other => panic!("expected While, got {:?}", other),
        },
        _ => panic!(),
    }
}

#[test]
fn for_range_stmt() {
    let f = parse_ok("fn f() { for i in 0..10 { } }");
    match &f.items[0].kind {
        ItemKind::Fn(sig) => {
            // Desugared shape:
            //   stmt[0] = let mut __for_range_N = 0;
            //   stmt[1] = while __for_range_N < 10 { let i = __for_range_N; ... }
            assert!(
                sig.body.stmts.len() >= 2,
                "expected init + while, got {} stmts",
                sig.body.stmts.len()
            );
            match &sig.body.stmts[0].kind {
                StmtKind::Let { name, mutable, .. } => {
                    assert!(name.starts_with("__for_range_"), "init name: {}", name);
                    assert!(*mutable, "init must be mutable");
                }
                other => panic!("expected Let init, got {:?}", other),
            }
            match &sig.body.stmts[1].kind {
                StmtKind::While { body, .. } => {
                    match &body.stmts[0].kind {
                        StmtKind::Let { name, .. } => assert_eq!(name, "i"),
                        other => panic!("expected let i, got {:?}", other),
                    }
                }
                other => panic!("expected While, got {:?}", other),
            }
        }
        _ => panic!(),
    }
}


#[test]
fn hw_module_basic() {
    let f = parse_ok("module adder(input a, input b, output sum) { assign sum = a; }");
    let hw = f
        .items
        .iter()
        .find_map(|i| match &i.kind {
            ItemKind::Hw(m) => Some(m),
            _ => None,
        })
        .expect("expected HwModule");
    assert_eq!(hw.name, "adder");
    assert_eq!(hw.ports.len(), 3);
    assert_eq!(hw.body.len(), 1);
}

#[test]
fn hw_module_parses() {
    let src = "module mux2(input sel, input d0, input d1, output y) { assign y = d0; }";
    let f = parse_ok(src);
    assert!(f.items.iter().any(|i| matches!(&i.kind, ItemKind::Hw(_))));
}
#[test]
fn parses_mod_decl() {
    let file = parse_source("mod foo; fn main() -> int { return 0; }").expect("parse");
    let has_mod = file.items.iter().any(|i| matches!(&i.kind, crate::ast::ItemKind::Mod(n) if n == "foo"));
    assert!(has_mod, "expected ItemKind::Mod(foo)");
}

#[test]
fn parses_use_path() {
    let file = parse_source("use foo::bar::baz; fn main() -> int { return 0; }").expect("parse");
    let has_use = file.items.iter().any(|i| matches!(&i.kind, crate::ast::ItemKind::Use(p) if p == &vec!["foo".to_string(), "bar".to_string(), "baz".to_string()]));
    assert!(has_use, "expected ItemKind::Use([foo, bar, baz])");
}

#[test]
fn parses_mod_and_use_together() {
    let file = parse_source("mod foo; use foo::helper; fn main() -> int { return 0; }").expect("parse");
    assert_eq!(file.items.len(), 3, "expected 3 items: mod, use, fn");
}

#[test]
fn pub_fn_parses() {
    let file = parse_source("pub fn helper() -> int { return 0; } fn main() -> int { return 0; }").expect("parse");
    let helper = file.items.iter().find(|i| matches!(&i.kind, crate::ast::ItemKind::Fn(s) if s.name == "helper")).expect("helper");
    assert!(helper.is_pub, "helper should be pub");
    let main_fn = file.items.iter().find(|i| matches!(&i.kind, crate::ast::ItemKind::Fn(s) if s.name == "main")).expect("main");
    assert!(!main_fn.is_pub, "main should not be pub");
}

#[test]
fn pub_struct_parses() {
    let file = parse_source("pub struct S { n: int }").expect("parse");
    let s = file.items.iter().find(|i| matches!(&i.kind, crate::ast::ItemKind::Struct(sd) if sd.name == "S")).expect("S");
    assert!(s.is_pub, "S should be pub");
}

#[test]
fn private_by_default() {
    let file = parse_source("fn f() -> int { return 0; } struct S { n: int }").expect("parse");
    for item in &file.items {
        assert!(!item.is_pub, "items should default to non-pub");
    }
}

#[test]
fn parse_closure_typed_param() {
    let file = parse_source("fn main() -> int { let f = |x: int| x + 1; return 0; }").expect("parse");
    let _ = file;
}

#[test]
fn parse_closure_with_ret() {
    let file = parse_source("fn main() -> int { let f = |x: int| -> int { x + 1 }; return 0; }").expect("parse");
    let _ = file;
}

#[test]
fn parse_closure_untyped_param_err() {
    let res = parse_source("fn main() -> int { let f = |x| x + 1; return 0; }");
    assert!(res.is_err(), "untyped closure param should error in MVP");
}

#[test]
fn parse_closure_two_params() {
    let file = parse_source("fn main() -> int { let f = |a: int, b: int| a + b; return 0; }").expect("parse");
    let _ = file;
}

#[test]
fn compound_assign_add_parses() {
    let file = parse_source("fn main() -> int { let mut x = 0; x += 5; return x; }").expect("parse");
    let _ = file;
}

#[test]
fn compound_assign_sub_parses() {
    let file = parse_source("fn main() -> int { let mut x = 10; x -= 3; return x; }").expect("parse");
    let _ = file;
}

#[test]
fn compound_assign_mul_parses() {
    let file = parse_source("fn main() -> int { let mut x = 5; x *= 2; return x; }").expect("parse");
    let _ = file;
}

#[test]
fn compound_assign_div_parses() {
    let file = parse_source("fn main() -> int { let mut x = 10; x /= 2; return x; }").expect("parse");
    let _ = file;
}

#[test]
fn compound_assign_mod_parses() {
    let file = parse_source("fn main() -> int { let mut x = 10; x %= 3; return x; }").expect("parse");
    let _ = file;
}
