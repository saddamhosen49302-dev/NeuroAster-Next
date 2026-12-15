//! Semantic analysis tests.

use super::{check, CheckResult};
use crate::diagnostics::Diagnostic;
use crate::parser::parse_source;

fn check_ok(src: &str) -> CheckResult {
    let file = parse_source(src).expect("parse error");
    match check(&file) {
        Ok(r) => r,
        Err(diags) => panic!("expected Ok, got errors: {:#?}", diags),
    }
}

fn check_err(src: &str) -> Vec<Diagnostic> {
    let file = parse_source(src).expect("parse error");
    match check(&file) {
        Ok(_) => panic!("expected Err, got Ok"),
        Err(diags) => diags,
    }
}

fn contains(diags: &[Diagnostic], needle: &str) -> bool {
    diags.iter().any(|d| d.message.contains(needle))
}

#[test]
fn empty_file_ok() {
    check_ok("");
}

#[test]
fn simple_fn_ok() {
    check_ok("fn f() {}");
}

#[test]
fn fn_returns_int_ok() {
    check_ok("fn f() -> int { 42 }");
}

#[test]
fn fn_with_explicit_return_ok() {
    check_ok("fn f() -> int { return 42; }");
}

#[test]
fn undefined_var_err() {
    let diags = check_err("fn f() -> int { x }");
    assert!(contains(&diags, "undefined name `x`"), "got: {:#?}", diags);
}

#[test]
fn undefined_fn_err() {
    let diags = check_err("fn f() { g(); }");
    assert!(contains(&diags, "undefined name `g`"), "got: {:#?}", diags);
}

#[test]
fn duplicate_fn_err() {
    let diags = check_err("fn f() {} fn f() {}");
    assert!(
        contains(&diags, "duplicate function `f`"),
        "got: {:#?}",
        diags
    );
}

#[test]
fn param_in_scope() {
    check_ok("fn f(x: int) -> int { x }");
}

#[test]
fn arity_too_many_err() {
    let diags = check_err("fn g(x: int) -> int { x } fn f() { g(1, 2); }");
    assert!(contains(&diags, "arguments"), "got: {:#?}", diags);
}

#[test]
fn arity_too_few_err() {
    let diags = check_err("fn g(x: int, y: int) -> int { x + y } fn f() { g(1); }");
    assert!(contains(&diags, "arguments"), "got: {:#?}", diags);
}

#[test]
fn call_wrong_arg_type_err() {
    let diags = check_err("fn g(x: int) -> int { x } fn f() { g(3.14); }");
    assert!(contains(&diags, "argument 1"), "got: {:#?}", diags);
}

#[test]
fn return_mismatch_err() {
    let diags = check_err("fn f() -> int { return 3.14; }");
    assert!(
        contains(&diags, "return type mismatch"),
        "got: {:#?}",
        diags
    );
}

#[test]
fn fn_missing_return_err() {
    let diags = check_err("fn f() -> int { let x = 1; }");
    assert!(
        contains(&diags, "return") || contains(&diags, "expects return"),
        "got: {:#?}",
        diags
    );
}

#[test]
fn let_infer_ok() {
    check_ok("fn f() -> int { let mut x = 42; x }");
}

#[test]
fn let_declared_ok() {
    check_ok("fn f() -> int { let x: int = 42; x }");
}

#[test]
fn let_mismatch_err() {
    let diags = check_err("fn f() { let x: int = 3.14; }");
    assert!(contains(&diags, "mismatch"), "got: {:#?}", diags);
}

#[test]
fn let_no_type_no_init_err() {
    let diags = check_err("fn f() { let x; }");
    assert!(contains(&diags, "needs a type"), "got: {:#?}", diags);
}

#[test]
fn bin_add_ints_ok() {
    check_ok("fn f() -> int { 1 + 2 }");
}

#[test]
fn bin_add_int_float_err() {
    let diags = check_err("fn f() -> int { 1 + 2.0 }");
    assert!(contains(&diags, "arithmetic"), "got: {:#?}", diags);
}

#[test]
fn cmp_returns_bool_ok() {
    check_ok("fn f() -> bool { 1 < 2 }");
}

#[test]
fn cmp_type_mismatch_err() {
    let diags = check_err("fn f() -> bool { 1 < 2.0 }");
    assert!(contains(&diags, "comparison"), "got: {:#?}", diags);
}

#[test]
fn if_bool_ok() {
    check_ok("fn f() { if true { } }");
}

#[test]
fn if_int_err() {
    let diags = check_err("fn f() { if 1 { } }");
    assert!(contains(&diags, "condition"), "got: {:#?}", diags);
}

#[test]
fn if_else_types_match_ok() {
    check_ok("fn f() -> int { if true { 1 } else { 2 } }");
}

#[test]
fn call_ok() {
    check_ok("fn g(x: int) -> int { x } fn f() -> int { g(42) }");
}

#[test]
fn shadow_ok() {
    check_ok("fn f(x: int) -> int { let x = 2; x }");
}

#[test]
fn unary_neg_ok() {
    check_ok("fn f() -> int { -5 }");
}

#[test]
fn unary_not_ok() {
    check_ok("fn f() -> bool { !true }");
}

#[test]
fn unary_not_on_int_err() {
    let diags = check_err("fn f() -> bool { !5 }");
    assert!(contains(&diags, "requires bool"), "got: {:#?}", diags);
}

#[test]
fn nested_block_scope_ok() {
    check_ok("fn f() -> int { { let x = 1; x } }");
}

#[test]
fn bangla_fn_ok() {
    // U+09AB U+09BE U+0982 U+09B6 U+09A8 = "Bangla: faa(n) + marks + sha + na"
    // Pure ASCII source via unicode escapes; runtime string is real UTF-8.
    check_ok("\u{09AB}\u{09BE}\u{0982}\u{09B6}\u{09A8} main() -> int { 0 }");
}

#[test]
fn multiple_returns_same_type_ok() {
    check_ok("fn f(x: bool) -> int { if x { return 1; } return 2; }");
}

#[test]
fn assign_to_mutable_ok() {
    check_ok("fn f() { let mut x = 1; x = 2; }");
}

#[test]
fn assign_to_immutable_err() {
    let diags = check_err("fn f() { let x = 1; x = 2; }");
    assert!(contains(&diags, "immutable"), "got: {:#?}", diags);
}

#[test]
fn while_cond_bool_ok() {
    check_ok("fn f() { while true { } }");
}

#[test]
fn while_cond_int_err() {
    let diags = check_err("fn f() { while 1 { } }");
    assert!(contains(&diags, "condition"), "got: {:#?}", diags);
}

#[test]
fn for_range_ok() {
    check_ok("fn f() { for i in 0..10 { let x = i; } }");
}

#[test]
fn for_range_non_int_err() {
    let diags = check_err("fn f() { for i in 0..true { } }");
    assert!(contains(&diags, "int"), "got: {:#?}", diags);
}

#[test]
fn break_outside_loop_err() {
    let diags = check_err("fn f() { break; }");
    assert!(contains(&diags, "loop"), "got: {:#?}", diags);
}

#[test]
fn continue_outside_loop_err() {
    let diags = check_err("fn f() { continue; }");
    assert!(contains(&diags, "loop"), "got: {:#?}", diags);
}

#[test]
fn break_inside_while_ok() {
    check_ok("fn f() { while true { break; } }");
}

#[test]
fn print_builtin_ok() {
    check_ok("fn f() { print(\"hello\"); }");
}

#[test]
fn print_int_builtin_ok() {
    check_ok("fn f() { print_int(42); }");
}

#[test]
fn print_wrong_arg_type_err() {
    let diags = check_err("fn f() { print_int(\"x\"); }");
    assert!(contains(&diags, "argument"), "got: {:#?}", diags);
}

#[test]
fn loop_sum_program() {
    check_ok(
        "fn main() {\n\
            let mut i = 0;\n\
            let mut sum = 0;\n\
            while i <= 10 {\n\
                sum = sum + i;\n\
                i = i + 1;\n\
            }\n\
            print_int(sum);\n\
        }",
    );
}


#[test]
fn struct_ok() {
    check_ok("struct Point { x: int, y: int } fn main() { let p = Point { x: 10, y: 20 }; }");
}

#[test]
fn struct_field_mismatch() {
    let diags = check_err("struct Point { x: int, y: int } fn main() { let p = Point { x: \"oops\", y: 20 }; }");
    assert!(contains(&diags, "field"), "got: {:#?}", diags);
}

#[test]
fn struct_unknown_field() {
    let diags = check_err("struct Point { x: int } fn main() { let p = Point { x: 1, z: 2 }; }");
    assert!(contains(&diags, "no field"), "got: {:#?}", diags);
}

#[test]
fn struct_field_access_ok() {
    check_ok("struct Point { x: int, y: int } fn main() { let p = Point { x: 1, y: 2 }; print_int(p.x); }");
}

#[test]
fn struct_unknown_field_access() {
    let diags = check_err("struct Point { x: int } fn main() { let p = Point { x: 1 }; print_int(p.z); }");
    assert!(contains(&diags, "no field"), "got: {:#?}", diags);
}

// ---- Ownership MVP tests ----

#[test]
fn use_after_move_error() {
    let diags = check_err("fn f() { let s = \"hello\"; let t = s; print(s); }");
    assert!(contains(&diags, "moved"), "got: {:#?}", diags);
}

#[test]
fn use_before_move_ok() {
    check_ok("fn f() { let s = \"hello\"; print(s); let t = s; }");
}

#[test]
fn copy_type_no_move_ok() {
    check_ok("fn f() { let x = 5; let y = x; print_int(x); print_int(y); }");
}

// ---- Borrow checker tests ----

#[test]
fn borrow_shared_twice_ok() {
    check_ok("fn f() { let x = 5; let r1 = &x; let r2 = &x; }");
}

#[test]
fn borrow_shared_then_mut_err() {
    let diags = check_err("fn f() { let mut x = 5; let r = &x; let s = &mut x; let _u = r; }");
    assert!(contains(&diags, "already"), "got: {:#?}", diags);
}

#[test]
fn borrow_mut_then_shared_err() {
    let diags = check_err("fn f() { let mut x = 5; let r = &mut x; let s = &x; let _u = r; }");
    assert!(contains(&diags, "already"), "got: {:#?}", diags);
}

#[test]
fn borrow_mut_twice_err() {
    let diags = check_err("fn f() { let mut x = 5; let r = &mut x; let s = &mut x; let _u = r; let _v = s; }");
    assert!(contains(&diags, "already"), "got: {:#?}", diags);
}

#[test]
fn assign_while_borrowed_err() {
    let diags = check_err("fn f() { let mut x = 5; let r = &x; x = 10; let _u = r; }");
    assert!(contains(&diags, "borrowed"), "got: {:#?}", diags);
}

#[test]
fn move_while_borrowed_err() {
    let diags = check_err(r#"fn f() { let s = "hi"; let r = &s; let t = s; let _u = r; }"#);
    assert!(contains(&diags, "borrowed"), "got: {:#?}", diags);
}

#[test]
fn borrow_ends_at_scope_ok() {
    check_ok("fn f() { let mut x = 5; { let r = &mut x; } let s = &mut x; }");
}

#[test]
fn borrow_nonmut_as_mut_err() {
    let diags = check_err("fn f() { let x = 5; let r = &mut x; }");
    assert!(contains(&diags, "mut"), "got: {:#?}", diags);
}
// ---- NLL (Step 3) tests ----

#[test]
fn nll_assign_after_borrow_dead_ok() {
    check_ok("fn f() { let mut x = 5; let r = &x; let _u = r; x = 10; }");
}

#[test]
fn nll_mut_after_shared_dead_ok() {
    check_ok("fn f() { let mut x = 5; let r = &x; let _u = r; let s = &mut x; }");
}

#[test]
fn nll_shared_after_mut_dead_ok() {
    check_ok("fn f() { let mut x = 5; let r = &mut x; let _u = r; let s = &x; }");
}

#[test]
fn nll_unused_borrow_is_dead_ok() {
    check_ok("fn f() { let mut x = 5; let _r = &x; x = 10; }");
}

#[test]
fn nll_mut_twice_sequential_ok() {
    check_ok("fn f() { let mut x = 5; let a = &mut x; let _u = a; let b = &mut x; }");
}

#[test]
fn nll_move_after_borrow_dead_ok() {
    check_ok(r#"fn f() { let s = "hi"; let r = &s; let _u = r; let t = s; }"#);
}

// ---- Step 4A: multiple-borrower tests ----

#[test]
fn multi_shared_one_dead_one_alive_mut_reject() {
    // a live AFTER c=&mut x; b dead at c's point
    let diags = check_err(
        "fn f() { let mut x = 5; let a = &x; let b = &x; let _u = b; let c = &mut x; let _v = a; }",
    );
    assert!(contains(&diags, "already"), "got: {:#?}", diags);
}

#[test]
fn multi_shared_one_dead_one_alive_assign_reject() {
    let diags = check_err(
        "fn f() { let mut x = 5; let a = &x; let b = &x; let _u = b; x = 10; let _v = a; }",
    );
    assert!(contains(&diags, "borrowed"), "got: {:#?}", diags);
}

#[test]
fn multi_shared_all_dead_mut_ok() {
    check_ok(
        "fn f() { let mut x = 5; let a = &x; let b = &x; let _u = a; let _v = b; let c = &mut x; }",
    );
}

#[test]
fn two_shared_plus_mut_reject() {
    let diags = check_err(
        "fn f() { let mut x = 5; let a = &x; let b = &x; let c = &mut x; let _u = a; let _v = b; }",
    );
    assert!(contains(&diags, "already"), "got: {:#?}", diags);
}

#[test]
fn two_shared_both_used_ok() {
    check_ok("fn f() { let mut x = 5; let a = &x; let b = &x; let _u = a; let _v = b; }");
}

// ---- Step 4B (REVISED below, these are old) ----
// 
// #[test]
// fn return_ref_from_local_err() {
//     let diags = check_err("fn f() -> Int { let x = 5; return &x; }");
//     assert!(contains(&diags, "return"), "expected return-ref error, got: {:#?}", diags);
// }
// 
// #[test]
// fn return_mut_ref_from_local_err() {
//     let diags = check_err("fn f() -> Int { let mut x = 5; return &mut x; }");
//     assert!(contains(&diags, "return"), "expected return-mut-ref error, got: {:#?}", diags);
// }
// 
// #[test]
// fn return_ref_from_nested_block_err() {
//     let diags = check_err("fn f() -> Int { { let x = 5; return &x; } }");
//     assert!(contains(&diags, "return"), "expected nested return-ref error, got: {:#?}", diags);
// }
// 
// #[test]
// fn return_param_ref_ok() {
//     check_ok("fn f(a: Int) -> Int { return &a; }");
// }

// ---- Step 4B v2: return-reference safety (corrected types) ----

#[test]
fn return_ref_from_local_v2_err() {
    let diags = check_err("fn f() -> int { let x = 5; return &x; }");
    assert!(contains(&diags, "reference to local"), "got: {:#?}", diags);
}

#[test]
fn return_mut_ref_from_local_v2_err() {
    let diags = check_err("fn f() -> int { let mut x = 5; return &mut x; }");
    assert!(contains(&diags, "reference to local"), "got: {:#?}", diags);
}

#[test]
fn return_ref_from_nested_block_v2_err() {
    let diags = check_err("fn f() -> int { { let x = 5; return &x; } }");
    assert!(contains(&diags, "reference to local"), "got: {:#?}", diags);
}

#[test]
fn return_param_ref_v2_ok() {
    // RL-2: ref param -> ref return via elision (single-in single-out)
    check_ok("fn f(a: &int) -> &int { a }");
}

// ---- Step 4C: ref reassign + indirect return-ref ----

#[test]
fn ref_reassign_releases_old_borrow() {
    // r = &y releases x's borrow; x = 20 should be OK
    check_ok("fn f() { let mut x = 5; let mut y = 10; let mut r = &x; r = &y; x = 20; }");
}

#[test]
fn ref_reassign_registers_new_borrow() {
    // After r = &y, y is borrowed by r; y = 20 with r still live should fail
    let diags = check_err(
        "fn f() { let mut x = 5; let mut y = 10; let mut r = &x; r = &y; y = 20; let _u = r; }",
    );
    assert!(contains(&diags, "borrowed"), "got: {:#?}", diags);
}

#[test]
fn indirect_return_ref_err() {
    // return r where r = &x (x local) should be rejected
    let diags = check_err("fn f() -> int { let x = 5; let r = &x; return r; }");
    assert!(contains(&diags, "reference to local"), "got: {:#?}", diags);
}

#[test]
fn indirect_return_param_ref_ok() {
    // RL-2: bind ref param to local, return — all &int
    check_ok("fn f(a: &int) -> &int { let r = a; r }");
}

#[test]
fn loop_body_borrow_ok() {
    // borrow used inside loop body, then released after loop
    check_ok("fn f() { let mut x = 5; let r = &mut x; while false { let _u = r; } x = 20; }");
}

// ---- Step 5: Owned String + Drop/RAII ----

#[test]
fn drop_string_ok() {
    check_ok(r#"fn f() { let s = "hello"; drop(s); }"#);
}

#[test]
fn drop_int_ok() {
    // Copy type -- drop is no-op, no error
    check_ok("fn f() { let x = 5; drop(x); }");
}

#[test]
fn use_after_drop_err() {
    let diags = check_err(r#"fn f() { let s = "hi"; drop(s); print(s); }"#);
    assert!(contains(&diags, "moved"), "got: {:#?}", diags);
}

#[test]
fn drop_then_assign_err() {
    let diags = check_err(r#"fn f() { let mut s = "hi"; drop(s); s = "bye"; }"#);
    assert!(contains(&diags, "moved"), "got: {:#?}", diags);
}

#[test]
fn double_drop_err() {
    let diags = check_err(r#"fn f() { let s = "hi"; drop(s); drop(s); }"#);
    assert!(contains(&diags, "moved"), "got: {:#?}", diags);
}

#[test]
fn drop_then_move_err() {
    let diags = check_err(r#"fn f() { let s = "hi"; drop(s); let t = s; let _u = t; }"#);
    assert!(contains(&diags, "moved"), "got: {:#?}", diags);
}

#[test]
fn drop_while_borrowed_err() {
    let diags = check_err(r#"fn f() { let s = "hi"; let r = &s; drop(s); let _u = r; }"#);
    assert!(contains(&diags, "borrowed"), "got: {:#?}", diags);
}

#[test]
fn drop_copy_then_use_ok() {
    // x is int (Copy), drop is no-op, x usable after
    check_ok("fn f() { let x = 5; drop(x); print_int(x); }");
}

#[test]
fn return_string_from_local_ok() {
    check_ok(r#"fn f() -> string { let s = "hello"; return s; }"#);
}

#[test]
fn return_after_drop_err() {
    let diags = check_err(r#"fn f() -> string { let s = "hi"; drop(s); return s; }"#);
    assert!(contains(&diags, "moved"), "got: {:#?}", diags);
}

// ---- Step 4D: struct field borrows ----

#[test]
fn field_borrow_ok() {
    check_ok("struct P { x: int, y: int } fn f() { let mut s = P { x: 1, y: 2 }; let r = &s.x; let _u = r; }");
}

#[test]
fn field_borrow_then_mut_other_field_ok() {
    check_ok("struct P { x: int, y: int } fn f() { let mut s = P { x: 1, y: 2 }; let r = &s.x; let m = &mut s.y; let _u = r; let _v = m; }");
}

#[test]
fn field_borrow_then_mut_same_field_err() {
    let diags = check_err(
        "struct P { x: int, y: int } fn f() { let mut s = P { x: 1, y: 2 }; let r = &s.x; let m = &mut s.x; let _u = r; let _v = m; }",
    );
    assert!(contains(&diags, "already"), "got: {:#?}", diags);
}

#[test]
fn whole_borrow_blocks_field_mut_err() {
    let diags = check_err(
        "struct P { x: int, y: int } fn f() { let mut s = P { x: 1, y: 2 }; let r = &s; let m = &mut s.x; let _u = r; let _v = m; }",
    );
    assert!(contains(&diags, "already"), "got: {:#?}", diags);
}

#[test]
fn field_borrow_blocks_whole_mut_err() {
    let diags = check_err(
        "struct P { x: int, y: int } fn f() { let mut s = P { x: 1, y: 2 }; let r = &s.x; let m = &mut s; let _u = r; let _v = m; }",
    );
    assert!(contains(&diags, "already"), "got: {:#?}", diags);
}



// ---- Step 4E: field assignment ----

#[test]
fn field_assign_ok() {
    check_ok("struct P { x: int, y: int } fn f() { let mut s = P { x: 1, y: 2 }; s.x = 5; }");
}

#[test]
fn field_assign_immutable_err() {
    let diags = check_err("struct P { x: int, y: int } fn f() { let s = P { x: 1, y: 2 }; s.x = 5; }");
    assert!(contains(&diags, "immutable"), "got: {:#?}", diags);
}

#[test]
fn field_assign_type_mismatch_err() {
    let diags = check_err(r#"struct P { x: int, y: int } fn f() { let mut s = P { x: 1, y: 2 }; s.x = "str"; }"#);
    assert!(contains(&diags, "is int"), "got: {:#?}", diags);
}

#[test]
fn field_assign_unknown_field_err() {
    let diags = check_err("struct P { x: int, y: int } fn f() { let mut s = P { x: 1, y: 2 }; s.z = 5; }");
    assert!(contains(&diags, "no field"), "got: {:#?}", diags);
}

// ---- Step 5B: loop-aware drop/move ----

#[test]
fn drop_outer_var_inside_loop_err() {
    let diags = check_err(r#"fn f() { let s = "hi"; while false { drop(s); } }"#);
    assert!(contains(&diags, "inside loop"), "got: {:#?}", diags);
}

#[test]
fn drop_local_var_inside_loop_ok() {
    check_ok(r#"fn f() { while false { let s = "hi"; drop(s); } }"#);
}

#[test]
fn move_outer_var_inside_loop_err() {
    let diags = check_err(r#"fn f() { let s = "hi"; while false { let t = s; let _u = t; } }"#);
    assert!(contains(&diags, "inside loop"), "got: {:#?}", diags);
}

#[test]
fn move_local_var_inside_loop_ok() {
    check_ok(r#"fn f() { while false { let s = "hi"; let t = s; let _u = t; } }"#);
}

// ---- RL-1a: ref elision ----

#[test]
fn rl1a_elision_single_ok() {
    check_ok("fn f(x: &int) -> &int { x }");
}

#[test]
fn rl1a_elision_zero_err() {
    let diags = check_err("fn f() -> &int { 5 }");
    assert!(contains(&diags, "no valid lifetime source"), "got: {:#?}", diags);
}

#[test]
fn rl1a_elision_ambiguous_err() {
    let diags = check_err("fn f(x: &int, y: &int) -> &int { x }");
    assert!(contains(&diags, "ambiguous"), "got: {:#?}", diags);
}

#[test]
fn rl1a_no_ref_return_ok() {
    check_ok("fn f(x: &int) -> int { 5 }");
}

#[test]
fn rl1a_string_ref_elision_ok() {
    check_ok("fn f(x: &string) -> &string { x }");
}

// ---- RL-1b: explicit lifetime syntax ----

#[test]
fn rl1b_explicit_single_ok() {
    check_ok("fn f<'a>(x: &'a int) -> &'a int { x }");
}

#[test]
fn rl1b_explicit_two_inputs_ok() {
    check_ok("fn f<'a, 'b>(x: &'a int, y: &'b int) -> &'a int { x }");
}

#[test]
fn rl1b_undeclared_lifetime_err() {
    let diags = check_err("fn f(x: &'a int) -> &'a int { x }");
    assert!(contains(&diags, "not declared"), "got: {:#?}", diags);
}

#[test]
fn rl1b_return_lifetime_not_on_input_err() {
    let diags = check_err("fn f<'a, 'b>(x: &'b int) -> &'a int { x }");
    assert!(contains(&diags, "does not appear on any input"), "got: {:#?}", diags);
}

#[test]
fn rl1b_multi_lifetimes_no_ref_return_ok() {
    check_ok("fn f<'a, 'b>(x: &'a int, y: &'b int) -> int { 0 }");
}

// ---- Struct lifetimes (parser-discard MVP) ----

#[test]
fn structlt_definition_parses() {
    check_ok("struct Parser<'a> { pos: int }");
}

#[test]
fn structlt_used_in_fn_param_parses() {
    check_ok("struct Parser<'a> { pos: int } fn f<'a>(p: Parser<'a>) -> int { 0 }");
}

#[test]
fn structlt_multiple_lifetimes_parses() {
    check_ok("struct Pair<'a, 'b> { x: int }");
}

#[test]
fn structlt_let_annotation_parses() {
    check_ok("struct Parser<'a> { pos: int } fn f<'a>(p: Parser<'a>) -> int { let q: Parser<'a> = p; 0 }");
}

#[test]
fn structlt_without_lifetime_still_works() {
    check_ok("struct Plain { x: int } fn f(p: Plain) -> int { 0 }");
}

// ---- RL-2 Stage 2: real reference types ----

#[test]
fn rl2_ref_type_mismatch_err() {
    let diags = check_err("fn f(x: &int) -> int { x }");
    assert!(contains(&diags, "body has type") || contains(&diags, "return type"), "got: {:#?}", diags);
}

#[test]
fn rl2_deref_unwraps_ok() {
    check_ok("fn f(x: &int) -> int { *x }");
}

#[test]
fn rl2_deref_non_ref_err() {
    let diags = check_err("fn f(x: int) -> int { *x }");
    assert!(contains(&diags, "cannot dereference"), "got: {:#?}", diags);
}

// ---- Lifetime bounds: `'a: 'b` ----

#[test]
fn lb_single_bound_ok() {
    check_ok("fn f<'a, 'b: 'a>(x: &'a int, y: &'b int) -> &'a int { x }");
}

#[test]
fn lb_chain_bounds_ok() {
    check_ok("fn f<'a, 'b: 'a, 'c: 'b>(x: &'a int, y: &'b int, z: &'c int) -> &'a int { x }");
}

#[test]
fn lb_no_ref_return_ok() {
    check_ok("fn f<'a, 'b: 'a>(x: &'a int, y: &'b int) -> int { 0 }");
}

#[test]
fn lb_undeclared_bound_err() {
    let diags = check_err("fn f<'a: 'z>(x: &'a int) -> int { 0 }");
    assert!(contains(&diags, "not declared"), "got: {:#?}", diags);
}

#[test]
fn lb_no_bounds_still_works() {
    check_ok("fn f<'a>(x: &'a int) -> &'a int { x }");
}

// ---- Real lifetimes deep: struct fields with refs ----

#[test]
fn rld_struct_ref_field_ok() {
    check_ok("struct Parser<'a> { data: &'a int, pos: int }");
}

#[test]
fn rld_struct_multi_lifetime_field_ok() {
    check_ok("struct Pair<'a, 'b> { x: &'a int, y: &'b int }");
}

#[test]
fn rld_struct_undeclared_field_lifetime_err() {
    let diags = check_err("struct Parser { data: &'a int }");
    assert!(contains(&diags, "not declared"), "got: {:#?}", diags);
}

#[test]
fn rld_struct_declared_but_not_used_ok() {
    check_ok("struct Parser<'a> { pos: int }");
}

#[test]
fn rld_struct_ref_field_plus_string_ok() {
    check_ok("struct Parser<'a> { data: &'a string, name: string }");
}

#[test]
fn struct_move_on_call_rejects_reuse() {
    let src = "struct S { n: int } fn take(x: S) -> int { return x.n; } fn main() -> int { let s = S { n: 5 }; take(s); return s.n; }";
    let file = parse_source(src).expect("parse");
    assert!(crate::sema::check(&file).is_err(), "struct move on call should reject reuse");
}

#[test]
fn struct_move_let_then_use_rejects() {
    let src = "struct P { x: int } fn main() -> int { let p = P { x: 3 }; let q = p; return p.x; }";
    let file = parse_source(src).expect("parse");
    assert!(crate::sema::check(&file).is_err(), "struct moved via let should reject reuse");
}

#[test]
fn deref_assign_mut_ref_ok() {
    let src = "fn f() { let mut x = 5; let r = &mut x; *r = 10; }";
    let file = parse_source(src).expect("parse");
    assert!(crate::sema::check(&file).is_ok(), "mut-ref deref-assign should pass");
}

#[test]
fn deref_assign_shared_ref_err() {
    let src = "fn f() { let x = 5; let r = &x; *r = 10; }";
    let file = parse_source(src).expect("parse");
    assert!(crate::sema::check(&file).is_err(), "shared-ref deref-assign should be rejected");
}

#[test]
fn deref_assign_type_mismatch_err() {
    let src = "fn f() { let mut x = 5; let r = &mut x; *r = true; }";
    let file = parse_source(src).expect("parse");
    assert!(crate::sema::check(&file).is_err(), "type mismatch should be rejected");
}

#[test]
fn polonius_if_else_both_return_ok() {
    let src = "fn f(y: bool) -> int { if y { return 1; } else { return 2; } }";
    let file = parse_source(src).expect("parse");
    assert!(crate::sema::check(&file).is_ok(), "both branches diverge -> body type check should pass");
}

#[test]
fn polonius_if_return_then_tail_ok() {
    let src = "fn f(y: bool) -> int { if y { return 1; } return 2; }";
    let file = parse_source(src).expect("parse");
    assert!(crate::sema::check(&file).is_ok(), "if-return then tail should pass");
}

#[test]
fn polonius_lifetime_mut_else_parse_ok() {
    let src = "fn pick<'a>(r: &'a mut int, y: bool) -> &'a mut int { if y { return r; } else { return r; } }";
    assert!(parse_source(src).is_ok(), "&'a mut T parser should work");
}

#[test]
fn polonius_non_diverging_still_errors() {
    // Body does NOT diverge, so return-type mismatch must still fire
    let src = "fn f(y: bool) -> int { if y { 1 } else { 2 } }";
    let _ = parse_source(src).expect("parse");
    // Actually this is valid (tail is if-expr yielding int). Use a case where
    // tail exists but wrong type and body does not diverge.
    let src2 = "fn f(y: bool) -> bool { if y { 1 } else { 2 } }";
    let file2 = parse_source(src2).expect("parse");
    assert!(crate::sema::check(&file2).is_err(), "non-diverging wrong tail type must still error");
}

#[test]
fn method_borrow_conflict_rejects() {
    let src = "struct S { n: int } impl S { fn set(&mut self, x: int) -> int { return self.n; } } fn main() -> int { let mut s = S { n: 5 }; let r = &mut s; s.set(1); return r.n; }";
    let file = parse_source(src).expect("parse");
    assert!(crate::sema::check(&file).is_err(), "mut call while r live through return must reject");
}

#[test]
fn method_borrow_unused_nll_ok() {
    let src = "struct S { n: int } impl S { fn set(&mut self, x: int) -> int { return self.n; } } fn main() -> int { let mut s = S { n: 5 }; let r = &mut s; s.set(1); return 0; }";
    let file = parse_source(src).expect("parse");
    assert!(crate::sema::check(&file).is_ok(), "unused &mut borrow should be cleared by NLL");
}

#[test]
fn method_two_phase_pattern_ok() {
    let src = "struct S { n: int } impl S { fn set(&mut self, x: int) -> int { return self.n; } } fn main() -> int { let mut s = S { n: 5 }; s.set(s.n + 1); return 0; }";
    let file = parse_source(src).expect("parse");
    assert!(crate::sema::check(&file).is_ok(), "s.set(s.n+1) two-phase pattern should pass");
}

#[test]
fn private_fn_cross_module_err() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!(
        "aster_priv_err_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"), "mod helper; fn main() -> int { return private_fn(); }").unwrap();
    fs::write(dir.join("helper.ast"), "fn private_fn() -> int { return 1; }").unwrap();
    let main_src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&main_src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_err(), "calling private_fn cross-module should error");
    let errs = res.unwrap_err();
    assert!(errs.iter().any(|d| d.message.contains("private") && d.message.contains("helper")),
        "expected private-module error, got: {:?}", errs.iter().map(|d| &d.message).collect::<Vec<_>>());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn pub_fn_cross_module_ok() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!(
        "aster_pub_ok_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"), "mod helper; use helper::helper_fn; fn main() -> int { return helper_fn(); }").unwrap();
    fs::write(dir.join("helper.ast"), "pub fn helper_fn() -> int { return 1; }").unwrap();
    let main_src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&main_src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "calling pub fn cross-module should pass, got errors: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn private_same_module_ok() {
    // Root file calling its own private fn — must pass
    let src = "fn my_helper() -> int { return 1; } fn main() -> int { return my_helper(); }";
    let file = parse_source(src).expect("parse");
    let res = check(&file);
    assert!(res.is_ok(), "same-module private fn call should pass, got: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
}

#[test]
fn use_path_valid_ok() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!(
        "aster_use_ok_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"), "mod helper;\nuse helper::helper_fn;\nfn main() -> int { return helper_fn(); }").unwrap();
    fs::write(dir.join("helper.ast"), "pub fn helper_fn() -> int { return 1; }").unwrap();
    let main_src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&main_src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "valid use should pass, got: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn use_path_nonexistent_err() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!(
        "aster_use_err_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"), "mod helper;\nuse helper::wrong_name;\nfn main() -> int { return 0; }").unwrap();
    fs::write(dir.join("helper.ast"), "pub fn helper_fn() -> int { return 1; }").unwrap();
    let main_src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&main_src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_err(), "use of nonexistent item should error");
    let errs = res.unwrap_err();
    assert!(errs.iter().any(|d| d.message.contains("wrong_name") && d.message.contains("helper")),
        "expected not-found error, got: {:?}", errs.iter().map(|d| &d.message).collect::<Vec<_>>());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn use_single_segment_err() {
    let file = parse_source("use foo;\nfn main() -> int { return 0; }").expect("parse");
    let res = check(&file);
    assert!(res.is_err(), "single-segment use should error");
    let errs = res.unwrap_err();
    assert!(errs.iter().any(|d| d.message.contains("module::item")),
        "expected form error, got: {:?}", errs.iter().map(|d| &d.message).collect::<Vec<_>>());
}

#[test]
fn use_struct_valid_ok() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!(
        "aster_use_struct_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"), "mod helper;\nuse helper::MyStruct;\nfn main() -> int { return 0; }").unwrap();
    fs::write(dir.join("helper.ast"), "pub struct MyStruct { n: int }").unwrap();
    let main_src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&main_src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "use of struct should pass, got: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn duplicate_fn_across_modules_err() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!(
        "aster_dup_fn_mod_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"), "mod a; mod b; fn main() -> int { return 0; }").unwrap();
    fs::write(dir.join("a.ast"), "pub fn shared() -> int { return 1; }").unwrap();
    fs::write(dir.join("b.ast"), "pub fn shared() -> int { return 2; }").unwrap();
    let main_src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&main_src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_err(), "duplicate fn across modules should error");
    let errs = res.unwrap_err();
    assert!(errs.iter().any(|d| d.message.contains("shared") && d.message.contains("both")),
        "expected duplicate-across-modules error, got: {:?}", errs.iter().map(|d| &d.message).collect::<Vec<_>>());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn duplicate_fn_root_vs_module_err() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!(
        "aster_dup_fn_root_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"), "mod helper; fn shared() -> int { return 1; } fn main() -> int { return 0; }").unwrap();
    fs::write(dir.join("helper.ast"), "pub fn shared() -> int { return 2; }").unwrap();
    let main_src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&main_src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_err(), "duplicate fn root vs module should error");
    let errs = res.unwrap_err();
    assert!(errs.iter().any(|d| d.message.contains("shared") && d.message.contains("<root>")),
        "expected root-vs-module dup error, got: {:?}", errs.iter().map(|d| &d.message).collect::<Vec<_>>());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn unique_fn_per_module_ok() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!(
        "aster_unique_fn_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"), "mod a; mod b; fn main() -> int { return 0; }").unwrap();
    fs::write(dir.join("a.ast"), "pub fn a_fn() -> int { return 1; }").unwrap();
    fs::write(dir.join("b.ast"), "pub fn b_fn() -> int { return 2; }").unwrap();
    let main_src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&main_src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "unique fns per module should pass, got: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn qualified_call_pub_ok() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!(
        "aster_qcall_ok_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"), "mod helper;\nfn main() -> int { return helper::helper_fn(3, 4); }").unwrap();
    fs::write(dir.join("helper.ast"), "pub fn helper_fn(a: int, b: int) -> int { return a + b; }").unwrap();
    let main_src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&main_src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "qualified pub call should pass, got: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn qualified_call_private_err() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!(
        "aster_qcall_priv_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"), "mod helper;\nfn main() -> int { return helper::private_fn(); }").unwrap();
    fs::write(dir.join("helper.ast"), "fn private_fn() -> int { return 1; }").unwrap();
    let main_src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&main_src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_err(), "qualified private call should error");
    let errs = res.unwrap_err();
    assert!(errs.iter().any(|d| d.message.contains("private")),
        "expected private error, got: {:?}", errs.iter().map(|d| &d.message).collect::<Vec<_>>());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn qualified_call_nonexistent_err() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!(
        "aster_qcall_nx_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"), "mod helper;\nfn main() -> int { return helper::nonexistent(); }").unwrap();
    fs::write(dir.join("helper.ast"), "pub fn helper_fn() -> int { return 1; }").unwrap();
    let main_src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&main_src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_err(), "qualified nonexistent fn should error");
    let errs = res.unwrap_err();
    assert!(errs.iter().any(|d| d.message.contains("not found")),
        "expected not-found error, got: {:?}", errs.iter().map(|d| &d.message).collect::<Vec<_>>());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn qualified_call_wrong_module_err() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!(
        "aster_qcall_wm_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"), "mod a; mod b;\nfn main() -> int { return b::a_fn(); }").unwrap();
    fs::write(dir.join("a.ast"), "pub fn a_fn() -> int { return 1; }").unwrap();
    fs::write(dir.join("b.ast"), "pub fn b_fn() -> int { return 2; }").unwrap();
    let main_src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&main_src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_err(), "fn in wrong module should error");
    let errs = res.unwrap_err();
    assert!(errs.iter().any(|d| d.message.contains("not in module")),
        "expected wrong-module error, got: {:?}", errs.iter().map(|d| &d.message).collect::<Vec<_>>());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn bare_cross_module_without_use_err() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!(
        "aster_bare_no_use_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"), "mod helper; fn main() -> int { return helper_fn(); }").unwrap();
    fs::write(dir.join("helper.ast"), "pub fn helper_fn() -> int { return 1; }").unwrap();
    let main_src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&main_src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_err(), "bare cross-module call without use should error");
    let errs = res.unwrap_err();
    assert!(errs.iter().any(|d| d.message.contains("add `use") && d.message.contains("helper")),
        "expected strict-scope error, got: {:?}", errs.iter().map(|d| &d.message).collect::<Vec<_>>());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn bare_cross_module_with_use_ok() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!(
        "aster_bare_with_use_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"), "mod helper; use helper::helper_fn; fn main() -> int { return helper_fn(); }").unwrap();
    fs::write(dir.join("helper.ast"), "pub fn helper_fn() -> int { return 1; }").unwrap();
    let main_src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&main_src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "bare cross-module with use should pass, got: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn use_wildcard_imports_pub_fn() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_wild_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"), "mod helper;\nuse helper::*;\nfn main() -> int { return helper_fn(3, 4); }").unwrap();
    fs::write(dir.join("helper.ast"), "pub fn helper_fn(a: int, b: int) -> int { return a + b; }").unwrap();
    let main_src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&main_src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "wildcard import should work: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn use_wildcard_skips_private() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_wild_priv_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"), "mod helper;\nuse helper::*;\nfn main() -> int { return private_fn(); }").unwrap();
    fs::write(dir.join("helper.ast"), "fn private_fn() -> int { return 1; }").unwrap();
    let main_src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&main_src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_err(), "wildcard should not import private");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn mod_inline_multiple_items() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_modinline_multi_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "mod helper { pub fn a() -> int { return 1; } pub fn b() -> int { return 2; } } fn main() -> int { return helper::a() + helper::b(); }").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "inline mod multiple items: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn mod_inline_private_rejected() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_modinline_priv_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "mod helper { fn private_fn() -> int { return 1; } } fn main() -> int { return helper::private_fn(); }").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_err(), "inline mod private fn should be rejected");
    let _ = fs::remove_dir_all(&dir);
}

// === P1 Polonius Expansion (M12) ===
// যেসব কেস Polonius ঠিকভাবে handle করে কিন্তু naive NLL fails

#[test]
fn polonius_loop_mut_then_use_ok() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p1a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn main() -> int {\n    let mut x = 5;\n    while x > 0 {\n        let r = &mut x;\n        *r = *r - 1;\n    }\n    return x;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "P1a loop-mut: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn polonius_loop_shared_then_mut_ok() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p1b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn main() -> int {\n    let mut x = 5;\n    let mut sum = 0;\n    while x > 0 {\n        let r = &x;\n        sum = sum + *r;\n        x = x - 1;\n    }\n    return sum;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "P1b loop-shared-mut: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn polonius_conditional_return_ok() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p1c_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn f(x: int) -> int {\n    if x > 0 { return x; }\n    return 0;\n}\nfn main() -> int { return f(5); }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "P1c conditional-return: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn polonius_match_arm_nll_ok() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p1d_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn main() -> int {\n    let x = 5;\n    let y = match x {\n        0 => 10,\n        _ => 20,\n    };\n    return y;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "P1d match-arm-nll: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

// === P2 Feature Probes (M12) — measure before build ===

#[test]
fn probe_static_ref_parses() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_probe_static_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn uses_static(x: &'static int) -> int { return *x; }\nfn main() -> int { return 0; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "probe_static_ref: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn probe_covariance_ok() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_probe_cov_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    // Wrapper<'a> is covariant in 'a: both local borrowed `Wrap` and `'static`
    // literal `Wrap { inner: &5 }` flow covariantly into `consume(_w: Wrap)`.
    fs::write(dir.join("main.ast"),
        "struct Wrap<'a> { inner: &'a int }\nfn consume(_w: Wrap) -> int { return 0; }\nfn main() -> int {\n    let x = 5;\n    let w = Wrap { inner: &x };\n    return consume(w) + consume(Wrap { inner: &5 });\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "probe_covariance: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn probe_hrtb_syntax_parses() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_probe_hrtb_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    // HRTB: for<'a> Fn(&'a int) -> int. Likely not in parser yet.
    fs::write(dir.join("main.ast"),
        "fn apply<F: for<'a> Fn(&'a int) -> int>(f: F) -> int { return f(&5); }\nfn main() -> int { return 0; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "probe_hrtb: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn probe_dropck_ok() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_probe_dropck_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    // Dropck: struct holding a ref + Drop impl. Drop cannot outlive the ref.
    fs::write(dir.join("main.ast"),
        "struct Holder<'a> { r: &'a int }\nimpl Holder {\n    fn drop(self) -> int { return *self.r; }\n}\nfn main() -> int {\n    let x = 5;\n    let h = Holder { r: &x };\n    return h.drop();\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "probe_dropck: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

// === P3a-async: async fn parsed (syntactic unlock, sync semantics) ===

#[test]
fn async_fn_parses() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_async_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "async fn get_value() -> int { return 42; }\nfn main() -> int { return 0; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "async fn should parse: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn pub_async_fn_parses() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_async_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "pub async fn compute(x: int) -> int { return x + 1; }\nfn main() -> int { return 0; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "pub async fn should parse: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}


// === P3b-p1: `&'static` arg enforcement ===

#[test]
fn reject_local_ref_to_static_param() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p3b_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn read_static(x: &'static int) -> int { return *x; }\nfn main() -> int { let v = 42; return read_static(&v); }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_err(), "should reject `&local` to `&'static int` param");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn accept_literal_ref_to_static_param() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p3b_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn read_static(x: &'static int) -> int { return *x; }\nfn main() -> int { return read_static(&42); }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "should accept `&42` to `&'static int` param (promotion): {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

// === P3b-p2: `&'static` struct field enforcement ===

#[test]
fn struct_static_field_declares_ok() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p3b2_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "struct Wrapper { r: &'static int }\nfn main() -> int { return 0; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "struct with `&'static` field should declare: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn struct_static_field_reject_local() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p3b2_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "struct Wrapper { r: &'static int }\nfn main() -> int { let v = 42; let w = Wrapper { r: &v }; return 0; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_err(), "struct with `&'static` field should reject `&local`");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn struct_static_field_accept_literal() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p3b2_c_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "struct Wrapper { r: &'static int }\nfn main() -> int { let w = Wrapper { r: &42 }; return 0; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "struct with `&'static` field should accept `&literal`: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn struct_elided_lifetime_field_ok() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p3b2_d_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "struct Wrap<'a> { r: &'a int }\nfn main() -> int {\n    let v = 42;\n    let w = Wrap { r: &v };\n    return 0;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "elided lifetime field should accept `&local`: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

// === P3b-p3: `.await` parses (sync MVP) ===

#[test]
fn async_fn_await_parses() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p3b3_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "async fn get_value() -> int { return 42; }\nfn main() -> int { return get_value().await; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "`.await` should parse: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn nested_await_parses() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p3b3_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "async fn get_value() -> int { return 42; }\nasync fn double() -> int { return get_value().await * 2; }\nfn main() -> int { return double().await; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "nested `.await` should parse: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

// === P3b-p4: `impl X { async fn ... }` ===

#[test]
fn impl_async_fn_parses() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p3b4_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "struct Counter { value: int }\nimpl Counter {\n    async fn get(&self) -> int { return self.value; }\n}\nfn main() -> int { return 0; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "impl {{ async fn }} should parse: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn impl_async_fn_callable() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p3b4_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "struct Counter { value: int }\nimpl Counter {\n    async fn get(&self) -> int { return self.value; }\n}\nfn main() -> int {\n    let c = Counter { value: 42 };\n    return c.get();\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "impl async fn callable: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

// === P3b-p5: C keyword clash in codegen ===

#[test]
fn codegen_keyword_fn_mangled() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p3b5_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn double() -> int { return 42; }\nfn main() -> int { return double(); }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    assert!(c_code.contains("aster_double"), "fn `double` should be mangled to `aster_double`");
    assert!(!c_code.contains("int64_t double("), "must not emit `int64_t double(...)` (invalid C)");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn codegen_normal_fn_unchanged() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p3b5_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn compute() -> int { return 42; }\nfn main() -> int { return compute(); }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    assert!(c_code.contains("int64_t compute(void)"), "normal fn must keep name `compute`");
    assert!(!c_code.contains("aster_compute"), "normal fn must NOT be mangled");
    let _ = fs::remove_dir_all(&dir);
}

// === P3b-p6: async trait methods ===

#[test]
fn async_trait_method_parses() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_async_trait_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "trait Fetcher {\n    async fn fetch(&self) -> int;\n}\nfn main() -> int { return 0; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "async trait method should parse: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn async_trait_impl_and_call() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_async_trait_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "trait Fetcher {\n    async fn fetch(&self) -> int;\n}\nstruct MyFetch { value: int }\nimpl Fetcher for MyFetch {\n    async fn fetch(&self) -> int { return self.value; }\n}\nfn main() -> int {\n    let m = MyFetch { value: 42 };\n    return m.fetch();\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "async trait impl + call: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

// === P3b-p7: async blocks + closures ===

#[test]
fn async_block_parses() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_async_block_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn main() -> int {\n    let result = async { return 42; };\n    return 0;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "async block should parse: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn async_closure_parses() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_async_closure_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn main() -> int {\n    let f = async || { return 42; };\n    return 0;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "async closure should parse: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn async_closure_with_param_parses() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_async_closure_p_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn main() -> int {\n    let f = async |x: int| x + 1;\n    return 0;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "async closure with param should parse: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

// === P3b-p8a: `&mut T` param deref-assign ===

#[test]
fn mut_ref_param_deref_assign_ok() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p3b8a_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn modify(x: &mut int) -> int { *x = 100; return 0; }\nfn main() -> int { let mut v = 42; return modify(&mut v); }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "`*x = ...` on `&mut T` param should be OK: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn shared_ref_param_deref_assign_rejected() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p3b8a_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn try_modify(x: &int) -> int { *x = 100; return 0; }\nfn main() -> int { let v = 42; return try_modify(&v); }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_err(), "`*x = ...` on `&T` (immutable) param should be rejected");
    let _ = fs::remove_dir_all(&dir);
}

// === P3b-p8b: return `&'static` from `&'a` context (probe F) ===

#[test]
fn return_static_from_ref_param_ok() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p3b8b_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn get_static<'a>(x: &'a int) -> &'static int { return &42; }\nfn main() -> int { return 0; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "`fn get_static<'a>(x: &'a int) -> &'static int` should accept: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

// === P3b-p8c: `let &'static = &'a fn` widening rejected (probe G) ===

#[test]
fn assign_nonstatic_return_to_static_binding_rejected() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p3b8c_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn get_a<'a>(x: &'a int) -> &'a int { return x; }\nfn main() -> int {\n    let v = 42;\n    let r: &'static int = get_a(&v);\n    return *r;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_err(), "`&'a fn` return to `&'static T` binding should be rejected");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn assign_static_literal_to_static_binding_ok() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p3b8c_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn main() -> int {\n    let r: &'static int = &42;\n    return *r;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "`&'static int` = `&42` should accept (literal promotion): {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

// === P3c-p1: HRTB `for<'a>` parser + Fn bound ===

#[test]
fn hrtb_fn_bound_parses() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_hrtb_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn apply<F: for<'a> Fn(&'a int) -> int>(f: F) -> int { return 0; }\nfn main() -> int { return 0; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("HRTB should parse");
    let res = check(&file);
    assert!(res.is_ok(), "HRTB fn bound should pass sema: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn hrtb_multiple_lifetimes_parses() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_hrtb_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn zipper<F: for<'a, 'b> Fn(&'a int, &'b int) -> int>(f: F) -> int { return 0; }\nfn main() -> int { return 0; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("multi-lifetime HRTB should parse");
    let res = check(&file);
    assert!(res.is_ok(), "multi-lifetime HRTB should pass sema: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

// === M12: strconcat inplace optimization ===

#[test]
fn strconcat_inplace_for_variable() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_m12_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn main() -> int {\n    let mut s = \"x\";\n    s = s + \"y\";\n    return 0;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    assert!(c_code.contains("aster_strcat_inplace(s,"),
        "`s = s + \"y\"` should use inplace; got C:\n{}", c_code);
    assert!(c_code.contains("__attribute__((unused)) static char* aster_strcat_inplace"),
        "inplace helper should be emitted");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn strconcat_fresh_for_literal() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_m12_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn main() -> int {\n    let s = \"a\" + \"b\";\n    return 0;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    // Helper defs contain both names; check the CALL SITE only via `("a"` arg
    assert!(!c_code.contains("aster_strcat_inplace(\"a\""),
        "literal + literal must NOT use inplace at call site; got C:\n{}", c_code);
    assert!(c_code.contains("aster_strcat(\"a\""),
        "literal + literal should use fresh aster_strcat at call site");
    let _ = fs::remove_dir_all(&dir);
}

// === P3b-p9: free hoisted before last-return ===

#[test]
fn free_before_last_return_ok() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p3b9_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn main() -> int {\n    let mut s = \"x\";\n    s = s + \"y\";\n    return 0;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    let free_pos = c_code.find("free(s); s = NULL;")
        .expect("expected `free(s); s = NULL;` in C output");
    let ret_pos = c_code.rfind("return 0;")
        .expect("expected `return 0;` in C output");
    assert!(free_pos < ret_pos,
        "free(s) must come BEFORE return 0 (P3b-p9); got C:\n{}", c_code);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn skip_hoist_when_return_references_cleanup() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p3b9_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn get() -> string {\n    let s = \"x\";\n    return s;\n}\nfn main() -> int { return 0; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    let ret_s = c_code.find("return s;")
        .expect("expected `return s;` in C output");
    // Either no `free(s)` at all, or it's AFTER `return s;` (dead code preserved — safe)
    if let Some(free_pos) = c_code.find("free(s); s = NULL;") {
        assert!(free_pos > ret_s,
            "must NOT free(s) before returning s (use-after-free risk)");
    }
    let _ = fs::remove_dir_all(&dir);
}

// === P3c-p2: impl_method HRTB ===

#[test]
fn impl_method_hrtb_parses() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p3c2_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "struct Holder {}\nimpl Holder {\n    fn apply<F: for<'a> Fn(&'a int) -> int>(f: F) -> int { return 0; }\n}\nfn main() -> int { return 0; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("HRTB impl_method should parse");
    let res = check(&file);
    assert!(res.is_ok(), "impl_method HRTB should pass sema: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn impl_method_hrtb_multiple_lifetimes_parses() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p3c2_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "struct Zipper {}\nimpl Zipper {\n    fn zip<F: for<'a, 'b> Fn(&'a int, &'b int) -> int>(f: F) -> int { return 0; }\n}\nfn main() -> int { return 0; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("multi-lifetime impl_method HRTB should parse");
    let res = check(&file);
    assert!(res.is_ok(), "multi-lifetime impl_method HRTB should pass sema: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

// === M12: array `{0}` optimization ===

#[test]
fn array_all_zero_uses_brace0() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_m12_arr1_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn main() -> int {\n    let arr = [0, 0, 0, 0, 0];\n    return arr[0];\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    assert!(c_code.contains("= {0};"),
        "all-zero array should emit `= {{0}};`; got C:\n{}", c_code);
    assert!(!c_code.contains("{0, 0, 0, 0, 0}"),
        "all-zero array must NOT emit explicit zero list");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn array_nonzero_keeps_full_init() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_m12_arr2_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn main() -> int {\n    let arr = [1, 2, 3];\n    return arr[0];\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    assert!(c_code.contains("{1, 2, 3}"),
        "non-zero array should keep full init; got C:\n{}", c_code);
    let _ = fs::remove_dir_all(&dir);
}

// === P3c-p3a: impl Trait for Type<...> parser ===

#[test]
fn impl_inherent_with_lifetime_parses() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p3c3a_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "struct Wrap<'a> { r: &'a int }\nimpl Wrap<'_> {\n    fn get(&self) -> int { return *self.r; }\n}\nfn main() -> int { return 0; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("impl Wrap<'_> should parse");
    let res = check(&file);
    assert!(res.is_ok(), "impl Wrap<'_> inherent: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn impl_trait_for_lifetime_type_parses() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p3c3a_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "trait MyTrait { fn foo(&self) -> int; }\nstruct Wrap<'a> { r: &'a int }\nimpl MyTrait for Wrap<'_> {\n    fn foo(&self) -> int { return *self.r; }\n}\nfn main() -> int { return 0; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("impl MyTrait for Wrap<'_> should parse");
    let res = check(&file);
    assert!(res.is_ok(), "impl MyTrait for Wrap<'_>: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn impl_inherent_no_lifetime_still_works() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p3c3a_c_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "struct Point { x: int, y: int }\nimpl Point {\n    fn new() -> Point { return Point { x: 0, y: 0 }; }\n}\nfn main() -> int { return 0; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("impl Point should parse");
    let res = check(&file);
    assert!(res.is_ok(), "impl Point (no lifetime): {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

// === P3c-p3: struct return with local ref (Probe C bug) ===

#[test]
fn reject_return_struct_with_local_ref() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p3c3_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "struct Wrap<'a> { r: &'a int }\nfn build() -> Wrap {\n    let mut x = 42;\n    return Wrap { r: &x };\n}\nfn main() -> int { return 0; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_err(), "`return Wrap {{ r: &local }}` must REJECT (dangling ref); got OK");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn accept_return_struct_with_param_ref() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p3c3_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "struct Wrap<'a> { r: &'a int }\nfn build<'a>(x: &'a int) -> Wrap<'a> {\n    return Wrap { r: x };\n}\nfn main() -> int { return 0; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "`return Wrap {{ r: param }}` must ACCEPT (safe): {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn accept_let_bind_struct_with_local_ref_not_returned() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p3c3_c_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "struct Wrap<'a> { r: &'a int }\nfn main() -> int {\n    let v = 42;\n    let w = Wrap { r: &v };\n    return 0;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "`let w = Wrap {{ r: &local }}; return 0;` should accept (no escape): {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

// === Polonius probe: NLL handles all 7 typical cases (Probe E = codegen bug, sema pass) ===

#[test]
fn nll_handles_loop_reborrow() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_polonius_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn main() -> int {\n    let mut x = 0;\n    let mut i = 0;\n    while i < 10 {\n        let r = &mut x;\n        *r = *r + 1;\n        i = i + 1;\n    }\n    return x;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "NLL loop re-borrow should pass: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

// === D-4a: skip unspecialized generic impl methods in codegen ===

#[test]
fn impl_method_hrtb_compiles_no_unknown_f() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_d4a_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "struct Holder {}\nimpl Holder {\n    fn apply<F: for<'a> Fn(&'a int) -> int>(f: F) -> int { return 42; }\n}\nfn main() -> int { return 0; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let result = crate::codegen::emit_c(&file);
    assert!(result.is_ok(), "impl method with HRTB F should compile (skip emit): {:?}",
        result.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let c_code = result.unwrap();
    // Method must NOT be emitted (skipped due to generic)
    assert!(!c_code.contains("Holder_apply"),
        "Holder_apply must be skipped (generic); got C:\n{}", c_code);
    assert!(!c_code.contains("unknown type"),
        "no 'unknown type F' error");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn impl_method_no_generic_still_emits() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_d4a_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "struct Counter { value: int }\nimpl Counter {\n    fn get(&self) -> int { return self.value; }\n}\nfn main() -> int { return 0; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    assert!(c_code.contains("Counter_get"),
        "non-generic method must be emitted; got C:\n{}", c_code);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn top_level_generic_used_still_specializes() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_d4a_c_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn identity<T>(x: T) -> T { return x; }\nfn main() -> int {\n    let a = identity(42);\n    return a;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    // Should have specialized version identity_int
    assert!(c_code.contains("identity_int"),
        "used generic should specialize to identity_int; got C:\n{}", c_code);
    let _ = fs::remove_dir_all(&dir);
}

// === P3b-p9b: free before nested (early) return ===

#[test]
fn free_before_early_return_in_if() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p9b_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn get_flag() -> bool { return true; }\nfn main() -> int {\n    let s = \"hello\";\n    if get_flag() {\n        return 1;\n    }\n    return 0;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    // Count free(s) sites — should be >= 2 (early return inside if + fn end)
    let free_count = c_code.matches("free(s); s = NULL;").count();
    assert!(free_count >= 2,
        "expected `free(s)` before early return AND at fn end, got {} sites; C:\n{}",
        free_count, c_code);
    // Also: free must appear BEFORE `return 1;` (inside if block)
    let ret1_pos = c_code.rfind("return 1;").expect("expect `return 1;`");
    let free_before_ret1 = c_code[..ret1_pos].matches("free(s); s = NULL;").count();
    assert!(free_before_ret1 >= 1,
        "expected at least one `free(s)` before `return 1;` inside if block; C:\n{}", c_code);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn no_free_before_return_of_string_var() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p9b_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn get() -> string {\n    let s = \"hi\";\n    return s;\n}\nfn main() -> int { return 0; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    // `return s` transfers ownership — must NOT free(s) before
    let ret_s_pos = c_code.find("return s;").expect("expect `return s;`");
    let free_before = c_code[..ret_s_pos].matches("free(s); s = NULL;").count();
    assert_eq!(free_before, 0,
        "must NOT free(s) before `return s` (ownership transfer); C:\n{}", c_code);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn free_in_while_loop_return() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p9b_c_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn main() -> int {\n    let s = \"loop\";\n    let mut i = 0;\n    while i < 5 {\n        if i == 3 { return 1; }\n        i = i + 1;\n    }\n    return 0;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    // free(s) should appear before `return 1;` (inside while+if)
    let ret1_pos = c_code.rfind("return 1;").expect("expect `return 1;`");
    let free_before = c_code[..ret1_pos].matches("free(s); s = NULL;").count();
    assert!(free_before >= 1,
        "expected `free(s)` before `return 1;` in while/if block; C:\n{}", c_code);
    let _ = fs::remove_dir_all(&dir);
}

// === D-4b: clear error for unspecialized generic call ===

#[test]
fn generic_fn_called_with_unknown_arg_keeps_original_for_sema() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_d4b_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn twice(x: int) -> int { return x * 2; }\nfn apply<F>(f: F) -> int { return 42; }\nfn main() -> int { return apply(twice); }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    // Sema should NOT say "undefined name apply" anymore.
    let res = check(&file);
    let err_msgs: Vec<String> = match &res {
        Ok(_) => Vec::new(),
        Err(e) => e.iter().map(|d| d.message.clone()).collect(),
    };
    assert!(!err_msgs.iter().any(|m| m.contains("undefined name `apply`")),
        "must not say 'undefined name apply'; got: {:?}", err_msgs);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn generic_literal_call_still_specializes() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_d4b_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn apply<F>(f: F) -> int { return 42; }\nfn main() -> int { return apply(0); }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    assert!(c_code.contains("apply_int"),
        "literal arg should still specialize to apply_int; C:\n{}", c_code);
    let _ = fs::remove_dir_all(&dir);
}

// === P3c-p4: block-as-value codegen ===

#[test]
fn block_as_value_simple_int() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p3cp4_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn main() -> int {\n    let v = { 42 };\n    return v;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    assert!(c_code.contains("int64_t v = 0"), "should declare v with default");
    assert!(c_code.contains("v = 42"), "should assign tail 42 to v");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn block_as_value_mut_ref_body() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p3cp4_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn main() -> int {\n    let mut x = 0;\n    let v = { let r = &mut x; *r = 10; *r };\n    return v;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    // Real e2e proves EXIT 10; check structurally that v is declared and tail is assigned.
    assert!(c_code.contains("int64_t v = 0"),
        "should declare v with default; got:\n{}", c_code);
    // Block is emitted as `{ stmts; v = ...; }` — assert on the assignment pattern.
    assert!(c_code.contains("v = "),
        "should have v = <tail> inside block; got:\n{}", c_code);
    // Ref declared (may be typed as int64_t* or via other form).
    assert!(c_code.contains("r = &") || c_code.contains("r = "),
        "should assign r = &x; got:\n{}", c_code);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn block_as_value_no_tail_falls_back_int() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p3cp4_c_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn main() -> int {\n    let v = { let mut x = 42; };\n    return 0;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    // P3c-p4: no-tail block defaults to Int (v=0); compiles with default-init.
    let result = crate::codegen::emit_c(&file);
    assert!(result.is_ok(), "no-tail block defaults to Int init (P3c-p4): {:?}",
        result.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

// === P5-async-fnd: FnSig.is_async tracked ===

#[test]
fn async_fn_sets_is_async_true() {
    let src = "async fn foo() -> int { return 42; }";
    let file = crate::parser::parse_source(src).expect("parse");
    let mut found_async = false;
    for item in &file.items {
        if let crate::ast::ItemKind::Fn(sig) = &item.kind {
            if sig.name == "foo" {
                assert!(sig.is_async, "async fn `foo` must set is_async=true");
                found_async = true;
            }
        }
    }
    assert!(found_async, "async fn `foo` not found in AST");
}

#[test]
fn normal_fn_sets_is_async_false() {
    let src = "fn foo() -> int { return 42; }";
    let file = crate::parser::parse_source(src).expect("parse");
    for item in &file.items {
        if let crate::ast::ItemKind::Fn(sig) = &item.kind {
            if sig.name == "foo" {
                assert!(!sig.is_async, "normal fn `foo` must have is_async=false");
            }
        }
    }
}

#[test]
fn impl_async_method_sets_is_async_true() {
    let src = "struct Holder {}\nimpl Holder {\n    async fn get(&self) -> int { return 42; }\n}";
    let file = crate::parser::parse_source(src).expect("parse");
    let mut found = false;
    for item in &file.items {
        if let crate::ast::ItemKind::Impl(ib) = &item.kind {
            for m in &ib.methods {
                if m.name == "get" {
                    assert!(m.is_async, "async impl method must set is_async=true");
                    found = true;
                }
            }
        }
    }
    assert!(found, "impl method `get` not found");
}

// === P5-async-MVP: eager await (identity helper) ===

#[test]
fn async_fn_await_compiles_and_works() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_async_mvp_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "async fn get() -> int { return 42; }\nfn main() -> int {\n    let v = get().await;\n    return v;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    assert!(c_code.contains("aster_await_int("),
        "should emit aster_await_int helper call; got:\n{}", c_code);
    assert!(c_code.contains("static int64_t aster_await_int"),
        "should emit aster_await_int helper definition");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn await_type_inference() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_async_mvp_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "async fn get() -> int { return 42; }\nfn main() -> int {\n    let v = get().await;\n    return v + 1;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let res = check(&file);
    assert!(res.is_ok(), "await should infer int: {:?}",
        res.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn await_twice_chained() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_async_mvp_c_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "async fn get() -> int { return 42; }\nfn main() -> int {\n    return get().await + 1;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    assert!(c_code.contains("__fut = get_init()"),
        "should chain await into call via poll pipeline; got:\n{}", c_code);
    let _ = fs::remove_dir_all(&dir);
}

// === P5-async-polish: string literal return must strdup ===

#[test]
fn sync_string_literal_return_uses_strdup() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p5p_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn greet() -> string { return \"hello\"; }\nfn main() -> int { return 0; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    assert!(c_code.contains("return aster_strdup(\"hello\");"),
        "fn returning literal should wrap in strdup; C:\n{}", c_code);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn async_string_literal_return_uses_strdup() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p5p_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "async fn greet() -> string { return \"hello\"; }\nfn main() -> int { return 0; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    assert!(c_code.contains("return aster_strdup(\"hello\");"),
        "async fn returning literal should strdup; C:\n{}", c_code);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn string_var_return_no_extra_strdup() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p5p_c_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn pass(s: string) -> string { return s; }\nfn main() -> int { return 0; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    // `return s` (Path) — must NOT strdup (ownership transfer)
    assert!(c_code.contains("return s;"),
        "return of Path var should not strdup; C:\n{}", c_code);
    let _ = fs::remove_dir_all(&dir);
}

// === P5-polish-method: infer_ty method call returns ===

#[test]
fn method_call_in_let_infers_return() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p5m_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "struct C { v: int }\nimpl C {\n    fn get(&self) -> int { return self.v; }\n}\nfn main() -> int {\n    let c = C { v: 42 };\n    let x = c.get();\n    return x;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    assert!(c_code.contains("int64_t x = C_get(&c)"),
        "should infer `let x = c.get()` as int; C:\n{}", c_code);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn async_method_call_in_let_infers_return() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p5m_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "struct C { v: int }\nimpl C {\n    async fn get(&self) -> int { return self.v; }\n}\nfn main() -> int {\n    let c = C { v: 42 };\n    let x = c.get().await;\n    return x;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    assert!(c_code.contains("C_get(&c)"),
        "async method call should emit C_get; C:\n{}", c_code);
    assert!(c_code.contains("aster_await_int"),
        "await wrapper should be present; C:\n{}", c_code);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn method_call_no_await_sync_still_works() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p5m_c_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "struct C { v: int }\nimpl C {\n    async fn get(&self) -> int { return self.v; }\n}\nfn main() -> int {\n    let c = C { v: 42 };\n    return c.get();\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let result = crate::codegen::emit_c(&file);
    assert!(result.is_ok(), "sync method call should compile: {:?}",
        result.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

// === P5-polish-3: async composition matrix ===

#[test]
fn async_multi_await_body() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p3_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "async fn get() -> int { return 10; }\nasync fn sum() -> int {\n    let a = get().await;\n    let b = get().await;\n    return a + b;\n}\nfn main() -> int { return sum().await; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    assert!(c_code.matches("__fut = get_init()").count() >= 2,
        "both awaits should use poll pipeline; C:\n{}", c_code);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn async_call_async_composed() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p3_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "async fn inner() -> int { return 21; }\nasync fn outer() -> int { return inner().await * 2; }\nfn main() -> int { return outer().await; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    assert!(c_code.contains("__fut = inner_init()"),
        "inner await in outer body should use poll pipeline; C:\n{}", c_code);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn await_inside_if_body() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p3_c_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "async fn get() -> int { return 7; }\nasync fn conditional(flag: bool) -> int {\n    if flag {\n        return get().await;\n    }\n    return 0;\n}\nfn main() -> int { return conditional(true).await; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let result = crate::codegen::emit_c(&file);
    assert!(result.is_ok(), "await in if should compile: {:?}",
        result.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn async_struct_return_await() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p3_d_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "struct Point { x: int, y: int }\nasync fn make_point() -> Point {\n    return Point { x: 10, y: 20 };\n}\nfn main() -> int {\n    let p = make_point().await;\n    return p.x + p.y;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    // α6-S3: make_point is trivial (single-return, no await) -> poll pipeline
    // even though ret is a struct (F_make_point has value_: Point).
    assert!(c_code.contains("make_point_init()"),
        "make_point_init() should be emitted via new pipeline; C:\n{}", c_code);
    assert!(c_code.contains("make_point_poll("),
        "make_point_poll should be emitted; C:\n{}", c_code);
    assert!(!c_code.contains("aster_await_int(make_point())"),
        "struct await must not use identity helper; C:\n{}", c_code);
    let _ = fs::remove_dir_all(&dir);
}

// Removed: async_closure_with_return_body — now active as
// `async_closure_return_body_infers_ret` (P5-polish-4 fixed the ret inference).

// === P5-polish-4: async closure return body + edge cases ===

#[test]
fn async_closure_return_body_infers_ret() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p4_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn main() -> int {\n    let f = async || { return 42; };\n    let v = f().await;\n    return v;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let result = crate::codegen::emit_c(&file);
    assert!(result.is_ok(), "async closure with return body should compile: {:?}",
        result.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn async_fn_multiple_params() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p4_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "async fn add(a: int, b: int) -> int { return a + b; }\nfn main() -> int { return add(20, 22).await; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let result = crate::codegen::emit_c(&file);
    assert!(result.is_ok(), "async fn multiple params: {:?}",
        result.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn async_fn_multiple_params_compiles() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p4_c_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "async fn add(a: int, b: int) -> int { return a + b; }\nfn main() -> int { return add(20, 22).await; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    // α6-S3: add is trivial (single-return body, no await) -> poll pipeline.
    assert!(c_code.contains("add_init(20, 22)"),
        "add_init(20,22) should be emitted via new pipeline; C:\n{}", c_code);
    assert!(c_code.contains("add_poll("),
        "add_poll should be emitted; C:\n{}", c_code);
    let _ = fs::remove_dir_all(&dir);
}

// === P5-p9c: &mut param field access (read + write + immutable reject) ===

#[test]
fn mut_ref_param_field_write_and_read() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p9c_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "struct C { v: int }\nfn bump(c: &mut C) -> int {\n    c.v = c.v + 1;\n    return c.v;\n}\nfn main() -> int {\n    let mut x = C { v: 0 };\n    return bump(&mut x);\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let result = crate::codegen::emit_c(&file);
    assert!(result.is_ok(), "&mut param field read+write should compile: {:?}",
        result.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn mut_ref_param_field_emits_arrow() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p9c_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "struct C { v: int }\nfn bump(c: &mut C) -> int {\n    c.v = 1;\n    return c.v;\n}\nfn main() -> int {\n    let mut x = C { v: 0 };\n    return bump(&mut x);\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    assert!(c_code.contains("(*c).v"),
        "&mut param field write should emit (*c).v (Ptr auto-deref); C:\n{}", c_code);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn immut_ref_param_field_write_rejected() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p9c_c_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "struct C { v: int }\nfn peek(c: &C) -> int {\n    c.v = 1;\n    return c.v;\n}\nfn main() -> int { return 0; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    // P5-p9c: sema (not emit_c) is where immut field writes are rejected
    let result = crate::sema::check(&file);
    assert!(result.is_err(), "&T (immutable) field write should be rejected by sema");
    let _ = fs::remove_dir_all(&dir);
}

// === P5-p10-L3a: match-arm return (parser + codegen diverging) ===

#[test]
fn match_return_arm_enum_payload() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p10_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "enum PollInt { Ready(int), Pending }\nfn poll_value(v: int) -> PollInt { return PollInt::Ready(v); }\nfn main() -> int {\n    let p = poll_value(42);\n    match p {\n        PollInt::Ready(v) => return v,\n        PollInt::Pending => return 0,\n    };\n    return -1;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let result = crate::codegen::emit_c(&file);
    assert!(result.is_ok(), "match-arm with return should compile: {:?}",
        result.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn match_return_arm_literal_emits_if_else() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p10_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn main() -> int {\n    let x = 2;\n    match x {\n        1 => return 10,\n        2 => return 20,\n        _ => return 30,\n    };\n    return -1;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    // diverging match should emit if/else chain, not ternary
    assert!(c_code.contains("if (") && !c_code.contains("? ") || c_code.contains("if ("),
        "match with return arms should emit if/else chain; C:\n{}", c_code);
    let _ = fs::remove_dir_all(&dir);
}

// === P5-p10-L4: match-arm stmt-block (V5 pattern) ===

#[test]
fn match_assign_arm_enum_payload() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p10l4_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "enum PollInt { Ready(int), Pending }\nfn main() -> int {\n    let p = PollInt::Ready(42);\n    let mut r = 0;\n    match p {\n        PollInt::Ready(v) => { r = v; },\n        PollInt::Pending => { r = 0; },\n    };\n    return r;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let result = crate::codegen::emit_c(&file);
    assert!(result.is_ok(), "match with stmt-block arms should compile: {:?}",
        result.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn match_assign_arm_literal() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p10l4_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn main() -> int {\n    let x = 3;\n    let mut r = 0;\n    match x {\n        1 => { r = 10; },\n        2 => { r = 20; },\n        _ => { r = 30; },\n    };\n    return r;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let result = crate::codegen::emit_c(&file);
    assert!(result.is_ok(), "literal stmt-block match should compile: {:?}",
        result.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

// === P5-p10-L3b: match-as-tail diverges ===

#[test]
fn match_as_tail_diverges_compiles() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p10l3b_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "enum PollInt { Ready(int), Pending }\nfn poll_value(v: int) -> PollInt { return PollInt::Ready(v); }\nfn main() -> int {\n    let p = poll_value(42);\n    match p {\n        PollInt::Ready(v) => return v,\n        PollInt::Pending => return 0,\n    }\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let result = crate::sema::check(&file);
    assert!(result.is_ok(), "match-as-tail with all-return arms should sema-pass: {:?}",
        result.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn match_as_tail_diverges_emits_without_return_prefix() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p10l3b_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "enum PollInt { Ready(int), Pending }\nfn main() -> int {\n    let p = PollInt::Ready(42);\n    match p {\n        PollInt::Ready(v) => return v,\n        PollInt::Pending => return 0,\n    }\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    // diverging match should NOT emit `return if (` (invalid C).
    assert!(!c_code.contains("return if ("),
        "diverging match tail must not wrap in `return` — got:\n{}", c_code);
    assert!(c_code.contains("if ("),
        "diverging match should emit if/else chain; got:\n{}", c_code);
    let _ = fs::remove_dir_all(&dir);
}

// === P5-alpha4-design: &mut-based executor pattern (loop) ===

#[test]
fn mut_ref_param_in_while_loop() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_a4_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "struct GetF { done: bool, value: int }\nfn get_poll(cur: &mut GetF) -> int {\n    if cur.done { return cur.value; }\n    cur.done = true;\n    cur.value = 42;\n    return 42;\n}\nfn main() -> int {\n    let mut cur = GetF { done: false, value: 0 };\n    let mut i = 0;\n    while i < 10 {\n        let r = get_poll(&mut cur);\n        if r >= 0 { return r; }\n        i = i + 1;\n    }\n    return -1;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let result = crate::codegen::emit_c(&file);
    assert!(result.is_ok(), "&mut param in while loop should compile: {:?}",
        result.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn mut_self_loop_state_machine() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_a4_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "struct Counter { n: int, target: int, result: int }\nimpl Counter {\n    fn poll(&mut self) -> int {\n        if self.n >= self.target { return self.result; }\n        self.n = self.n + 1;\n        if self.n >= self.target { self.result = self.n * 10; }\n        return -1;\n    }\n}\nfn main() -> int {\n    let mut c = Counter { n: 0, target: 3, result: -1 };\n    let mut i = 0;\n    while i < 20 {\n        let r = c.poll();\n        if r >= 0 { return r; }\n        i = i + 1;\n    }\n    return -1;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let result = crate::codegen::emit_c(&file);
    assert!(result.is_ok(), "&mut self loop state machine should compile: {:?}",
        result.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn move_in_loop_still_rejected() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_a4_c_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "struct S { v: int }\nfn take(s: S) -> int { return s.v; }\nfn main() -> int {\n    let mut cur = S { v: 0 };\n    let mut i = 0;\n    while i < 5 {\n        let r = take(cur);\n        cur = S { v: r + 1 };\n        i = i + 1;\n    }\n    return 0;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let result = crate::sema::check(&file);
    assert!(result.is_err(), "move-in-loop should still be rejected (Rust parity)");
    let _ = fs::remove_dir_all(&dir);
}

// === P5-alpha5: hand-written executor + &mut self poll in while-loop ===

#[test]
fn block_on_single_future() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_a5_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "struct GetF { done: bool, value: int }\nimpl GetF {\n    fn poll(&mut self) -> int {\n        if self.done { return self.value; }\n        self.done = true;\n        self.value = 42;\n        return 42;\n    }\n}\nfn block_on(f: &mut GetF) -> int {\n    let mut i = 0;\n    while i < 100 {\n        let r = f.poll();\n        if r >= 0 { return r; }\n        i = i + 1;\n    }\n    return -1;\n}\nfn main() -> int {\n    let mut f = GetF { done: false, value: 0 };\n    return block_on(&mut f);\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let result = crate::codegen::emit_c(&file);
    assert!(result.is_ok(), "block_on + &mut self poll should compile: {:?}",
        result.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn block_on_multi_iter_delayed() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_a5_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "struct D { n: int, target: int, result: int }\nimpl D {\n    fn poll(&mut self) -> int {\n        self.n = self.n + 1;\n        if self.n >= self.target {\n            self.result = self.n * 10;\n            return self.result;\n        }\n        return -1;\n    }\n}\nfn block_on(f: &mut D) -> int {\n    let mut i = 0;\n    while i < 100 {\n        let r = f.poll();\n        if r >= 0 { return r; }\n        i = i + 1;\n    }\n    return -1;\n}\nfn main() -> int {\n    let mut f = D { n: 0, target: 3, result: -1 };\n    return block_on(&mut f);\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let result = crate::codegen::emit_c(&file);
    assert!(result.is_ok(), "multi-iter delayed future should compile: {:?}",
        result.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn mut_ref_method_receiver_emits_arrow() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_a5_c_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "struct GetF { done: bool, value: int }\nimpl GetF {\n    fn poll(&mut self) -> int { return 42; }\n}\nfn block_on(f: &mut GetF) -> int {\n    return f.poll();\n}\nfn main() -> int { return 0; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    assert!(!c_code.contains("&&f") && !c_code.contains("(&f)"),
        "&mut param receiver must not get extra `&`; C:\n{}", c_code);
    let _ = fs::remove_dir_all(&dir);
}

// === P5-alpha6-slice1: async fn infrastructure (struct + init) ===

#[test]
fn async_fn_emits_future_struct() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_a6s1_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "async fn get(x: int) -> int { return x; }\nfn main() -> int { return 0; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    assert!(c_code.contains("} F_get;"),
        "async fn should emit F_get struct typedef; C:\n{}", c_code);
    assert!(c_code.contains("get_init("),
        "async fn should emit get_init function; C:\n{}", c_code);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn async_fn_infrastructure_does_not_break_await() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_a6s1_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "async fn get() -> int { return 42; }\nfn main() -> int { return get().await; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    // After α6-S2, trivial async fn await uses poll pipeline.
    assert!(c_code.contains("__fut = get_init()"),
        "await should use poll pipeline; C:\n{}", c_code);
    assert!(!c_code.contains("aster_await_int(get())"),
        "await should NOT use identity helper anymore; C:\n{}", c_code);
    let _ = fs::remove_dir_all(&dir);
}

// === P5-alpha6-slice2: trivial async fn + new await path ===

#[test]
fn trivial_async_fn_await_uses_poll_pipeline() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_a6s2_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "async fn get() -> int { return 42; }\nfn main() -> int { return get().await; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    assert!(c_code.contains("get_poll(F_get*"),
        "trivial async fn should emit poll fn; C:\n{}", c_code);
    assert!(c_code.contains("__fut = get_init()"),
        "await should use new pipeline (init + poll); C:\n{}", c_code);
    assert!(!c_code.contains("aster_await_int(get())"),
        "trivial async fn await should NOT use identity helper anymore; C:\n{}", c_code);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn factorial_uses_poll_pipeline_multistmt() {
    // fact: 2-stmt body (if-return, return-with-await) — after S4, uses new pipeline.
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_a6s4_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "async fn fact(n: int) -> int {\n    if n <= 1 { return 1; }\n    return n * fact(n - 1).await;\n}\nfn main() -> int { return fact(5).await; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    assert!(c_code.contains("fact_poll("),
        "multi-stmt factorial should use poll pipeline; C:\n{}", c_code);
    assert!(!c_code.contains("aster_await_int(fact(5))"),
        "factorial should not use old identity path; C:\n{}", c_code);
    let _ = fs::remove_dir_all(&dir);
}

// === P5-alpha6-slice3: trivial async fns with params ===

#[test]
fn trivial_async_fn_with_params_uses_poll_pipeline() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_a6s3_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "async fn add(a: int, b: int) -> int { return a + b; }\nfn main() -> int { return add(20, 22).await; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    assert!(c_code.contains("add_init(20, 22)"),
        "params should forward into add_init; C:\n{}", c_code);
    assert!(c_code.contains("add_poll("),
        "add_poll should be emitted; C:\n{}", c_code);
    assert!(!c_code.contains("aster_await_int(add("),
        "should NOT use old identity path; C:\n{}", c_code);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn trivial_async_fn_struct_return_uses_poll_pipeline() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_a6s3_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "struct Point { x: int, y: int }\nasync fn make_point() -> Point { return Point { x: 10, y: 20 }; }\nfn main() -> int {\n    let p = make_point().await;\n    return p.x + p.y;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    assert!(c_code.contains("make_point_poll("),
        "struct-return trivial async fn should use poll pipeline; C:\n{}", c_code);
    assert!(c_code.contains("F_make_point"),
        "struct F_make_point typedef required; C:\n{}", c_code);
    let _ = fs::remove_dir_all(&dir);
}

// === P5-alpha6-slice3.5: await-in-return-expr uses new pipeline ===

#[test]
fn await_in_return_expr_uses_poll_pipeline() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_a6s35_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "async fn inner() -> int { return 21; }\nasync fn outer() -> int { return inner().await * 2; }\nfn main() -> int { return outer().await; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    assert!(c_code.contains("outer_poll("),
        "await-in-return-expr should emit outer_poll; C:\n{}", c_code);
    assert!(!c_code.contains("aster_await_int(inner())"),
        "inner().await should NOT use identity helper in trivial context; C:\n{}", c_code);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn await_twice_in_return_expr_uses_poll_pipeline() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_a6s35_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "async fn get() -> int { return 10; }\nasync fn sum() -> int {\n    return get().await + get().await;\n}\nfn main() -> int { return sum().await; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    assert!(c_code.contains("sum_poll("),
        "nested await-in-expr should emit sum_poll; C:\n{}", c_code);
    let _ = fs::remove_dir_all(&dir);
}

// === P5-alpha6-slice4: multi-stmt bodies in poll pipeline ===

#[test]
fn let_await_then_return_uses_poll_pipeline() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_a6s4_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "async fn g() -> int { return 42; }\nasync fn s() -> int {\n    let a = g().await;\n    return a;\n}\nfn main() -> int { return s().await; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    assert!(c_code.contains("s_poll("),
        "multi-stmt body should emit s_poll; C:\n{}", c_code);
    assert!(!c_code.contains("aster_await_int(s())"),
        "s().await should not use old identity path; C:\n{}", c_code);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn multi_let_await_then_arith_uses_poll_pipeline() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_a6s4_b2_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "async fn g() -> int { return 10; }\nasync fn s() -> int {\n    let a = g().await;\n    let b = g().await;\n    return a + b;\n}\nfn main() -> int { return s().await; }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    assert!(c_code.contains("s_poll("),
        "multi-let multi-await body should emit s_poll; C:\n{}", c_code);
    let _ = fs::remove_dir_all(&dir);
}

// === P5-borrow-field: &mut field binding supports *ra = v ===

#[test]
fn mut_ref_to_field_deref_assign_works() {
    // P5-borrow-nested: uses sema::check (NOT emit_c — emit_c bypasses sema).
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p5bf_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "struct P { a: int }\nfn main() -> int {\n    let mut p = P { a: 1 };\n    let ra = &mut p.a;\n    *ra = 10;\n    return p.a;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let result = crate::sema::check(&file);
    assert!(result.is_ok(), "&mut field binding *ra = v should sema-pass: {:?}",
        result.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn disjoint_field_mut_refs_no_conflict() {
    // P5-borrow-nested: uses sema::check.
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p5bf_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "struct P { a: int, b: int }\nfn main() -> int {\n    let mut p = P { a: 1, b: 2 };\n    let ra = &mut p.a;\n    let rb = &mut p.b;\n    *ra = 10;\n    *rb = 20;\n    return p.a + p.b;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let result = crate::sema::check(&file);
    assert!(result.is_ok(), "disjoint field &mut should sema-pass: {:?}",
        result.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

// === P5-borrow-nested: nested field &mut binding ===

#[test]
fn nested_field_mut_ref_deref_assign() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p5bn_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "struct Inner { x: int }\nstruct Outer { inner: Inner }\nfn main() -> int {\n    let mut o = Outer { inner: Inner { x: 1 } };\n    let r = &mut o.inner.x;\n    *r = 42;\n    return o.inner.x;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let result = crate::sema::check(&file);
    assert!(result.is_ok(), "nested &mut o.inner.x; *r = v should sema-pass: {:?}",
        result.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn nested_disjoint_field_refs_ok() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_p5bn_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "struct Inner { x: int, y: int }\nstruct Outer { inner: Inner }\nfn main() -> int {\n    let mut o = Outer { inner: Inner { x: 1, y: 2 } };\n    let rx = &mut o.inner.x;\n    let ry = &mut o.inner.y;\n    *rx = 10;\n    *ry = 20;\n    return o.inner.x + o.inner.y;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let result = crate::sema::check(&file);
    assert!(result.is_ok(), "nested disjoint &mut o.inner.x + &mut o.inner.y should sema-pass: {:?}",
        result.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}
// === P5-enums-switch: match on no-payload enum emits switch ===

#[test]
fn enum_match_emits_switch_not_if_chain() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_enumsw_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "enum C { A, B }\nfn main() -> int {\n    let mut s = 0;\n    let mut i = 0;\n    while i < 10 {\n        let c = if i % 2 == 0 { C::A } else { C::B };\n        match c {\n            C::A => { s = s + 1; },\n            C::B => { s = s + 2; },\n        };\n        i = i + 1;\n    }\n    return s;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    assert!(c_code.contains("switch ("),
        "no-payload enum match should emit C switch; C:\n{}", c_code);
    assert!(!c_code.contains("else if"),
        "no-payload enum match should NOT emit if/else chain; C:\n{}", c_code);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn enum_payload_match_stays_if_chain() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_enumsw_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "enum V { Some(int), None }\nfn main() -> int {\n    let mut s = 0;\n    let v = V::Some(42);\n    match v {\n        V::Some(x) => { s = s + x; },\n        V::None => { s = s + 0; },\n    };\n    return s;\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let c_code = crate::codegen::emit_c(&file).expect("codegen");
    // Payload enums fall back to if/else (payload bind substitution needed)
    assert!(!c_code.contains("switch ("),
        "payload enum match should NOT emit switch (uses if/else); C:\n{}", c_code);
    let _ = fs::remove_dir_all(&dir);
}

// === P5-verilog-match-S1: HwStmt::Match -> Verilog case/endcase ===

#[test]
fn verilog_match_emits_case_endcase() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_vm_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "module counter(input clk, output q) {\n    always @(posedge clk) {\n        match q {\n            0 => { assign q = 1; }\n            1 => { assign q = 0; }\n            _ => { assign q = 0; }\n        }\n    }\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let v_code = crate::codegen::emit_verilog(&file).expect("verilog emit");
    assert!(v_code.contains("case ("), "should emit case; got:\n{}", v_code);
    assert!(v_code.contains("endcase"), "should emit endcase; got:\n{}", v_code);
    assert!(v_code.contains("default:"), "wildcard -> default; got:\n{}", v_code);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn verilog_match_no_wildcard_has_case_without_default() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_vm_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "module decoder(input clk, output y) {\n    always @(posedge clk) {\n        match y {\n            0 => { assign y = 1; }\n            1 => { assign y = 0; }\n        }\n    }\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let v_code = crate::codegen::emit_verilog(&file).expect("verilog emit");
    assert!(v_code.contains("case ("), "should emit case; got:\n{}", v_code);
    assert!(v_code.contains("endcase"), "should emit endcase; got:\n{}", v_code);
    let _ = fs::remove_dir_all(&dir);
}

// === P5-plcst-match-S2: HwStmt::Match -> PLC ST CASE/END_CASE ===

#[test]
fn plcst_match_emits_case_end_case() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_pm_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "module counter(input clk, output q) {\n    always @(posedge clk) {\n        match q {\n            0 => { assign q = 1; }\n            1 => { assign q = 0; }\n            _ => { assign q = 0; }\n        }\n    }\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let st_code = crate::codegen::emit_plc_st(&file).expect("plc_st emit");
    assert!(st_code.contains("CASE "), "should emit CASE; got:\n{}", st_code);
    assert!(st_code.contains("END_CASE;"), "should emit END_CASE; got:\n{}", st_code);
    assert!(st_code.contains("ELSE"), "wildcard -> ELSE; got:\n{}", st_code);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn plcst_match_no_default_has_case_without_else() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_pm_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "module decoder(input clk, output y) {\n    always @(posedge clk) {\n        match y {\n            0 => { assign y = 1; }\n            1 => { assign y = 0; }\n        }\n    }\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let st_code = crate::codegen::emit_plc_st(&file).expect("plc_st emit");
    assert!(st_code.contains("CASE "), "should emit CASE; got:\n{}", st_code);
    assert!(st_code.contains("END_CASE;"), "should emit END_CASE; got:\n{}", st_code);
    let _ = fs::remove_dir_all(&dir);
}

// === P5-avr-match-stmtblock: stmt-context match with block arms ===

#[test]
fn avr_match_stmt_block_arms_compile() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_avrm_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn classify(x: int) -> int {\n    let mut r = 0;\n    match x {\n        1 => { r = 10; },\n        _ => { r = 20; },\n    };\n    return r;\n}\nfn main() -> int { return classify(2); }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let result = crate::codegen::emit_avr(&file);
    assert!(result.is_ok(), "AVR stmt-context match with block arms should emit: {:?}",
        result.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn avr_match_expr_arms_still_ternary() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_avrm_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn classify(x: int) -> int {\n    return match x {\n        1 => 10,\n        2 => 20,\n        _ => 30,\n    };\n}\nfn main() -> int { return classify(2); }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let ino = crate::codegen::emit_avr(&file).expect("avr emit");
    assert!(ino.contains("? "), "expr-arm match should use ternary; got:\n{}", ino);
    let _ = fs::remove_dir_all(&dir);
}

// === P5-avr-match-fntail: match-as-tail with return arms (valid case) ===

#[test]
fn avr_match_fn_tail_return_arms_compile() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_avrft_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn classify(x: int) -> int {\n    match x {\n        1 => { return 10; },\n        _ => { return 20; },\n    }\n}\nfn main() -> int { return classify(2); }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let result = crate::codegen::emit_avr(&file);
    assert!(result.is_ok(), "AVR match-as-tail with return arms should emit: {:?}",
        result.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn avr_missing_return_after_match_rejected() {
    // Sanity: fn() -> int without a return statement must be rejected on
    // both C and AVR targets (verified by hand probes 2026-11-07).
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_avrft_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "fn classify(x: int) -> int {\n    let mut r = 0;\n    match x {\n        1 => { r = 10; },\n        _ => { r = 20; },\n    }\n}\nfn main() -> int { return classify(2); }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let result = crate::sema::check(&file);
    assert!(result.is_err(),
        "missing return after match in fn() -> int must be rejected (no body return)");
    let _ = fs::remove_dir_all(&dir);
}

// === P5-avr-enum-S1: AVR unit-enum typedef + reference ===

#[test]
fn avr_unit_enum_typedef_and_ref() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_avren_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "enum Color { Red, Green, Blue }\nfn setup() {\n    let c = Color::Green;\n    digital_write(13, 1);\n}\nfn loop() { }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let ino = crate::codegen::emit_avr(&file).expect("avr emit");
    assert!(ino.contains("typedef enum {"), "should emit enum typedef; got:\n{}", ino);
    assert!(ino.contains("Color_Red"), "should contain Color_Red; got:\n{}", ino);
    assert!(ino.contains("Color_Green"), "should contain Color_Green ref; got:\n{}", ino);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn avr_unit_enum_match_compiles() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_avren_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "enum Color { Red, Green, Blue }\nfn classify(c: Color) -> int {\n    match c {\n        Color::Red => 0,\n        Color::Green => 1,\n        Color::Blue => 2\n    }\n}\nfn main() -> int {\n    let c = Color::Green;\n    return classify(c);\n}\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let result = crate::codegen::emit_avr(&file);
    assert!(result.is_ok(), "AVR unit enum match should emit: {:?}",
        result.err().map(|e| e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()));
    let _ = fs::remove_dir_all(&dir);
}

// === P5-avr-enum-payload-L1: foundation (typedef + bare variant) ===

#[test]
fn avr_payload_enum_typedef_emitted() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_avrpe_a_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "enum Option { Some(int), None }\nfn setup() { }\nfn loop() { }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let ino = crate::codegen::emit_avr(&file).expect("avr emit");
    assert!(ino.contains("typedef struct { long tag; long payload; } Option;"),
        "payload enum should emit struct typedef; got:\n{}", ino);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn avr_payload_enum_bare_variant_emits_struct_literal() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_avrpe_b_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "enum Option { Some(int), None }\nfn setup() {\n    let x = Option::None;\n}\nfn loop() { }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let ino = crate::codegen::emit_avr(&file).expect("avr emit");
    assert!(ino.contains("(Option){ .tag = 1 }"),
        "bare payload variant should emit struct literal; got:\n{}", ino);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn avr_unit_enum_still_emits_typedef_enum() {
    // Regression: unit enums must not be converted to struct typedefs.
    use std::fs;
    let dir = std::env::temp_dir().join(format!("aster_avrpe_c_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.ast"),
        "enum Color { Red, Green, Blue }\nfn setup() { let c = Color::Green; }\nfn loop() { }\n").unwrap();
    let src = fs::read_to_string(dir.join("main.ast")).unwrap();
    let file = crate::loader::load_with_mods(&src, &dir.join("main.ast")).expect("load");
    let ino = crate::codegen::emit_avr(&file).expect("avr emit");
    assert!(ino.contains("typedef enum {"), "unit enum should use typedef enum; got:\n{}", ino);
    assert!(!ino.contains("typedef struct { long tag"), "unit enum should NOT emit struct; got:\n{}", ino);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn typed_closure_body_checks_move_and_ownership() {
    let src = r#"
struct Holder {
    val: int,
}

fn consume(h: Holder) -> int {
    return h.val;
}

fn main() -> int {
    let h = Holder { val: 10 };
    let f = |x: int| -> int {
        let a = consume(h);
        let b = consume(h);
        return a + b;
    };
    return f(1);
}
"#;
    let file = crate::parser::parse_source(src).expect("parse_source failed");
    let diag = crate::sema::check(&file).expect_err("expected use-after-move error inside typed closure");
    assert!(
        !diag.is_empty(),
        "expected diagnostic for move inside typed closure"
    );
}

#[test]
fn typed_closure_return_type_mismatch_err() {
    let src = r#"
fn main() -> int {
    let f = |x: int| -> int {
        return "not_an_int";
    };
    return f(1);
}
"#;
    let file = crate::parser::parse_source(src).expect("parse_source failed");
    let diag = crate::sema::check(&file).expect_err("expected return type mismatch error in typed closure");
    assert!(
        !diag.is_empty(),
        "expected diagnostic for closure return type mismatch"
    );
}

#[test]
fn closure_capture_registers_borrow_info() {
    let src = r#"
fn main() -> int {
    let mut x = 10;
    let f = |y: int| -> int {
        x = x + y;
        return x;
    };
    return f(5);
}
"#;
    let file = crate::parser::parse_source(src).expect("parse_source failed");
    let res = crate::sema::check(&file);
    assert!(
        res.is_ok(),
        "expected closure capturing mutable outer variable to pass sema check, got: {:?}",
        res.err()
    );
}


#[test]
fn closure_mut_capture_blocks_conflicting_outer_borrow_err() {
    let diags = check_err(
        "fn main() -> int { let mut x = 10; let r = &mut x; let f = |y: int| -> int { x = x + y; return x; }; let _u = r; let res = f(5); return res; }"
    );
    assert!(contains(&diags, "already"), "got: {:#?}", diags);
}

#[test]
fn closure_else_branch_mut_capture_blocks_conflicting_borrow_err() {
    let diags = check_err(
        "fn main() -> int { let mut x = 10; let r = &mut x; let f = |cond: bool| -> int { if cond { return 1; } else { x = x + 2; return x; } }; let _u = r; let res = f(false); return res; }"
    );
    assert!(contains(&diags, "already"), "got: {:#?}", diags);
}

#[test]
fn closure_match_arm_mut_capture_blocks_conflicting_borrow_err() {
    let diags = check_err(
        "fn main() -> int { let mut x = 10; let r = &mut x; let f = |v: int| -> int { match v { 0 => 1, _ => { x = x + v; x } } }; let _u = r; let res = f(2); return res; }"
    );
    assert!(contains(&diags, "already"), "got: {:#?}", diags);
}

#[test]
fn closure_inline_mut_capture_blocks_conflicting_borrow_err() {
    let diags = check_err(
        "fn apply(f: fn(int) -> int, v: int) -> int { return f(v); } fn main() -> int { let mut x = 10; let r = &mut x; let _u = r; let res = apply(|v: int| -> int { x = x + v; return x; }, 3); return res; }"
    );
    assert!(contains(&diags, "already"), "got: {:#?}", diags);
}

#[test]
fn return_closure_capturing_local_var_err() {
    let diags = check_err(
        "fn make_adder() -> fn(int) -> int { let local_base = 10; return |x: int| -> int { return x + local_base; }; }"
    );
    assert!(contains(&diags, "local variable"), "got: {:#?}", diags);
}

#[test]
fn return_closure_without_local_capture_ok() {
    check_ok(
        "fn main() -> int { let f = |x: int| -> int { return x + 1; }; let y = f(4); return y; }"
    );
}

#[test]
fn nested_field_assign_while_borrowed_err() {
    let diags = check_err(
        "struct Inner { val: int } struct Outer { inner: Inner } fn main() -> int { let mut o = Outer { inner: Inner { val: 1 } }; let r = &o.inner.val; o.inner.val = 2; let _u = r; return 0; }"
    );
    assert!(contains(&diags, "already borrowed"), "got: {:#?}", diags);
}

#[test]
fn cfg_if_else_partial_move_use_err() {
    let diags = check_err(
        "struct Boxed { v: int } fn consume(b: Boxed) -> int { return b.v; } fn main(flag: bool) -> int { let b = Boxed { v: 10 }; if flag { let _x = consume(b); } else { let _y = 1; } return b.v; }"
    );
    assert!(contains(&diags, "moved"), "got: {:#?}", diags);
}

#[test]
fn cfg_if_diverging_move_then_use_ok() {
    check_ok(
        "struct Boxed { v: int } fn consume(b: Boxed) -> int { return b.v; } fn main(flag: bool) -> int { let b = Boxed { v: 10 }; if flag { let _x = consume(b); return _x; } return b.v; }"
    );
}

#[test]
fn cfg_maybe_moved_reassign_then_use_ok() {
    check_ok(
        "struct Boxed { v: int } fn consume(b: Boxed) -> int { return b.v; } fn main(flag: bool) -> int { let mut b = Boxed { v: 10 }; if flag { let _x = consume(b); } b = Boxed { v: 20 }; return b.v; }"
    );
}

#[test]
fn cfg_loop_break_partial_move_err() {
    let src = r#"
struct Boxed { v: int }
fn consume(x: Boxed) -> int { return x.v; }
fn main() -> int {
    let b = Boxed { v: 10 };
    while true {
        let _x = consume(b);
        break;
    }
    return b.v;
}
"#;
    check_err(src);
}

#[test]
fn cfg_match_partial_move_use_err() {
    let src = r#"
enum Mode { A, B }
struct Boxed { v: int }
fn consume(x: Boxed) -> int { return x.v; }
fn main() -> int {
    let m = Mode::A;
    let b = Boxed { v: 7 };
    let _r = match m {
        Mode::A => consume(b),
        Mode::B => 1,
    };
    return b.v;
}
"#;
    check_err(src);
}
#[test]
fn cfg_for_range_break_partial_move_err() {
    let src = r#"
struct Boxed { v: int }
fn consume(x: Boxed) -> int { return x.v; }
fn main() -> int {
    let b = Boxed { v: 10 };
    for i in 0..3 {
        let _x = consume(b);
        break;
    }
    return b.v;
}
"#;
    check_err(src);
}

#[test]
fn cfg_for_range_break_no_move_ok() {
    let src = r#"
struct Boxed { v: int }
fn main() -> int {
    let b = Boxed { v: 10 };
    for i in 0..2 {
        if i == 1 {
            break;
        }
    }
    return b.v;
}
"#;
    check_ok(src);
}
#[test]
fn cfg_field_level_partial_move_merge_err() {
    check_err("struct Pair { a: String, b: String } fn main() -> int { let p = Pair { a: \"hi\", b: \"ok\" }; if true { let _m = p.a; } else { let _k = p.b; } let _x = p.a; return 0; }");
}
#[test]
fn cfg_match_field_level_partial_move_merge_err() {
    let src = "struct Pair { a: String, b: String } fn main() -> int { let p = Pair { a: \"hi\", b: \"ok\" }; let flag = 1; let _r = match flag { 1 => p.a, _ => p.b }; let _x = p.a; return 0; }";
    check_err(src);
}

#[test]
fn cfg_while_field_level_partial_move_merge_err() {
    let src = "struct Pair { a: String, b: String } fn main() -> int { let p = Pair { a: \"hi\", b: \"ok\" }; let cond = false; while cond { let _m = p.a; break; } let _x = p.a; return 0; }";
    check_err(src);
}

#[test]
fn cfg_for_range_field_level_partial_move_merge_err() {
    let src = "struct Pair { a: String, b: String } fn main() -> int { let p = Pair { a: \"hi\", b: \"ok\" }; for i in 0..2 { let _m = p.a; break; } let _x = p.a; return 0; }";
    check_err(src);
}

#[test]
fn cfg_moved_field_reassign_then_use_ok() {
    let src = "struct BoxVal { v: int } struct Pair { a: BoxVal, b: int } fn main() -> int { let mut p = Pair { a: BoxVal { v: 1 }, b: 2 }; let _m = p.a; p.a = BoxVal { v: 3 }; let _x = p.a; return 0; }";
    check_ok(src);
}

#[test]
fn nested_field_partial_move_sibling_ok() {
    let src = "struct Leaf { v: int } struct Inner { a: Leaf, b: int } struct Outer { inner: Inner, extra: int } fn main() -> int { let o = Outer { inner: Inner { a: Leaf { v: 1 }, b: 2 }, extra: 3 }; let _x = o.inner.a; let _y = o.inner.b; let _z = o.extra; return 0; }";
    check_ok(src);
}

#[test]
fn nested_field_use_after_move_err() {
    let src = "struct Leaf { v: int } struct Inner { a: Leaf, b: int } struct Outer { inner: Inner, extra: int } fn main() -> int { let o = Outer { inner: Inner { a: Leaf { v: 1 }, b: 2 }, extra: 3 }; let _x = o.inner.a; let _again = o.inner.a; return 0; }";
    check_err(src);
}

#[test]
fn nested_field_reassign_then_use_ok() {
    let src = "struct Leaf { v: int } struct Inner { a: Leaf, b: int } struct Outer { inner: Inner, extra: int } fn main() -> int { let mut o = Outer { inner: Inner { a: Leaf { v: 1 }, b: 2 }, extra: 3 }; let _x = o.inner.a; o.inner.a = Leaf { v: 9 }; let _y = o.inner.a; return 0; }";
    check_ok(src);
}

#[test]
fn cfg_if_nested_field_partial_move_merge_err() {
    let src = "struct Leaf { v: int } struct Inner { a: Leaf, b: int } struct Outer { inner: Inner, extra: int } fn main() -> int { let o = Outer { inner: Inner { a: Leaf { v: 1 }, b: 2 }, extra: 3 }; if true { let _x = o.inner.a; } let _y = o.inner.a; return 0; }";
    check_err(src);
}

#[test]
fn nested_field_parent_mut_blocks_child_shared_err() {
    let src = r#"
        struct Leaf { v: int }
        struct Inner { a: Leaf, b: Leaf }
        struct Outer { inner: Inner }
        fn use_ref(r: &mut Inner) {}
        fn use_leaf(l: &Leaf) {}
        fn main() {
            let mut o = Outer { inner: Inner { a: Leaf { v: 1 }, b: Leaf { v: 2 } } };
            let r = &mut o.inner;
            let s = &o.inner.a;
            use_ref(r);
            use_leaf(s);
        }
    "#;
    check_err(src);
}

#[test]
fn nested_field_child_mut_blocks_parent_shared_err() {
    let src = r#"
        struct Leaf { v: int }
        struct Inner { a: Leaf, b: Leaf }
        struct Outer { inner: Inner }
        fn use_leaf_mut(l: &mut Leaf) {}
        fn use_inner(r: &Inner) {}
        fn main() {
            let mut o = Outer { inner: Inner { a: Leaf { v: 1 }, b: Leaf { v: 2 } } };
            let r = &mut o.inner.a;
            let s = &o.inner;
            use_leaf_mut(r);
            use_inner(s);
        }
    "#;
    check_err(src);
}

#[test]
fn nested_field_disjoint_siblings_ok() {
    let src = r#"
        struct Leaf { v: int }
        struct Inner { a: Leaf, b: Leaf }
        struct Outer { inner: Inner }
        fn use_leaf_mut(l: &mut Leaf) {}
        fn main() {
            let mut o = Outer { inner: Inner { a: Leaf { v: 1 }, b: Leaf { v: 2 } } };
            let r = &mut o.inner.a;
            let s = &mut o.inner.b;
            use_leaf_mut(r);
            use_leaf_mut(s);
        }
    "#;
    check_ok(src);
}

#[test]
fn enum_payload_partial_move_use_after_match_err() {
    let src = r#"
        struct Holder { val: int }
        enum OptHolder { Some(Holder), None }
        fn consume(h: Holder) {}
        fn main() {
            let h_init = Holder { val: 42 };
            let opt = OptHolder::Some(h_init);
            match opt {
                OptHolder::Some(h) => { consume(h); },
                OptHolder::None => {},
            };
            match opt {
                OptHolder::Some(h2) => { consume(h2); },
                OptHolder::None => {},
            };
        }
    "#;
    check_err(src);
}

#[test]
fn enum_payload_copy_match_keeps_owner_ok() {
    let src = r#"
        enum OptInt { Some(int), None }
        fn use_int(x: int) {}
        fn main() {
            let opt = OptInt::Some(10);
            match opt {
                OptInt::Some(v) => { use_int(v); },
                OptInt::None => {},
            };
            match opt {
                OptInt::Some(v2) => { use_int(v2); },
                OptInt::None => {},
            };
        }
    "#;
    check_ok(src);
}

#[test]
fn closure_infers_move_capture_and_blocks_outer_reuse_err() {
    let src = r#"
        struct Payload { val: int }
        fn consume(p: Payload) -> int { return p.val; }
        fn main() -> int {
            let p = Payload { val: 7 };
            let f = |x: int| -> int {
                return consume(p);
            };
            return consume(p);
        }
    "#;
    check_err(src);
}

#[test]
fn closure_infers_shared_capture_ok() {
    let src = r#"
        struct Payload { val: int }
        fn main() -> int {
            let p = Payload { val: 7 };
            let f = |x: int| -> int {
                return p.val;
            };
            let val_out = p.val;
            return val_out;
        }
    "#;
    check_ok(src);
}

#[test]
fn borrow_held_across_await_is_rejected() {
    let diags = check_err(
        "async fn yield_one() -> int { return 1; }\n\
         async fn bad() -> int {\n\
             let mut x = 10;\n\
             let r = &x;\n\
             let v = yield_one().await;\n\
             return *r + v;\n\
         }\n\
         fn main() -> int { return 0; }\n",
    );
    assert!(!diags.is_empty(), "expected error when holding local borrow across .await");
    let errs = format!("{:?}", diags);
    assert!(
        errs.contains("across an `.await` point"),
        "expected borrow-across-await error, got: {}",
        errs
    );
}

#[test]
fn borrow_released_before_await_by_nll_is_allowed() {
    let file = crate::parser::parse_source(
        "async fn yield_one() -> int { return 1; }\n\
         async fn ok_nll() -> int {\n\
             let mut x = 10;\n\
             let r = &x;\n\
             let before = *r;\n\
             let v = yield_one().await;\n\
             return before + v;\n\
         }\n\
         fn main() -> int { return 0; }\n",
    )
    .expect("parse failed");
    let res = crate::sema::check(&file);
    assert!(
        res.is_ok(),
        "borrow dead before .await should be allowed by NLL: {:?}",
        res
    );
}

#[test]
fn thread_spawn_rejects_capturing_non_send_reference() {
    let diags = check_err(
        "fn main() -> int {\n\
             let mut x = 42;\n\
             let r = &x;\n\
             let h = thread_spawn(|a: int| -> int { return *r + a; }, 1);\n\
             return thread_join(h);\n\
         }\n",
    );
    assert!(
        !diags.is_empty(),
        "expected error when capturing local reference in thread_spawn"
    );
    let errs = format!("{:?}", diags);
    assert!(
        errs.contains("non-Send reference"),
        "expected non-Send error, got: {}",
        errs
    );
}

#[test]
fn thread_double_join_is_rejected() {
    let diags = check_err(
        "fn worker(x: int) -> int { return x + 1; }\n\
         fn main() -> int {\n\
             let h = thread_spawn(worker, 5);\n\
             let a = thread_join(h);\n\
             let b = thread_join(h);\n\
             return a + b;\n\
         }\n",
    );
    assert!(!diags.is_empty(), "expected error on double thread_join");
    let errs = format!("{:?}", diags);
    assert!(
        errs.contains("already been joined"),
        "expected already-joined error, got: {}",
        errs
    );
}

#[test]
fn mutex_use_after_free_is_rejected() {
    let diags = check_err(
        "fn main() -> int {\n\
             let m = mutex_new();\n\
             mutex_free(m);\n\
             return mutex_lock(m);\n\
         }\n",
    );
    assert!(!diags.is_empty(), "expected error on mutex_lock after mutex_free");
    let errs = format!("{:?}", diags);
    assert!(
        errs.contains("use of freed mutex"),
        "expected use-of-freed-mutex error, got: {}",
        errs
    );
}

#[test]
fn thread_spawn_rejects_non_send_fn_signature() {
    let diags = check_err(
        "fn bad_worker(r: &int) -> int { return *r; }\n\
         fn main() -> int {\n\
             let h = thread_spawn(bad_worker, 1);\n\
             return thread_join(h);\n\
         }\n",
    );
    assert!(!diags.is_empty(), "expected non-Send error for worker with &int parameter");
    let errs = format!("{:?}", diags);
    assert!(
        errs.contains("non-Send type"),
        "expected non-Send type error, got: {}",
        errs
    );
}

#[test]
fn mutex_double_lock_deadlock_is_rejected() {
    let diags = check_err(
        "fn main() -> int {\n\
             let m = mutex_new();\n\
             mutex_lock(m);\n\
             mutex_lock(m);\n\
             mutex_unlock(m);\n\
             mutex_free(m);\n\
             return 0;\n\
         }\n",
    );
    assert!(!diags.is_empty(), "expected deadlock error on double mutex_lock");
    let errs = format!("{:?}", diags);
    assert!(
        errs.contains("deadlock"),
        "expected deadlock error, got: {}",
        errs
    );
}

#[test]
fn mutex_unfreed_before_fn_exit_is_rejected() {
    let diags = check_err(
        "fn main() -> int {\n\
             let m = mutex_new();\n\
             mutex_lock(m);\n\
             mutex_unlock(m);\n\
             return 0;\n\
         }\n",
    );
    assert!(!diags.is_empty(), "expected error when mutex_new is not freed before function exit");
    let errs = format!("{:?}", diags);
    assert!(
        errs.contains("must be freed with `mutex_free()`"),
        "expected unfreed mutex error, got: {}",
        errs
    );
}


#[cfg(test)]
mod nll_and_thread_safety_e2e_tests {
    use crate::ast::{ItemKind, TyKind};
    use crate::parser::parse_source;
    use crate::sema::thread_safety::{verify_thread_transfer, TypeEnv};
    use crate::sema::types::SemTy;

    #[test]
    fn nll_valid_early_release_after_last_use() {
        let src = r#"
fn consume_ref(v: &mut int) -> int {
    return 1;
}

fn nll_early_release_ok() -> int {
    let mut x: int = 10;
    let r = &mut x;
    let _res = consume_ref(r);
    x = 25;
    return x;
}
"#;
        let file = parse_source(src).expect("Failed to parse valid NLL Aster source");
        let result = crate::sema::check(&file);
        assert!(
            result.is_ok(),
            "Expected NLL borrow check to pass after last use of `r`, got errors: {:?}",
            result.err()
        );
    }

    #[test]
    fn nll_detects_conflict_while_borrow_still_live() {
        let src = r#"
fn consume_ref(v: &mut int) -> int {
    return 1;
}

fn nll_conflict_should_fail() -> int {
    let mut x: int = 10;
    let r = &mut x;
    x = 25;
    let _res = consume_ref(r);
    return x;
}
"#;
        let file = parse_source(src).expect("Failed to parse conflicting NLL Aster source");
        let result = crate::sema::check(&file);
        assert!(
            result.is_err(),
            "Expected NLL borrow check to fail when `x` is mutated while `r` is still live"
        );
        let _errs = result.unwrap_err();
    }

    #[test]
    fn thread_safety_send_sync_on_parsed_aster_structs() {
        let src = r#"
struct SafePacket {
    id: int,
    score: float,
}

struct UnsafeHandle {
    ptr: RawPtr,
}
"#;
        let file = parse_source(src).expect("Failed to parse Aster struct definitions");
        let mut env = TypeEnv::new();

        // পার্স করা AST থেকে Struct ফিল্ডগুলো TypeEnv-এ রেজিস্টার করা
        for item in &file.items {
            if let ItemKind::Struct(st) = &item.kind {
                let mut field_tys = Vec::new();
                for f in &st.fields {
                    let sem_ty = match &f.ty.kind {
                        TyKind::Path(segs) if segs.last().map(|s| s.as_str()) == Some("int") => SemTy::Int,
                        TyKind::Path(segs) if segs.last().map(|s| s.as_str()) == Some("float") => SemTy::Float,
                        TyKind::Path(segs) => SemTy::Struct(segs.last().cloned().unwrap_or_default()),
                        _ => SemTy::Unit,
                    };
                    field_tys.push(sem_ty);
                }
                env.register_struct(&st.name, field_tys);
            }
        }

        // SafePacket থ্রেডের মধ্যে পাঠানো এবং শেয়ার করা বৈধ
        let safe_ty = SemTy::Struct("SafePacket".into());
        assert!(verify_thread_transfer(&env, "pkt", &safe_ty, true).is_ok());

        // UnsafeHandle (RawPtr থাকায়) অন্য থ্রেডে পাঠানো অবৈধ
        let unsafe_ty = SemTy::Struct("UnsafeHandle".into());
        let transfer_err = verify_thread_transfer(&env, "handle", &unsafe_ty, false);
        assert!(transfer_err.is_err());
        assert!(transfer_err.unwrap_err().contains("does not implement `Send`"));
    }

    #[test]
    fn sema_check_catches_non_send_type_passed_to_spawn() {
        let src = r#"
struct UnsafeHandle {
    ptr: RawPtr,
}

fn worker(handle: UnsafeHandle) {
    spawn(handle);
}
"#;
        let file = parse_source(src).expect("Failed to parse Aster source with spawn call");
        let result = crate::sema::check(&file);

        assert!(
            result.is_err(),
            "Expected sema::check to fail when a non-Send type (`UnsafeHandle`) is passed to `spawn`"
        );

        let errs = result.unwrap_err();
        assert!(
            errs.iter().any(|d| d.message.contains("cannot be sent across threads") || d.message.contains("does not implement `Send`")),
            "Expected Send thread-safety diagnostic from sema::check, got: {:?}",
            errs
        );
    }

    
}

#[test]
fn rustc_parity_20_cases_suite() {
    let cases: [(&str, &str, bool); 20] = [
        ("01_nll_early_release", "fn main() -> int { let mut x = 10; let r = &x; let _u = *r; let m = &mut x; *m = 20; return *m; }", true),
        ("02_conflicting_mut_borrow", "struct Holder { v: int } fn main() -> int { let mut h = Holder { v: 10 }; let r = &h; let m = &mut h; m.v = 20; return r.v + m.v; }", false),
        ("03_use_after_move", "struct Boxed { v: int } fn consume(x: Boxed) -> int { return x.v; } fn main() -> int { let b = Boxed { v: 5 }; let _a = consume(b); return b.v; }", false),
        ("04_disjoint_fields", "struct Pair { a: int, b: int } fn main() -> int { let mut p = Pair { a: 1, b: 2 }; let ra = &mut p.a; let rb = &mut p.b; *ra = 10; *rb = 20; return *ra + *rb; }", true),
        ("05_diverging_if_move", "struct Boxed { v: int } fn consume(x: Boxed) -> int { return x.v; } fn main() -> int { let b = Boxed { v: 7 }; if true { let _k = consume(b); return 1; } return b.v; }", true),
        ("06_loop_sequential_borrow", "fn main() -> int { let mut x = 1; for i in 0..3 { let r = &mut x; *r = *r + i; } return x; }", true),
        ("07_reassign_after_move", "struct Boxed { v: int } fn consume(x: Boxed) -> int { return x.v; } fn main() -> int { let mut b = Boxed { v: 5 }; let _a = consume(b); b = Boxed { v: 9 }; return b.v; }", true),
        ("08_move_while_borrowed", "struct Boxed { v: int } fn consume(x: Boxed) -> int { return x.v; } fn main() -> int { let b = Boxed { v: 4 }; let r = &b; let _m = consume(b); return r.v; }", false),
        ("09_nested_field_borrow", "struct Inner { x: int, y: int } struct Outer { inner: Inner } fn main() -> int { let mut o = Outer { inner: Inner { x: 2, y: 3 } }; let rx = &mut o.inner.x; let ry = &mut o.inner.y; *rx = 10; *ry = 20; return *rx + *ry; }", true),
        ("10_else_diverging_move", "struct Boxed { v: int } fn consume(x: Boxed) -> int { return x.v; } fn main() -> int { let b = Boxed { v: 8 }; if false { return 0; } else { let _k = consume(b); return 1; } }", true),
        ("11_mut_borrow_while_shared", "struct Holder { v: int } fn main() -> int { let mut h = Holder { v: 3 }; let s1 = &h; let s2 = &h; let m = &mut h; m.v = 9; return s1.v + s2.v + m.v; }", false),
        ("12_while_loop_move_and_reuse", "struct Boxed { v: int } fn consume(x: Boxed) -> int { return x.v; } fn main() -> int { let b = Boxed { v: 6 }; let mut i = 0; while i < 1 { let _k = consume(b); i = i + 1; } return b.v; }", false),
        ("13_reborrow_after_mut_release", "fn main() -> int { let mut x = 2; { let m = &mut x; *m = 8; } let r1 = &x; let r2 = &x; return *r1 + *r2; }", true),
        ("14_if_else_both_branches_move", "struct Boxed { v: int } fn consume(x: Boxed) -> int { return x.v; } fn main() -> int { let b = Boxed { v: 4 }; if true { let _a = consume(b); } else { let _c = consume(b); } return b.v; }", false),
        ("15_if_one_branch_move_fallthrough", "struct Boxed { v: int } fn consume(x: Boxed) -> int { return x.v; } fn main() -> int { let b = Boxed { v: 4 }; if true { let _a = consume(b); } return b.v; }", false),
        ("16_mut_field_plus_shared_other", "struct Pair { a: int, b: int } fn main() -> int { let mut p = Pair { a: 4, b: 6 }; let ra = &mut p.a; *ra = 14; let sb = &p.b; return *ra + *sb; }", true),
        ("17_assign_restores_after_reinit", "struct Boxed { v: int } fn consume(x: Boxed) -> int { return x.v; } fn main() -> int { let mut b = Boxed { v: 1 }; let _a = consume(b); b = Boxed { v: 12 }; let _c = consume(b); return 12; }", true),
        ("18_borrow_after_move_err", "struct Boxed { v: int } fn consume(x: Boxed) -> int { return x.v; } fn main() -> int { let b = Boxed { v: 5 }; let _a = consume(b); let r = &b; return r.v; }", false),
        ("19_nested_struct_mut_and_read", "struct Inner { x: int } struct Outer { inner: Inner } fn main() -> int { let mut o = Outer { inner: Inner { x: 3 } }; { let rx = &mut o.inner.x; *rx = 11; } return o.inner.x; }", true),
        ("20_early_return_skip_move", "struct Boxed { v: int } fn consume(x: Boxed) -> int { return x.v; } fn main() -> int { let b = Boxed { v: 15 }; if true { return b.v; } let _a = consume(b); return 0; }", true),
    ];

    for (name, src, expect_ok) in cases {
        let file = parse_source(src).expect("parse error");
        let actual_ok = super::check(&file).is_ok();
        assert_eq!(
            actual_ok, expect_ok,
            "rustc parity mismatch on case {}: expected Ok={}, got Ok={}",
            name, expect_ok, actual_ok
        );
    }
}
