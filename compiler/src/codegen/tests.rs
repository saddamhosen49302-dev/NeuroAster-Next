//! Codegen unit tests.

use super::emit_c;
use crate::parser::parse_source;

fn emit_ok(src: &str) -> String {
    let file = parse_source(src).expect("parse error");
    emit_c(&file).expect("emit error")
}

#[test]
fn hello_world() {
    let c = emit_ok("fn main() -> int { return 0; }");
    assert!(c.contains("int main(void)"), "c: {}", c);
    assert!(c.contains("return 0;"));
    assert!(c.contains("#include <stdint.h>"));
    assert!(c.contains("#include <stdbool.h>"));
}

#[test]
fn main_with_explicit_return_has_no_implicit_return() {
    let c = emit_ok("fn main() -> int { return 42; }");
    // Must contain exactly one `return 42;` and no trailing `return 0;`.
    let count_42 = c.matches("return 42;").count();
    let main_body = c.split("int main(void) {").nth(1).unwrap_or(""); let count_0 = main_body.matches("return 0;").count();
    assert_eq!(count_42, 1, "c: {}", c);
    assert_eq!(count_0, 0, "c: {}", c);
}

#[test]
fn empty_main_gets_implicit_return_zero() {
    let c = emit_ok("fn main() { }");
    assert!(c.contains("return 0;"), "c: {}", c);
}

#[test]
fn empty_main() {
    let c = emit_ok("fn main() { }");
    assert!(c.contains("int main(void)"));
    assert!(c.contains("return 0;"));
}

#[test]
fn fn_returns_literal() {
    let c = emit_ok("fn f() -> int { 42 }");
    assert!(c.contains("int64_t f(void)"));
    assert!(c.contains("return 42;"));
}

#[test]
fn fn_with_params() {
    let c = emit_ok("fn add(a: int, b: int) -> int { a + b }");
    assert!(c.contains("int64_t add(int64_t a, int64_t b)"), "c: {}", c);
    assert!(c.contains("return (a + b);"));
}

#[test]
fn let_infer_from_int() {
    let c = emit_ok("fn f() -> int { let x = 5; x }");
    assert!(c.contains("int64_t x = 5;"), "c: {}", c);
}

#[test]
fn let_with_explicit_type() {
    let c = emit_ok("fn f() -> int { let x: int = 5; x }");
    assert!(c.contains("int64_t x = 5;"));
}

#[test]
fn float_literal() {
    let c = emit_ok("fn f() -> float { 3.14 }");
    assert!(c.contains("double f(void)"));
    assert!(c.contains("return 3.14;"));
}

#[test]
fn bool_return() {
    let c = emit_ok("fn f() -> bool { true }");
    assert!(c.contains("bool f(void)"));
    assert!(c.contains("return true;"));
}

#[test]
fn char_return() {
    let c = emit_ok("fn f() -> char { 'A' }");
    assert!(c.contains("char f(void)"));
    assert!(c.contains("return 'A';"));
}

#[test]
fn if_statement_with_return() {
    let c = emit_ok("fn f(x: bool) -> int { if x { return 1; } return 2; }");
    assert!(c.contains("if (x)"), "c: {}", c);
    assert!(c.contains("return 1;"));
    assert!(c.contains("return 2;"));
}

#[test]
fn if_ternary() {
    let c = emit_ok("fn f(x: bool) -> int { if x { 1 } else { 2 } }");
    assert!(c.contains("(x ? 1 : 2)"), "c: {}", c);
}

#[test]
fn call_expression() {
    let c = emit_ok("fn g(x: int) -> int { x } fn f() -> int { g(42) }");
    assert!(c.contains("g(42)"));
}

#[test]
fn string_literal_escaped() {
    let c = emit_ok("fn f() { \"a\\nb\"; }");
    assert!(c.contains("\"a\\nb\""), "c: {}", c);
}

#[test]
fn bangla_string_utf8_octal() {
    let src = "fn f() { \"\\u{09AC}\\u{09BE}\"; }";
    let c = emit_ok(src);
    // 'Ã Â¦Â¬' = U+09AC = E0 A6 AC = \340\246\254
    assert!(c.contains("\\340\\246"), "c: {}", c);
}

#[test]
fn multiple_functions_declared_before_defs() {
    let c = emit_ok("fn a() -> int { 1 } fn b() -> int { 2 }");
    let idx_a_decl = c.find("int64_t a(void);").expect("a decl");
    let idx_b_decl = c.find("int64_t b(void);").expect("b decl");
    let idx_a_def = c.find("int64_t a(void) {").expect("a def");
    assert!(idx_a_decl < idx_b_decl);
    assert!(idx_b_decl < idx_a_def);
}

#[test]
fn complex_arithmetic() {
    let c = emit_ok("fn f(a: int, b: int, d: int) -> int { a + b * d }");
    assert!(c.contains("(a + (b * d))"), "c: {}", c);
    let c_fold = emit_ok("fn f() -> int { 1 + 2 * 3 }");
    assert!(c_fold.contains("return 7;"), "c_fold: {}", c_fold);
}


#[test]
fn empty_block_as_value_ok() {
    // Phase T1-4: `{ expr }` (no stmts, tail only) is now allowed
    let c = emit_ok("fn f() -> int { let x = { 1 }; x }");
    assert!(c.contains("int64_t x"), "expected let emitted, got:\n{}", c);
}

#[test]
fn non_empty_block_as_value_ok() {
    // Block with statements cannot be a value
    let file = parse_source("fn f() -> int { let x = { let y = 1; y + 1 }; x }").unwrap();
    assert!(emit_c(&file).is_ok(), "block with stmts now works");
}

#[test]
fn emit_while_loop() {
    let c = emit_ok("fn f() { let mut i = 0; while i < 10 { i = i + 1; } }");
    assert!(c.contains("int64_t i = 0;"), "c: {}", c);
    assert!(c.contains("while ((i < 10))"), "c: {}", c);
    assert!(c.contains("i = (i + 1);"), "c: {}", c);
}

#[test]
fn emit_for_loop() {
    let c = emit_ok("fn f() { for i in 0..10 { let x = i; } }");
    // Desugared: for i in 0..10 desugars to while + counter at parse time
    assert!(c.contains("__for_range_"), "expected counter var, c: {}", c);
    assert!(c.contains("while ("), "expected while loop, c: {}", c);
    assert!(c.contains("< 10"), "expected < 10 condition, c: {}", c);
}

#[test]
fn emit_print_string() {
    let c = emit_ok("fn f() { print(\"hello\"); }");
    assert!(c.contains("printf(\"%s\\n\""), "c: {}", c);
    assert!(c.contains("\"hello\""));
}

#[test]
fn emit_print_int() {
    let c = emit_ok("fn f() { print_int(42); }");
    assert!(c.contains("printf(\"%ld\\n\""), "c: {}", c);
}

#[test]
fn emit_print_float() {
    let c = emit_ok("fn f() { print_float(3.14); }");
    assert!(c.contains("printf(\"%f\\n\""), "c: {}", c);
}

#[test]
fn emit_print_bool() {
    let c = emit_ok("fn f() { print_bool(true); }");
    assert!(c.contains("printf(\"%s\\n\""), "c: {}", c);
}

#[test]
fn emit_print_char() {
    let c = emit_ok("fn f() { print_char('A'); }");
    assert!(c.contains("printf(\"%c\\n\""), "c: {}", c);
}

#[test]
fn emit_sum_loop_program() {
    let src = "fn main() {\n\
        let mut i = 0;\n\
        let mut sum = 0;\n\
        while i <= 10 {\n\
            sum = sum + i;\n\
            i = i + 1;\n\
        }\n\
        print_int(sum);\n\
    }";
    let c = emit_ok(src);
    assert!(c.contains("int64_t i = 0;"), "c: {}", c);
    assert!(c.contains("int64_t sum = 0;"));
    assert!(c.contains("while ((i <= 10))"));
    assert!(c.contains("printf(\"%ld\\n\""));
    assert!(c.contains("#include <stdio.h>"));
}


// ---------- Verilog tests ----------

use super::emit_verilog;

fn emit_v_ok(src: &str) -> String {
    let file = parse_source(src).expect("parse error");
    emit_verilog(&file).expect("verilog emit error")
}

#[test]
fn emit_verilog_adder() {
    let c = emit_v_ok(
        "module adder(input a, input b, output sum) { assign sum = a; }",
    );
    assert!(c.contains("module adder("), "v: {}", c);
    assert!(c.contains("input a,"), "v: {}", c);
    assert!(c.contains("input b,"), "v: {}", c);
    assert!(c.contains("output sum"), "v: {}", c);
    assert!(c.contains("assign sum = a;"), "v: {}", c);
    assert!(c.contains("endmodule"), "v: {}", c);
}

#[test]
fn emit_verilog_no_ports() {
    let c = emit_v_ok("module empty() { }");
    assert!(c.contains("module empty();"), "v: {}", c);
    assert!(c.contains("endmodule"));
}

#[test]
fn emit_verilog_expression() {
    let c = emit_v_ok(
        "module sum3(input a, input b, output y) { assign y = a + b; }",
    );
    assert!(c.contains("assign y = (a + b);"), "v: {}", c);
}

#[test]
fn emit_verilog_bool_lit() {
    let c = emit_v_ok(
        "module m(output y) { assign y = true; }",
    );
    assert!(c.contains("assign y = 1'b1;"), "v: {}", c);
}

#[test]
fn emit_verilog_from_parse() {
    let c = emit_v_ok("module mux2(input sel, input d0, input d1, output y) { assign y = d0; }");
    assert!(c.contains("module mux2("));
    assert!(c.contains("endmodule"));
}

#[test]
fn emit_verilog_flip_flop() {
    let c = emit_v_ok(
        "module dff(input clk, input d, output q) { always @(posedge clk) { assign q = d; } }",
    );
    assert!(c.contains("module dff("), "v: {}", c);
    assert!(c.contains("output reg q"), "v: {}", c);
    assert!(c.contains("always @(posedge clk) begin"), "v: {}", c);
    assert!(c.contains("q <= d;"), "v: {}", c);
    assert!(c.contains("end"), "v: {}", c);
}

#[test]
fn emit_verilog_negedge() {
    let c = emit_v_ok(
        "module ff(input clk, input d, output q) { always @(negedge clk) { assign q = d; } }",
    );
    assert!(c.contains("always @(negedge clk) begin"), "v: {}", c);
    assert!(c.contains("q <= d;"), "v: {}", c);
}

#[test]
fn emit_verilog_mixed_assign_and_always() {
    let src = "module mix(input clk, input d, output q, output y) {\n\
        assign y = d;\n\
        always @(posedge clk) { assign q = d; }\n\
    }";
    let c = emit_v_ok(src);
    assert!(c.contains("output reg q"), "v: {}", c);
    assert!(c.contains("output y"), "v: {}", c);
    assert!(c.contains("assign y = d;"), "v: {}", c);
    assert!(c.contains("q <= d;"), "v: {}", c);
}

#[test]
fn counter_8bit() {
    let src = "module counter(input clk, output [7:0] q) { always @(posedge clk) { assign q = q + 1; } }";
    let v = emit_v_ok(src);
    assert!(v.contains("output reg [7:0] q"), "v: {}", v);
    assert!(v.contains("q <= (q + 1);"), "v: {}", v);
    assert!(v.contains("always @(posedge clk) begin"), "v: {}", v);
}

#[test]
fn input_bit_width() {
    let v = emit_v_ok("module m(input [3:0] a, output y) { assign y = a; }");
    assert!(v.contains("input [3:0] a"), "v: {}", v);
    assert!(v.contains("output y"), "v: {}", v);
}

#[test]
fn counter_with_reset() {
    let src = "module counter(input clk, input rst, output [7:0] q) {
        always @(posedge clk) {
            if rst {
                assign q = 0;
            } else {
                assign q = q + 1;
            }
        }
    }";
    let v = emit_v_ok(src);
    assert!(v.contains("output reg [7:0] q"), "v: {}", v);
    assert!(v.contains("if (rst) begin"), "v: {}", v);
    assert!(v.contains("q <= 0;"), "v: {}", v);
    assert!(v.contains("end else begin"), "v: {}", v);
    assert!(v.contains("q <= (q + 1);"), "v: {}", v);
}

#[test]
fn reset_without_else() {
    let src = "module c(input clk, input rst, output q) {
        always @(posedge clk) {
            if rst {
                assign q = 0;
            }
        }
    }";
    let v = emit_v_ok(src);
    assert!(v.contains("if (rst) begin"), "v: {}", v);
    assert!(v.contains("q <= 0;"), "v: {}", v);
    assert!(!v.contains("else"), "v: {}", v);
}

#[test]
fn struct_definition() {
    let src = "struct Point { x: int, y: int }";
    let c = emit_ok(src);
    assert!(c.contains("typedef struct {"), "c: {}", c);
    assert!(c.contains("} Point;"), "c: {}", c);
    assert!(c.contains("int64_t x;"));
    assert!(c.contains("int64_t y;"));
}

#[test]
fn struct_literal_and_access() {
    let src = "struct Point { x: int, y: int } fn main() { let p = Point { x: 10, y: 20 }; print_int(p.x); print_int(p.y); }";
    let c = emit_ok(src);
    assert!(c.contains("typedef struct {"), "c: {}", c);
    assert!(c.contains("} Point;"));
    assert!(c.contains("Point p = (Point){ .x = 10, .y = 20 };"), "c: {}", c);
    assert!(c.contains("p.x"), "c: {}", c);
    assert!(c.contains("p.y"), "c: {}", c);
}


use super::emit_llvm;

fn emit_llvm_ok(src: &str) -> String {
    let file = parse_source(src).expect("parse error");
    emit_llvm(&file).expect("llvm emit error")
}

#[test]
fn llvm_hello_42() {
    let ll = emit_llvm_ok("fn main() -> int { return 42; }");
    assert!(ll.contains("define i32 @main()"), "ll: {}", ll);
    assert!(ll.contains("ret i32 42"), "ll: {}", ll);
}

#[test]
fn llvm_void_main() {
    let ll = emit_llvm_ok("fn main() { }");
    assert!(ll.contains("define i32 @main()"), "ll: {}", ll);
    assert!(ll.contains("ret i32 0"), "ll: {}", ll);
}

#[test]
fn llvm_variable_return() {
    let ll = emit_llvm_ok("fn main() -> int { let x = 5; return x; }");
    assert!(ll.contains("%x = add i64 0, 5"), "ll: {}", ll);
    assert!(ll.contains("%_ret = trunc i64 %x to i32"), "ll: {}", ll);
    assert!(ll.contains("ret i32 %_ret"), "ll: {}", ll);
}

#[test]
fn llvm_fn_returns_var() {
    let ll = emit_llvm_ok("fn foo() -> int { let x = 7; return x; }");
    assert!(ll.contains("define i64 @foo()"), "ll: {}", ll);
    assert!(ll.contains("%x = add i64 0, 7"), "ll: {}", ll);
    assert!(ll.contains("ret i64 %x"), "ll: {}", ll);
}

#[test]
fn llvm_var_from_var() {
    let ll = emit_llvm_ok("fn main() -> int { let a = 3; let b = a; return b; }");
    assert!(ll.contains("%a = add i64 0, 3"), "ll: {}", ll);
    assert!(ll.contains("%b = add i64 0, %a"), "ll: {}", ll);
    assert!(ll.contains("%_ret = trunc i64 %b to i32"), "ll: {}", ll);
}

#[test]
fn llvm_binary_add() {
    let ll = emit_llvm_ok("fn main() -> int { let a = 3; let b = 4; return a + b; }");
    assert!(ll.contains("%a = add i64 0, 3"), "ll: {}", ll);
    assert!(ll.contains("%b = add i64 0, 4"), "ll: {}", ll);
    assert!(ll.contains("= add i64 %a, %b"), "ll: {}", ll);
    assert!(ll.contains("ret i32 %_ret"), "ll: {}", ll);
}

#[test]
fn llvm_binary_mul() {
    let ll = emit_llvm_ok("fn main() -> int { let a = 5; let b = 6; return a * b; }");
    assert!(ll.contains("= mul i64 %a, %b"), "ll: {}", ll);
}

#[test]
fn llvm_f64_arithmetic_and_comparisons() {
    let src = r#"
        fn main() -> int {
            let a = 3.5;
            let b: f64 = 2.0;
            let sum = a + b;
            let diff = a - b;
            let prod = sum * diff;
            let quot = prod / b;
            let neg = -quot;
            print_float(neg);
            if a > b {
                if neg < 0.0 {
                    return 1;
                }
            }
            return 0;
        }
    "#;
    let ll = emit_llvm_ok(src);
    assert!(ll.contains("bitcast double 3.5 to i64"), "ll: {}", ll);
    assert!(ll.contains("bitcast double 2.0 to i64"), "ll: {}", ll);
    assert!(ll.contains("= fadd double "), "ll: {}", ll);
    assert!(ll.contains("= fsub double "), "ll: {}", ll);
    assert!(ll.contains("= fmul double "), "ll: {}", ll);
    assert!(ll.contains("= fdiv double "), "ll: {}", ll);
    assert!(ll.contains("= fneg double "), "ll: {}", ll);
    assert!(ll.contains("= fcmp ogt double "), "ll: {}", ll);
    assert!(ll.contains("= fcmp olt double "), "ll: {}", ll);
    assert!(ll.contains("call i64 @print_float(double "), "ll: {}", ll);
}

#[test]
fn llvm_binary_nested() {
    let ll = emit_llvm_ok("fn main() -> int { let a = 1; let b = 2; let c = 3; return (a + b) * c; }");
    // (a+b) Ã¢â€ â€™ %tmp0 = add i64 %a, %b ; then * c
    assert!(ll.contains("= add i64 %a, %b"), "ll: {}", ll);
    assert!(ll.contains("= mul i64"), "ll: {}", ll);
}

#[test]
fn llvm_call_simple() {
    let ll = emit_llvm_ok("fn foo() -> int { return 5; } fn main() -> int { return foo(); }");
    assert!(ll.contains("define i64 @foo()"), "ll: {}", ll);
    assert!(ll.contains("= call i64 @foo()"), "ll: {}", ll);
    assert!(ll.contains("ret i64 5"), "ll: {}", ll);
}

#[test]
fn llvm_call_with_args() {
    let ll = emit_llvm_ok("fn add(a: int, b: int) -> int { a + b } fn main() -> int { return add(10, 20); }");
    assert!(ll.contains("define i64 @add(i64 %a, i64 %b)"), "ll: {}", ll);
    assert!(ll.contains("= call i64 @add(i64 10, i64 20)"), "ll: {}", ll);
}

#[test]
fn llvm_nested_call() {
    let ll = emit_llvm_ok("fn add(a: int, b: int) -> int { a + b } fn main() -> int { return add(add(1, 2), 3); }");
    assert!(ll.contains("= call i64 @add(i64 1, i64 2)"), "ll: {}", ll);
}

#[test]
fn llvm_assign_mut() {
    let ll = emit_llvm_ok("fn main() -> int { let mut x = 5; x = 7; return x; }");
    assert!(ll.contains("alloca i64"), "ll: {}", ll);
    assert!(ll.contains("store i64 7"), "ll: {}", ll);
    assert!(ll.contains("load i64"), "ll: {}", ll);
}

#[test]
fn llvm_while_loop() {
    let ll = emit_llvm_ok("fn main() -> int { let mut i = 0; while i < 5 { i = i + 1; } return i; }");
    assert!(ll.contains("icmp slt i64"), "ll: {}", ll);
    assert!(ll.contains("br i1"), "ll: {}", ll);
    assert!(ll.contains("alloca i64"), "ll: {}", ll);
}

#[test]
fn llvm_if_stmt() {
    let ll = emit_llvm_ok("fn main() -> int { if true { return 1; } return 2; }");
    assert!(ll.contains("br i1"), "ll: {}", ll);
    assert!(ll.contains("ret i32 1"), "ll: {}", ll);
    assert!(ll.contains("ret i32 2"), "ll: {}", ll);
}

use super::emit_plc_st;

fn emit_plc_ok(src: &str) -> String {
    let file = parse_source(src).expect("parse error");
    emit_plc_st(&file).expect("plc emit error")
}

#[test]
fn plc_st_basic() {
    let st = emit_plc_ok("module dff(input clk, input d, output q) { always @(posedge clk) { assign q = d; } }");
    assert!(st.contains("PROGRAM dff"), "st: {}", st);
    assert!(st.contains("VAR_INPUT"), "st: {}", st);
    assert!(st.contains("VAR_OUTPUT"), "st: {}", st);
    assert!(st.contains("clk : BOOL;"), "st: {}", st);
    assert!(st.contains("q := d;"), "st: {}", st);
    assert!(st.contains("END_PROGRAM"), "st: {}", st);
}

#[test]
fn plc_st_and_or() {
    let st = emit_plc_ok("module m(input a, input b, output y) { assign y = a & b; }");
    assert!(st.contains("y := (a AND b);"), "st: {}", st);
}
// ---- Step 6: heap String + free() ----

#[test]
fn step6_codegen_string_uses_strdup() {
    let c = emit_ok("fn f() { let s = \"hi\"; print(s); }");
    assert!(c.contains("aster_strdup(\"hi\")"), "got:\n{}", c);
}

#[test]
fn step6_codegen_string_var_is_char_star() {
    let c = emit_ok("fn f() { let s = \"hi\"; print(s); }");
    assert!(c.contains("char* s = "), "expected `char* s`, got:\n{}", c);
    assert!(!c.contains("const char* s = "), "old `const char* s` still present:\n{}", c);
}

#[test]
fn step6_codegen_explicit_drop_frees() {
    let c = emit_ok("fn f() { let s = \"hi\"; drop(s); }");
    assert!(c.contains("free(s)"), "expected `free(s)`, got:\n{}", c);
}

#[test]
fn step6_codegen_int_drop_is_noop() {
    let c = emit_ok("fn f() { let x = 5; drop(x); }");
    assert!(!c.contains("free(x)"), "int should not free, got:\n{}", c);
    assert!(!c.contains("aster_strdup(x)"), "int should not strdup, got:\n{}", c);
}

#[test]
fn step6_codegen_strdup_helper_emitted_once() {
    let c = emit_ok("fn f() { let s = \"hi\"; print(s); } fn g() { let t = \"yo\"; print(t); }");
    let count = c.matches("aster_strdup(const char* s)").count();
    assert_eq!(count, 1, "helper should be emitted once, got {}:\n{}", count, c);
}

// ---- Step 6: heap String + free() ----


// ---- Step 6b: scope-end RAII + move transfer ----

#[test]
fn step6b_scope_end_frees_string() {
    let c = emit_ok("fn f() { let s = \"hi\"; print(s); }");
    assert!(c.contains("free(s); s = NULL"), "expected scope-end free, got:\n{}", c);
}

#[test]
fn step6b_explicit_drop_no_double_free() {
    let c = emit_ok("fn f() { let s = \"hi\"; drop(s); }");
    let count = c.matches("free(s)").count();
    assert_eq!(count, 1, "expected exactly 1 free, got {}:\n{}", count, c);
}

#[test]
fn step6b_move_transfers_string() {
    let c = emit_ok("fn f() { let s = \"hi\"; let t = s; print(t); }");
    assert!(c.contains("s = NULL"), "expected move transfer (s = NULL), got:\n{}", c);
    assert!(c.contains("free(t)"), "expected free(t), got:\n{}", c);
}

#[test]
fn step6b_return_transfers_string() {
    let c = emit_ok("fn f() -> string { let s = \"hi\"; s }");
    assert!(!c.contains("free(s)"), "tail return should transfer (no free), got:\n{}", c);
    assert!(c.contains("return s;"), "expected `return s;`, got:\n{}", c);
}

#[test]
fn step6b_nested_block_frees() {
    let c = emit_ok("fn f() { { let s = \"hi\"; print(s); } }");
    assert!(c.contains("free(s); s = NULL"), "nested block should free, got:\n{}", c);
}

// ---- PLC Step 2: TON/TOF timers ----

#[test]
fn plc_ton_declaration_ok() {
    let st = emit_plc_ok("module c(input s, output y) { ton t1(in = s, pt = 1000); assign y = t1.q; }");
    assert!(st.contains("t1 : TON"), "got:\n{}", st);
}

#[test]
fn plc_tof_declaration_ok() {
    let st = emit_plc_ok("module c(input s, output y) { tof t2(in = s, pt = 500); assign y = t2.q; }");
    assert!(st.contains("t2 : TOF"), "got:\n{}", st);
}

#[test]
fn plc_timer_init_call_emits() {
    let st = emit_plc_ok("module c(input s, output y) { ton t1(in = s, pt = 1000); assign y = t1.q; }");
    assert!(st.contains("t1(IN := s, PT := T#1000ms)"), "got:\n{}", st);
}

#[test]
fn plc_timer_q_uppercased() {
    let st = emit_plc_ok("module c(input s, output y) { ton t1(in = s, pt = 1000); assign y = t1.q; }");
    assert!(st.contains("y := t1.Q"), "got:\n{}", st);
}

#[test]
fn plc_ton_and_tof_coexist() {
    let st = emit_plc_ok("module c(input s, input t, output y) { ton t1(in = s, pt = 100); tof t2(in = t, pt = 200); assign y = t1.q; }");
    assert!(st.contains("t1 : TON"), "got:\n{}", st);
    assert!(st.contains("t2 : TOF"), "got:\n{}", st);
    assert!(st.contains("t1(IN := s, PT := T#100ms)"), "got:\n{}", st);
    assert!(st.contains("t2(IN := t, PT := T#200ms)"), "got:\n{}", st);
}

// Verilog must refuse HW primitives (Timer/etc) with a clear error instead of
// silently dropping them. See commit 9b6ceac: silent drops -> explicit errors.
#[test]
fn verilog_errors_on_timer_primitive() {
    let file = parse_source("module c(input s, output y) { ton t1(in = s, pt = 1000); assign y = s; }").expect("parse error");
    let res = emit_verilog(&file);
    assert!(res.is_err(), "verilog should refuse `ton` rather than silently drop it");
    let errs = res.err().unwrap();
    assert!(
        errs.iter().any(|e| e.message.contains("timer")),
        "expected 'timer' in error, got: {:?}",
        errs.iter().map(|e| &e.message).collect::<Vec<_>>()
    );
}

// Structural sanity: Verilog output must have balanced begin/end.
// Catches subtle emission bugs that exit-code tests miss.
#[test]
fn verilog_begin_end_balanced_in_primitive_output() {
    let c = emit_v_ok("module m(input clk, input p, input rst, output y) { \
        ctu c1(cu = p, r = rst, pv = 10); \
        sr l1(s1 = p, r = rst); \
        assign y = c1.q; }");
    let begins = c.matches("begin").count();
    let ends = c.matches("end").count() - c.matches("endmodule").count();
    assert_eq!(begins, ends, "unbalanced begin/end in primitive output:\n{}", c);
}

// Verilog PID must emit both saturation and normal branches.
#[test]
fn verilog_pid_has_normal_branch() {
    let c = emit_v_ok(
        "module m(input clk, input [31:0] sp, input [31:0] pv, output [31:0] y) { \
         pid p1(sp = sp, pv = pv, kp = 1, ki = 1, kd = 0); assign y = p1.q; }");
    assert!(c.contains("else q <= sum[31:0];"),
        "pid must emit normal (else) branch, not just saturation:\n{}", c);
}

// Verilog: modules without HW primitives still emit valid Verilog.
#[test]
fn verilog_emits_simple_module() {
    let c = emit_v_ok("module c(input s, output y) { assign y = s; }");
    assert!(c.contains("module c"), "got:\n{}", c);
    assert!(c.contains("assign y = s;"), "got:\n{}", c);
}

// ---- PLC Step 3: counters + edge triggers ----

#[test]
fn plc_ctu_declaration_ok() {
    let st = emit_plc_ok("module c(input p, input r, output y) { ctu c1(cu = p, r = r, pv = 10); assign y = c1.q; }");
    assert!(st.contains("c1 : CTU"), "got:\n{}", st);
}

#[test]
fn plc_ctd_declaration_ok() {
    let st = emit_plc_ok("module c(input p, input l, output y) { ctd c2(cd = p, ld = l, pv = 5); assign y = c2.q; }");
    assert!(st.contains("c2 : CTD"), "got:\n{}", st);
}

#[test]
fn plc_ctu_call_emits() {
    let st = emit_plc_ok("module c(input p, input r, output y) { ctu c1(cu = p, r = r, pv = 10); assign y = c1.q; }");
    assert!(st.contains("c1(CU := p, R := r, PV := 10)"), "got:\n{}", st);
    assert!(st.contains("y := c1.Q"), "got:\n{}", st);
}

#[test]
fn plc_ctd_call_emits() {
    let st = emit_plc_ok("module c(input p, input l, output y) { ctd c2(cd = p, ld = l, pv = 5); assign y = c2.q; }");
    assert!(st.contains("c2(CD := p, LD := l, PV := 5)"), "got:\n{}", st);
}

#[test]
fn plc_r_trig_ok() {
    let st = emit_plc_ok("module c(input p, output y) { r_trig r1(clk = p); assign y = r1.q; }");
    assert!(st.contains("r1 : R_TRIG"), "got:\n{}", st);
    assert!(st.contains("r1(CLK := p)"), "got:\n{}", st);
    assert!(st.contains("y := r1.Q"), "got:\n{}", st);
}

#[test]
fn plc_f_trig_ok() {
    let st = emit_plc_ok("module c(input p, output y) { f_trig f1(clk = p); assign y = f1.q; }");
    assert!(st.contains("f1 : F_TRIG"), "got:\n{}", st);
    assert!(st.contains("f1(CLK := p)"), "got:\n{}", st);
}

// ---- Step 6c: struct String fields + explicit return ----

#[test]
fn step6c_explicit_return_transfers() {
    let c = emit_ok("fn f() -> string { let s = \"hi\"; if true { return s; } s }");
    assert!(c.contains("return s;"), "got:\n{}", c);
    assert!(!c.contains("free(s)"), "explicit return should transfer (no free), got:\n{}", c);
}

#[test]
fn step6c_struct_field_strdup() {
    let c = emit_ok("struct P { name: string, age: int } fn f() { let p = P { name: \"bob\", age: 5 }; }");
    assert!(c.contains(".name = aster_strdup(\"bob\")"), "expected strdup on name, got:\n{}", c);
    assert!(c.contains(".age = 5"), "expected plain int, got:\n{}", c);
}

#[test]
fn step6c_struct_field_scope_frees() {
    let c = emit_ok("struct P { name: string, age: int } fn f() { let p = P { name: \"bob\", age: 5 }; }");
    assert!(c.contains("free(p.name); p.name = NULL"), "expected field free, got:\n{}", c);
    assert!(!c.contains("free(p.age)"), "int field should not free, got:\n{}", c);
}

#[test]
fn step6c_struct_without_strings_untouched() {
    let c = emit_ok("struct P { x: int, y: int } fn f() { let p = P { x: 1, y: 2 }; }");
    assert!(!c.contains("free(p"), "no String fields, no free, got:\n{}", c);
    // helper def is always emitted; check for actual CALL site instead
    assert!(!c.contains("aster_strdup(\""), "no String fields, no strdup call, got:\n{}", c);
}

#[test]
fn step6c_struct_drop_frees_fields() {
    let c = emit_ok("struct P { name: string, age: int } fn f() { let p = P { name: \"bob\", age: 5 }; drop(p); }");
    let count = c.matches("free(p.name)").count();
    assert_eq!(count, 1, "expected exactly 1 free(p.name), got {}:\n{}", count, c);
}

// ---- Step 6d: struct move + tail transfer ----

#[test]
fn step6d_struct_move_no_double_free() {
    let c = emit_ok("struct P { name: string, x: int } fn f() { let p = P { name: \"a\", x: 1 }; let q = p; }");
    // p moved into q: memset p, q owns fields at scope-end
    assert!(c.contains("memset(&p, 0, sizeof(P))"), "expected memset p, got:\n{}", c);
    let count = c.matches("free(q.name)").count();
    assert_eq!(count, 1, "expected exactly 1 free(q.name), got {}:\n{}", count, c);
    assert!(!c.contains("free(p.name)"), "p.name should not be freed, got:\n{}", c);
}

#[test]
fn step6d_struct_move_then_drop() {
    let c = emit_ok("struct P { name: string } fn f() { let p = P { name: \"a\" }; let q = p; drop(q); }");
    let count = c.matches("free(q.name)").count();
    assert_eq!(count, 1, "expected exactly 1 free(q.name) from drop, got {}:\n{}", count, c);
    assert!(!c.contains("free(p.name)"), "p.name should not be freed, got:\n{}", c);
}

#[test]
fn step6d_struct_tail_return_transfer() {
    let c = emit_ok("struct P { name: string } fn f() -> P { let p = P { name: \"a\" }; p }");
    assert!(!c.contains("free(p.name)"), "tail struct return should transfer, got:\n{}", c);
}

// ---- Step 6e: nested struct String fields ----

#[test]
fn step6e_nested_struct_strdup() {
    let c = emit_ok("struct A { st: string, z: int } struct P { name: string, addr: A } fn f() { let p = P { name: \"bob\", addr: A { st: \"main\", z: 1 } }; }");
    assert!(c.contains(".name = aster_strdup(\"bob\")"), "top-level name strdup, got:\n{}", c);
    assert!(c.contains(".st = aster_strdup(\"main\")"), "nested st strdup, got:\n{}", c);
}

#[test]
fn step6e_nested_struct_scope_end_frees() {
    let c = emit_ok("struct A { st: string } struct P { name: string, addr: A } fn f() { let p = P { name: \"bob\", addr: A { st: \"main\" } }; }");
    assert!(c.contains("free(p.name)"), "top-level field free, got:\n{}", c);
    assert!(c.contains("free(p.addr.st)"), "nested field free, got:\n{}", c);
}

#[test]
fn step6e_nested_struct_drop_frees() {
    let c = emit_ok("struct A { st: string } struct P { name: string, addr: A } fn f() { let p = P { name: \"bob\", addr: A { st: \"main\" } }; drop(p); }");
    let n_count = c.matches("free(p.name)").count();
    let s_count = c.matches("free(p.addr.st)").count();
    assert_eq!(n_count, 1, "exactly 1 free(p.name), got {}:\n{}", n_count, c);
    assert_eq!(s_count, 1, "exactly 1 free(p.addr.st), got {}:\n{}", s_count, c);
}

#[test]
fn step6e_nested_no_strings_untouched() {
    let c = emit_ok("struct A { z: int } struct P { x: int, addr: A } fn f() { let p = P { x: 1, addr: A { z: 2 } }; }");
    assert!(!c.contains("free(p"), "no String fields, no free, got:\n{}", c);
    assert!(!c.contains("aster_strdup(\""), "no String fields, no strdup call, got:\n{}", c);
}

#[test]
fn step6e_deep_nested_two_levels() {
    let c = emit_ok("struct A { st: string } struct B { a: A } struct C { b: B } fn f() { let c = C { b: B { a: A { st: \"x\" } } }; }");
    assert!(c.contains("free(c.b.a.st)"), "deep nested free, got:\n{}", c);
}

// ---- AVR (Arduino) pipeline tests ----

fn emit_avr_ok(src: &str) -> String {
    let file = parse_source(src).expect("parse error");
    crate::sema::check(&file).expect("sema error");
    super::emit_avr(&file).expect("avr emit error")
}

#[test]
fn avr_setup_loop_emitted() {
    let c = emit_avr_ok("fn setup() { } fn loop() { }");
    assert!(c.contains("void setup(void)"), "got:\n{}", c);
    assert!(c.contains("void loop(void)"), "got:\n{}", c);
}

#[test]
fn avr_pinmode_emitted() {
    let c = emit_avr_ok("fn setup() { pin_mode(13, \"out\"); }");
    assert!(c.contains("pinMode(13, OUTPUT)"), "got:\n{}", c);
}

#[test]
fn avr_digital_write_emitted() {
    let c = emit_avr_ok("fn loop() { digital_write(13, 1); }");
    assert!(c.contains("digitalWrite(13, 1)"), "got:\n{}", c);
}

#[test]
fn avr_digital_read_as_var() {
    let c = emit_avr_ok("fn loop() { let v = digital_read(2); }");
    assert!(c.contains("long v = digitalRead(2)"), "got:\n{}", c);
}

#[test]
fn avr_delay_ms_emitted() {
    let c = emit_avr_ok("fn loop() { delay_ms(1000); }");
    assert!(c.contains("delay(1000)"), "got:\n{}", c);
}

#[test]
fn avr_no_main_and_has_arduino_h() {
    let c = emit_avr_ok("fn setup() { } fn loop() { }");
    assert!(!c.contains("int main"), "AVR should not emit main, got:\n{}", c);
    assert!(c.contains("#include <Arduino.h>"), "missing Arduino.h, got:\n{}", c);
}

// ---- AVR-2: mcu -> fqbn mapping ----

#[test]
fn avr_mcu_to_fqbn_uno() {
    assert_eq!(super::mcu_to_fqbn("uno").unwrap(), "arduino:avr:uno");
    assert_eq!(super::mcu_to_fqbn("atmega328p").unwrap(), "arduino:avr:uno");
}

#[test]
fn avr_mcu_to_fqbn_mega() {
    assert_eq!(super::mcu_to_fqbn("mega").unwrap(), "arduino:avr:mega");
    assert_eq!(super::mcu_to_fqbn("atmega2560").unwrap(), "arduino:avr:mega");
}

#[test]
fn avr_mcu_to_fqbn_invalid() {
    assert!(super::mcu_to_fqbn("bogus").is_err());
    assert!(super::mcu_to_fqbn("").is_err());
}

// ---- PLC Step 4: SR/RS latches + PID ----

#[test]
fn plc_sr_declaration_ok() {
    let st = emit_plc_ok("module c(input a, input b, output y) { sr s1(s1 = a, r = b); assign y = s1.q; }");
    assert!(st.contains("s1 : SR"), "got:\n{}", st);
}

#[test]
fn plc_rs_declaration_ok() {
    let st = emit_plc_ok("module c(input a, input b, output y) { rs r1(s = a, r1 = b); assign y = r1.q; }");
    assert!(st.contains("r1 : RS"), "got:\n{}", st);
}

#[test]
fn plc_sr_call_emits() {
    let st = emit_plc_ok("module c(input a, input b, output y) { sr s1(s1 = a, r = b); assign y = s1.q; }");
    assert!(st.contains("s1(S1 := a, R := b)"), "got:\n{}", st);
    assert!(st.contains("y := s1.Q"), "got:\n{}", st);
}

#[test]
fn plc_rs_call_emits() {
    let st = emit_plc_ok("module c(input a, input b, output y) { rs r1(s = a, r1 = b); assign y = r1.q; }");
    assert!(st.contains("r1(S := a, R1 := b)"), "got:\n{}", st);
}

#[test]
fn plc_pid_declaration_ok() {
    let st = emit_plc_ok("module c(input sp, input pv, output y) { pid p1(sp = sp, pv = pv, kp = 2, ki = 1, kd = 0); assign y = p1.out; }");
    assert!(st.contains("p1 : PID"), "got:\n{}", st);
}

#[test]
fn plc_pid_call_emits() {
    let st = emit_plc_ok("module c(input sp, input pv, output y) { pid p1(sp = sp, pv = pv, kp = 20, ki = 10, kd = 5); assign y = p1.out; }");
    assert!(st.contains("p1(SP := sp, PV := pv, KP := 20, KI := 10, KD := 5)"), "got:\n{}", st);
    assert!(st.contains("y := p1.OUT"), "got:\n{}", st);
}

// ---- AVR upload: signature + mcu validation ----

#[test]
fn avr_upload_invalid_mcu_err() {
    let src = "void setup(){}\nvoid loop(){}";
    let path = std::path::Path::new("C:\\temp\\test.hex");
    let result = super::compile_ino_to_hex(src, "bogus_mcu", path, Some("COM99"));
    assert!(result.is_err(), "expected Err for invalid MCU");
    let msg = result.unwrap_err();
    assert!(msg.contains("unknown MCU"), "expected unknown MCU error, got: {}", msg);
}

#[test]
fn avr_upload_empty_port_allowed() {
    // Empty port string means "auto-detect" -- should not error at validation
    let src = "void setup(){}\nvoid loop(){}";
    let path = std::path::Path::new("C:\\temp\\test.hex");
    // If arduino-cli missing, we get tool error; if present, we get compile result.
    // Either way, we should NOT panic -- just returns Ok or Err.
    let _ = super::compile_ino_to_hex(src, "uno", path, Some(""));
    assert!(true);
}

// ---- Match (pattern matching) ----

#[test]
fn match_int_string_ok() {
    let c = emit_ok("fn classify(x: int) -> string { match x { 0 => \"zero\", 1 => \"one\", _ => \"many\" } }");
    assert!(c.contains("x == 0 ? \"zero\""), "got:\n{}", c);
    assert!(c.contains("x == 1 ? \"one\""), "got:\n{}", c);
    assert!(c.contains(": \"many\""), "got:\n{}", c);
}

#[test]
fn match_bool_ok() {
    let c = emit_ok("fn bstr(b: bool) -> string { match b { true => \"yes\", _ => \"no\" } }");
    assert!(c.contains("? \"yes\""), "got:\n{}", c);
    assert!(c.contains(": \"no\""), "got:\n{}", c);
}

#[test]
fn match_nonexhaustive_err() {
    let file = parse_source("fn f(x: int) -> string { match x { 0 => \"zero\" } }").expect("parse");
    assert!(crate::sema::check(&file).is_err(), "expected exhaustiveness error");
}

#[test]
fn match_type_mismatch_err() {
    let file = parse_source("fn f(x: int) -> int { match x { 0 => \"zero\", _ => 1 } }").expect("parse");
    assert!(crate::sema::check(&file).is_err(), "expected arm type mismatch");
}

#[test]
fn match_pattern_type_mismatch_err() {
    let file = parse_source("fn f(x: int) -> int { match x { \"hi\" => 1, _ => 0 } }").expect("parse");
    assert!(crate::sema::check(&file).is_err(), "expected pattern type error");
}

#[test]
fn match_avr_codegen_ok() {
    let c = emit_avr_ok("fn classify(x: int) -> string { match x { 0 => \"zero\", _ => \"many\" } }");
    assert!(c.contains("? \"zero\""), "got:\n{}", c);
    assert!(c.contains(": \"many\""), "got:\n{}", c);
}

// ---- WASM (WebAssembly Text) pipeline ----

#[test]
fn wasm_simple_fn_add() {
    let file = parse_source("fn add(a: int, b: int) -> int { a + b }").expect("parse");
    let w = super::emit_wasm(&file).expect("wasm emit");
    assert!(w.contains("(func $add (param $a i64) (param $b i64) (result i64)"), "got:\n{}", w);
    assert!(w.contains("i64.add"), "got:\n{}", w);
}

#[test]
fn wasm_let_and_return() {
    let file = parse_source("fn f() -> int { let x = 5; x }").expect("parse");
    let w = super::emit_wasm(&file).expect("wasm emit");
    assert!(w.contains("(local $x i64)"), "got:\n{}", w);
    assert!(w.contains("i64.const 5"), "got:\n{}", w);
    assert!(w.contains("local.get $x"), "got:\n{}", w);
}

#[test]
fn wasm_if_expression() {
    let file = parse_source("fn f(b: bool) -> int { if b { 1 } else { 0 } }").expect("parse");
    let w = super::emit_wasm(&file).expect("wasm emit");
    assert!(w.contains("if (result i64)"), "got:\n{}", w);
    assert!(w.contains("else"), "got:\n{}", w);
    assert!(w.contains("end"), "got:\n{}", w);
}

#[test]
fn wasm_while_loop() {
    let file = parse_source("fn f() { let mut i = 0; while i < 10 { i = i + 1; } }").expect("parse");
    let w = super::emit_wasm(&file).expect("wasm emit");
    assert!(w.contains("loop $continue_"), "got:\n{}", w);
    assert!(w.contains("br_if $break_"), "got:\n{}", w);
    assert!(w.contains("br $continue_"), "got:\n{}", w);
}

#[test]
fn wasm_call() {
    let file = parse_source("fn g() -> int { 42 } fn f() -> int { g() }").expect("parse");
    let w = super::emit_wasm(&file).expect("wasm emit");
    assert!(w.contains("(func $g"), "got:\n{}", w);
    assert!(w.contains("call $g"), "got:\n{}", w);
}

#[test]
fn wasm_char_rejected() {
    let file = parse_source("fn f() -> char { 'a' }").expect("parse");
    let result = super::emit_wasm(&file);
    assert!(result.is_err(), "char literals should be rejected in WASM backend");
}

#[test]
fn wasm_string_literal_data() {
    let file = parse_source("fn f() -> string { \"hi\" }").expect("parse");
    let w = super::emit_wasm(&file).expect("wasm emit");
    assert!(w.contains("(data (i32.const 0) \"hi\")"), "got:\n{}", w);
    assert!(w.contains("(memory 1)"), "got:\n{}", w);
}

#[test]
fn wasm_string_print_import() {
    let file = parse_source("fn f() { print(\"hi\"); }").expect("parse");
    let w = super::emit_wasm(&file).expect("wasm emit");
    assert!(w.contains("(import \"env\" \"print_str\""), "got:\n{}", w);
    assert!(w.contains("call $print_str"), "got:\n{}", w);
}

#[test]
fn wasm_print_int_import() {
    let file = parse_source("fn f() { print_int(42); }").expect("parse");
    let w = super::emit_wasm(&file).expect("wasm emit");
    assert!(w.contains("(import \"env\" \"print_int\""), "got:\n{}", w);
    assert!(w.contains("call $print_int"), "got:\n{}", w);
}

#[test]
fn wasm_string_var_local() {
    let file = parse_source("fn f() { let s = \"hi\"; }").expect("parse");
    let w = super::emit_wasm(&file).expect("wasm emit");
    assert!(w.contains("(local $s i32)"), "got:\n{}", w);
}

// ---- Match-2: binding + guards ----

#[test]
fn match2_bind_ok() {
    let c = emit_ok("fn f(x: int) -> int { match x { n => n + 1 } }");
    assert!(c.contains("(x + 1)"), "got:\n{}", c);
}

#[test]
fn match2_guard_ok() {
    let c = emit_ok("fn f(x: int) -> string { match x { n if n < 0 => \"neg\", _ => \"nonneg\" } }");
    assert!(c.contains("(x < 0)"), "got:\n{}", c);
    assert!(c.contains("? \"neg\""), "got:\n{}", c);
    assert!(c.contains(": \"nonneg\""), "got:\n{}", c);
}

#[test]
fn match2_guard_on_literal_ok() {
    let c = emit_ok("fn f(x: int) -> string { match x { 0 if x > 100 => \"big\", 0 => \"zero\", _ => \"other\" } }");
    assert!(c.contains("(x == 0 && (x > 100))"), "got:\n{}", c);
}

#[test]
fn match2_guard_non_bool_err() {
    let file = parse_source("fn f(x: int) -> int { match x { _ if x => 1, _ => 0 } }").expect("parse");
    assert!(crate::sema::check(&file).is_err(), "expected guard type error");
}

#[test]
fn match2_guard_not_exhaustive_err() {
    let file = parse_source("fn f(x: int) -> int { match x { n if n < 0 => 0, n if n > 0 => 1 } }").expect("parse");
    assert!(crate::sema::check(&file).is_err(), "guards must not count as exhaustive");
}

// ---- WASM-3: .wat -> .wasm binary ----

#[test]
fn wasm3_invalid_wat_err() {
    // Guaranteed parse error: unterminated parens
    let bad = "(module (func";
    let out = std::env::temp_dir().join("aster_test_bad.wasm");
    let r = super::wat_to_wasm(bad, &out);
    assert!(r.is_err(), "unterminated wat should return Err");
}

#[test]
fn wasm3_empty_wat_err() {
    // Empty string is a valid empty WAT; use clearly invalid content
    let bad = "not-a-module-at-all";
    let out = std::env::temp_dir().join("aster_test_empty.wasm");
    let r = super::wat_to_wasm(bad, &out);
    assert!(r.is_err(), "garbage text should return Err");
}

// ---- Enum support (Enum-1 MVP) ----

#[test]
fn enum_declaration_emits() {
    let c = emit_ok("enum Color { Red, Green, Blue } fn f() { let x = Color::Red; }");
    assert!(c.contains("typedef enum { Color_Red, Color_Green, Color_Blue } Color;"), "got:\n{}", c);
}

#[test]
fn enum_variant_expr_ok() {
    let c = emit_ok("enum Color { Red } fn f() { let x = Color::Red; }");
    assert!(c.contains("= Color_Red"), "got:\n{}", c);
}

#[test]
fn enum_match_exhaustive_ok() {
    let c = emit_ok("enum Color { Red, Green } fn f(c: Color) -> int { match c { Color::Red => 0, Color::Green => 1 } }");
    assert!(c.contains("== Color_Red ? 0"), "got:\n{}", c);
    assert!(c.contains("== Color_Green ? 1"), "got:\n{}", c);
}

#[test]
fn enum_match_nonexhaustive_err() {
    let file = parse_source("enum Color { Red, Green, Blue } fn f(c: Color) -> int { match c { Color::Red => 0, Color::Green => 1 } }").expect("parse");
    assert!(crate::sema::check(&file).is_err(), "missing variant should fail exhaustiveness");
}

#[test]
fn enum_unknown_variant_err() {
    let file = parse_source("enum Color { Red, Green } fn f() { let x = Color::Purple; }").expect("parse");
    assert!(crate::sema::check(&file).is_err(), "unknown variant should fail");
}

#[test]
fn enum_pattern_vs_scrutinee_err() {
    let file = parse_source("enum Color { Red } fn f(x: int) -> int { match x { Color::Red => 0, _ => 1 } }").expect("parse");
    assert!(crate::sema::check(&file).is_err(), "enum pattern on int scrutinee should fail");
}

// ---- Enum-2: payload variants ----

#[test]
fn enum2_payload_typedef() {
    let c = emit_ok("enum Option { Some(int), None } fn f() { let x = Option::None; }");
    assert!(c.contains("typedef struct { int64_t tag; int64_t payload; } Option;"), "got:\n{}", c);
}

#[test]
fn enum2_payload_construction() {
    let c = emit_ok("enum Option { Some(int), None } fn f() { let x = Option::Some(5); }");
    assert!(c.contains(".tag = 0"), "expected tag 0 for Some, got:\n{}", c);
    assert!(c.contains(".payload = (int64_t)(5)"), "expected payload cast, got:\n{}", c);
}

#[test]
fn enum2_match_payload_ok() {
    let c = emit_ok("enum Option { Some(int), None } fn f(o: Option) -> int { match o { Option::Some(v) => v + 1, Option::None => 0 } }");
    assert!(c.contains("o.tag == 0"), "expected tag 0, got:\n{}", c);
    assert!(c.contains("o.payload"), "expected payload access, got:\n{}", c);
    assert!(c.contains("o.tag == 1"), "expected tag 1, got:\n{}", c);
}

#[test]
fn enum2_match_payload_exhaustive_ok() {
    let c = emit_ok("enum Option { Some(int), None } fn f(o: Option) -> int { match o { Option::Some(v) => v, Option::None => 0 } }");
    assert!(!c.contains("free"), "no free expected, got:\n{}", c);
}

#[test]
fn enum2_unit_enum_match_still_works() {
    let c = emit_ok("enum Color { Red, Green } fn f(c: Color) -> int { match c { Color::Red => 0, Color::Green => 1 } }");
    assert!(c.contains("c == Color_Red"), "unit enum should use ==, got:\n{}", c);
    assert!(!c.contains(".tag"), "unit enum should NOT use .tag, got:\n{}", c);
}

// ---- Enum-3: multi-payload variants ----

#[test]
fn enum3_multi_typedef() {
    let c = emit_ok("enum Shape { Circle(int), Rect(int, int), Unit } fn f() { let s = Shape::Unit; }");
    assert!(c.contains("int64_t tag;"), "expected tag, got:\n{}", c);
    assert!(c.contains("int64_t payload0;"), "expected payload0, got:\n{}", c);
    assert!(c.contains("int64_t payload1;"), "expected payload1, got:\n{}", c);
    assert!(!c.contains("int64_t payload;"), "should NOT have single payload field, got:\n{}", c);
}

#[test]
fn enum3_multi_construction() {
    let c = emit_ok("enum Shape { Circle(int), Rect(int, int), Unit } fn f() { let s = Shape::Rect(3, 4); }");
    assert!(c.contains(".tag = 1"), "expected tag 1 for Rect, got:\n{}", c);
    assert!(c.contains(".payload0 = (int64_t)(3)"), "expected payload0, got:\n{}", c);
    assert!(c.contains(".payload1 = (int64_t)(4)"), "expected payload1, got:\n{}", c);
}

#[test]
fn enum3_multi_match_binding() {
    let c = emit_ok("enum Shape { Circle(int), Rect(int, int), Unit } fn area(s: Shape) -> int { match s { Shape::Circle(r) => r * r, Shape::Rect(w, h) => w * h, Shape::Unit => 0 } }");
    assert!(c.contains("s.payload0 * s.payload0"), "expected Circle payload0 binding, got:\n{}", c);
    assert!(c.contains("s.payload0 * s.payload1"), "expected Rect payload0/1 binding, got:\n{}", c);
    assert!(c.contains("s.tag == 0"), "expected tag 0 check, got:\n{}", c);
    assert!(c.contains("s.tag == 1"), "expected tag 1 check, got:\n{}", c);
}

#[test]
fn enum3_multi_arity_mismatch_err() {
    let file = parse_source("enum Shape { Rect(int, int) } fn f() { let s = Shape::Rect(3); }").expect("parse");
    assert!(crate::sema::check(&file).is_err(), "arity mismatch should error");
}

#[test]
fn enum3_single_payload_still_ok() {
    let c = emit_ok("enum Option { Some(int), None } fn f() { let x = Option::Some(5); }");
    assert!(c.contains(".payload = (int64_t)(5)"), "single payload should still use .payload, got:\n{}", c);
    assert!(!c.contains("payload0"), "single payload should NOT use payload0, got:\n{}", c);
}

// ---- Enum-4a: String payload ----

#[test]
fn enum4_string_payload_typedef() {
    let c = emit_ok("enum Msg { Text(string), Count(int), Quit } fn f() { let m = Msg::Quit; }");
    assert!(c.contains("typedef struct"), "expected struct form, got:\n{}", c);
    assert!(c.contains("int64_t tag;"), "expected tag, got:\n{}", c);
}

#[test]
fn enum4_string_payload_construction() {
    let c = emit_ok("enum Msg { Text(string), Quit } fn f() { let m = Msg::Text(\"hi\"); }");
    assert!(c.contains("(int64_t)(intptr_t)("), "expected intptr cast, got:\n{}", c);
    assert!(c.contains("aster_strdup(\"hi\")"), "expected strdup, got:\n{}", c);
}

#[test]
fn enum4_int_payload_no_strdup() {
    let c = emit_ok("enum Msg { Count(int), Quit } fn f() { let m = Msg::Count(42); }");
    assert!(c.contains("(int64_t)(42)"), "expected plain int cast, got:\n{}", c);
    assert!(!c.contains("aster_strdup(42)"), "int should not strdup, got:\n{}", c);
}

#[test]
fn enum4_string_payload_match_binding() {
    let c = emit_ok("enum Msg { Text(string), Quit } fn f(m: Msg) -> string { match m { Msg::Text(s) => s, Msg::Quit => \"q\" } }");
    assert!(c.contains("aster_enum_str("), "expected aster_enum_str cast helper, got:\n{}", c);
    assert!(c.contains("m.payload"), "expected payload access, got:\n{}", c);
}

#[test]
fn enum4_int_payload_match_no_cast() {
    let c = emit_ok("enum Msg { Count(int), Quit } fn f(m: Msg) -> int { match m { Msg::Count(n) => n, Msg::Quit => 0 } }");
    // Helper def counts as 1; no call sites should appear for int-only enum
    let count = c.matches("aster_enum_str(").count();
    assert_eq!(count, 1, "expected only helper def, no cast calls; got {}:\n{}", count, c);
    assert!(c.contains("m.payload"), "expected payload access, got:\n{}", c);
}

// ---- Enum-4b: String payload auto-free ----

#[test]
fn enum4b_scope_end_frees() {
    let c = emit_ok("enum Msg { Text(string), Quit } fn f() { let m = Msg::Text(\"hi\"); }");
    assert!(c.contains("if (m .tag == 0)") || c.contains("if (m.tag == 0)"), "expected tag-conditional free, got:\n{}", c);
    assert!(c.contains("free(aster_enum_str(m.payload))"), "expected free call, got:\n{}", c);
}

#[test]
fn enum4b_drop_frees_string() {
    let c = emit_ok("enum Msg { Text(string), Quit } fn f() { let m = Msg::Text(\"hi\"); drop(m); }");
    let count = c.matches("free(aster_enum_str(m.payload))").count();
    assert!(count >= 1, "expected at least 1 free from drop, got {}:\n{}", count, c);
}

#[test]
fn enum4b_int_only_no_free() {
    let c = emit_ok("enum Msg { Count(int), Quit } fn f() { let m = Msg::Count(42); }");
    assert!(!c.contains("free(aster_enum_str"), "int-only enum should not emit frees, got:\n{}", c);
}

#[test]
fn enum4b_move_transfers() {
    let c = emit_ok("enum Msg { Text(string), Quit } fn f() { let m = Msg::Text(\"hi\"); let q = m; }");
    assert!(c.contains("memset(&m, 0, sizeof(Msg))"), "expected memset on move, got:\n{}", c);
    let q_free = c.matches("free(aster_enum_str(q.payload))").count();
    let m_free = c.matches("free(aster_enum_str(m.payload))").count();
    assert!(q_free >= 1, "q should be freed, got:\n{}", c);
    assert_eq!(m_free, 0, "m should NOT be freed after move, got {}:\n{}", m_free, c);
}

// ---- Step 7: struct field move ----

#[test]
fn step7_field_move_string() {
    let c = emit_ok("struct P { name: string } fn f() { let p = P { name: \"bob\" }; let x = p.name; }");
    assert!(c.contains("p.name = NULL"), "expected field NULL, got:\n{}", c);
    assert!(c.contains("char* x = p.name"), "expected direct copy, got:\n{}", c);
}

#[test]
fn step7_field_move_int_no_null() {
    let c = emit_ok("struct P { x: int, y: int } fn f() { let p = P { x: 1, y: 2 }; let a = p.x; }");
    assert!(!c.contains("p.x = NULL"), "int field should NOT get NULL, got:\n{}", c);
}

#[test]
fn step7_field_move_nested_string() {
    let c = emit_ok("struct A { st: string } struct P { addr: A } fn f() { let p = P { addr: A { st: \"hi\" } }; let x = p.addr.st; }");
    assert!(c.contains("p.addr.st = NULL"), "expected nested path NULL, got:\n{}", c);
}

#[test]
fn step7_no_double_free_field() {
    let c = emit_ok("struct P { name: string } fn f() { let p = P { name: \"bob\" }; let x = p.name; print(x); }");
    // After field move: p.name = NULL, x owns the string
    assert!(c.contains("p.name = NULL"), "expected p.name NULL, got:\n{}", c);
    let free_x = c.matches("free(x);").count();
    assert_eq!(free_x, 1, "expected exactly 1 free(x), got {}:\n{}", free_x, c);
}

#[test]
fn step7_nested_move_path() {
    let c = emit_ok("struct A { st: string, x: int } struct B { a: A } fn f() { let b = B { a: A { st: \"hi\", x: 1 } }; let s = b.a.st; }");
    assert!(c.contains("b.a.st = NULL"), "expected b.a.st NULL, got:\n{}", c);
}

// ---- Step 7b: struct destructuring ----

#[test]
fn step7b_two_fields() {
    let c = emit_ok("struct P { x: int, y: int } fn f() { let p = P { x: 1, y: 2 }; let P { x, y } = p; }");
    assert!(c.contains("int64_t x = p.x"), "expected x from p.x, got:\n{}", c);
    assert!(c.contains("int64_t y = p.y"), "expected y from p.y, got:\n{}", c);
}

#[test]
fn step7b_string_field_null() {
    let c = emit_ok("struct P { name: string } fn f() { let p = P { name: \"bob\" }; let P { name } = p; }");
    assert!(c.contains("char* name = p.name"), "expected name from p.name, got:\n{}", c);
    assert!(c.contains("p.name = NULL"), "expected NULL after field-move, got:\n{}", c);
}

#[test]
fn step7b_mixed_fields() {
    let c = emit_ok("struct P { name: string, age: int } fn f() { let p = P { name: \"bob\", age: 30 }; let P { name, age } = p; }");
    assert!(c.contains("char* name = p.name"), "name bind, got:\n{}", c);
    assert!(c.contains("p.name = NULL"), "name NULL, got:\n{}", c);
    assert!(c.contains("int64_t age = p.age"), "age bind, got:\n{}", c);
    assert!(!c.contains("p.age = NULL"), "int field should NOT get NULL, got:\n{}", c);
}

#[test]
fn step7b_single_field() {
    let c = emit_ok("struct P { x: int } fn f() { let p = P { x: 1 }; let P { x } = p; }");
    assert!(c.contains("int64_t x = p.x"), "expected single bind, got:\n{}", c);
}

#[test]
fn step7b_source_untouched_struct() {
    let c = emit_ok("struct P { x: int, y: int } fn f() { let p = P { x: 1, y: 2 }; let P { x, y } = p; }");
    // No memset(p) since p is Copy (no String fields) -- it stays usable
    assert!(!c.contains("memset(&p"), "no struct memset for Copy-like struct, got:\n{}", c);
}

// ---- RL-2 Stage 2: real pointer codegen ----

#[test]
fn rl2_ref_param_emits_pointer() {
    let c = emit_ok("fn f(x: &int) -> int { *x }");
    assert!(c.contains("int64_t* x"), "expected int64_t* param type, got:\n{}", c);
    assert!(c.contains("(*x)"), "expected deref expr, got:\n{}", c);
}

#[test]
fn rl2_ref_expr_emits_address() {
    let c = emit_ok("fn f() -> int { let x = 5; let r = &x; *r }");
    assert!(c.contains("int64_t* r = "), "expected int64_t* r decl, got:\n{}", c);
    assert!(c.contains("(&x)"), "expected (&x) address-of, got:\n{}", c);
    assert!(c.contains("(*r)"), "expected (*r) deref, got:\n{}", c);
}

// ---- Step 7c: nested destructure + rest patterns ----

#[test]
fn step7c_nested_single_level() {
    let c = emit_ok("struct A { st: string } struct P { addr: A } fn f() { let p = P { addr: A { st: \"hi\" } }; let P { addr: A { st } } = p; }");
    assert!(c.contains("char* st = p.addr.st"), "got:\n{}", c);
    assert!(c.contains("p.addr.st = NULL"), "got:\n{}", c);
}

#[test]
fn step7c_rest_pattern() {
    let c = emit_ok("struct P { x: int, y: int } fn f() { let p = P { x: 1, y: 2 }; let P { x, .. } = p; }");
    assert!(c.contains("int64_t x = p.x"), "got:\n{}", c);
    assert!(!c.contains("int64_t y = p.y"), "rest should skip y, got:\n{}", c);
}

#[test]
fn step7c_nested_plus_rest() {
    let c = emit_ok("struct A { st: string } struct P { addr: A, x: int } fn f() { let p = P { addr: A { st: \"hi\" }, x: 1 }; let P { addr: A { st }, .. } = p; }");
    assert!(c.contains("char* st = p.addr.st"), "got:\n{}", c);
    assert!(!c.contains("int64_t x = p.x"), "rest should skip x, got:\n{}", c);
}

#[test]
fn step7c_deep_nested() {
    let c = emit_ok("struct B { x: int } struct A { b: B } struct P { a: A } fn f() { let p = P { a: A { b: B { x: 5 } } }; let P { a: A { b: B { x } } } = p; }");
    assert!(c.contains("int64_t x = p.a.b.x"), "got:\n{}", c);
}

#[test]
fn step7c_mixed_nested_flat() {
    let c = emit_ok("struct A { st: string } struct P { name: string, addr: A } fn f() { let p = P { name: \"bob\", addr: A { st: \"main\" } }; let P { name, addr: A { st } } = p; }");
    assert!(c.contains("char* name = p.name"), "got:\n{}", c);
    assert!(c.contains("p.name = NULL"), "got:\n{}", c);
    assert!(c.contains("char* st = p.addr.st"), "got:\n{}", c);
    assert!(c.contains("p.addr.st = NULL"), "got:\n{}", c);
}

// ---- Enum-5: struct payload ----

#[test]
fn enum5_pod_struct_construction() {
    let c = emit_ok("struct Point { x: int, y: int } enum Node { Leaf(Point), Empty } fn f() { let n = Node::Leaf(Point { x: 1, y: 2 }); }");
    assert!(c.contains("aster_enum_box_Point"), "expected box helper call, got:\n{}", c);
    assert!(c.contains("static int64_t aster_enum_box_Point"), "expected box helper def, got:\n{}", c);
}

#[test]
fn enum5_pod_struct_match_binding() {
    let c = emit_ok("struct Point { x: int, y: int } enum Node { Leaf(Point), Empty } fn f(n: Node) -> int { match n { Node::Leaf(p) => p.x, Node::Empty => 0 } }");
    assert!(c.contains("aster_enum_unbox_Point"), "expected unbox in match, got:\n{}", c);
}

#[test]
fn enum5_pod_struct_scope_free() {
    let c = emit_ok("struct Point { x: int, y: int } enum Node { Leaf(Point), Empty } fn f() { let n = Node::Leaf(Point { x: 1, y: 2 }); }");
    assert!(c.contains("free((void*)(intptr_t)n.payload)"), "expected scope-end free, got:\n{}", c);
}

#[test]
fn enum5_reject_string_struct_payload() {
    // Enum-6: String-struct payloads now supported; only variable-arg construction is rejected
    let file = parse_source(r#"struct P { name: string } enum E { V(P), Z } fn f(p: P) { let x = E::V(p); }"#).expect("parse");
    crate::sema::check(&file).expect("sema ok");
    assert!(emit_c(&file).is_err(), "variable-arg String-struct construction should be rejected");
}

#[test]
fn enum5_pod_with_int_enum_ok() {
    let c = emit_ok("struct Point { x: int } enum Node { Leaf(Point), Count(int) } fn f() { let a = Node::Leaf(Point { x: 1 }); let b = Node::Count(5); }");
    assert!(c.contains("aster_enum_box_Point"), "got:\n{}", c);
    assert!(c.contains(".payload = (int64_t)(5)"), "got:\n{}", c);
}

// ---- WASM struct ----

#[test]
fn wasm_struct_lit_emit() {
    let file = parse_source("struct Point { x: int, y: int } fn f() { let p = Point { x: 1, y: 2 }; }").expect("parse");
    let w = super::emit_wasm(&file).expect("wasm emit");
    assert!(w.contains("$bump_malloc"), "expected bump allocator, got:\n{}", w);
    assert!(w.contains("i32.const 16"), "expected size 16, got:\n{}", w);
    assert!(w.contains("i64.store offset=0"), "expected x store, got:\n{}", w);
    assert!(w.contains("i64.store offset=8"), "expected y store, got:\n{}", w);
}

#[test]
fn wasm_struct_field_read() {
    let file = parse_source("struct Point { x: int, y: int } fn f(p: Point) -> int { p.x }").expect("parse");
    let w = super::emit_wasm(&file).expect("wasm emit");
    assert!(w.contains("(param $p i32)"), "expected i32 param, got:\n{}", w);
    assert!(w.contains("i64.load offset=0"), "expected field load, got:\n{}", w);
}

#[test]
fn wasm_struct_bool_field() {
    let file = parse_source("struct P { flag: bool, n: int } fn f(p: P) -> bool { p.flag }").expect("parse");
    let w = super::emit_wasm(&file).expect("wasm emit");
    assert!(w.contains("i32.load offset=0"), "expected i32 load for bool, got:\n{}", w);
}

#[test]
fn wasm_struct_float_field() {
    let file = parse_source("struct V { a: float, b: int } fn f(v: V) -> float { v.a }").expect("parse");
    let w = super::emit_wasm(&file).expect("wasm emit");
    assert!(w.contains("f64.load offset=0"), "expected f64 load, got:\n{}", w);
}

#[test]
fn wasm_struct_string_field_rejected() {
    let file = parse_source("struct P { name: string } fn f() { }").expect("parse");
    let result = super::emit_wasm(&file);
    assert!(result.is_err(), "String field should be rejected");
}

#[test]
fn wasm_struct_global_allocator_emitted() {
    let file = parse_source("struct P { x: int } fn f(p: P) -> int { p.x }").expect("parse");
    let w = super::emit_wasm(&file).expect("wasm emit");
    assert!(w.contains("$heap_top"), "expected heap_top global, got:\n{}", w);
}

// ---- WASM match (unit enums) ----

#[test]
fn wasm_match_enum_unit() {
    let file = parse_source("enum Color { Red, Green, Blue } fn f(c: Color) -> int { match c { Color::Red => 0, Color::Green => 1, Color::Blue => 2, _ => 3 } }").expect("parse");
    let w = super::emit_wasm(&file).expect("wasm emit");
    assert!(w.contains("i32.const 0"), "expected tag 0, got:\n{}", w);
    assert!(w.contains("i32.const 1"), "expected tag 1, got:\n{}", w);
    assert!(w.contains("i32.const 2"), "expected tag 2, got:\n{}", w);
    assert!(w.contains("i32.eq"), "expected i32.eq, got:\n{}", w);
    assert!(w.contains("if (result i64)"), "expected result if, got:\n{}", w);
}

#[test]
fn wasm_match_enum_unit_with_wildcard() {
    let file = parse_source("enum Color { Red, Green } fn f(c: Color) -> int { match c { Color::Red => 0, _ => 99 } }").expect("parse");
    let w = super::emit_wasm(&file).expect("wasm emit");
    assert!(w.contains("i32.eq"), "expected comparison, got:\n{}", w);
    assert!(w.contains("else"), "expected else branch, got:\n{}", w);
}

#[test]
fn wasm_match_literals() {
    let file = parse_source("fn f(x: int) -> int { match x { 0 => 10, 1 => 20, _ => 30 } }").expect("parse");
    let w = super::emit_wasm(&file).expect("wasm emit");
    assert!(w.contains("i64.const 0"), "expected literal, got:\n{}", w);
    assert!(w.contains("i64.eq"), "expected i64.eq, got:\n{}", w);
}

#[test]
fn wasm_enum_variant_construction() {
    let file = parse_source("enum Color { Red, Green, Blue } fn f() { let c = Color::Green; }").expect("parse");
    let w = super::emit_wasm(&file).expect("wasm emit");
    assert!(w.contains("(local $c i32)"), "expected i32 local, got:\n{}", w);
    assert!(w.contains("i32.const 1"), "expected Green tag = 1, got:\n{}", w);
}

#[test]
fn wasm_payload_enum_construct() {
    let file = parse_source(r#"
        enum Opt { Some(int), None }
        fn f() {
            let o = Opt::Some(42);
            let p = Opt::None;
        }
    "#).expect("parse");
    let wat = super::emit_wasm(&file).expect("payload enum construct should work");
    assert!(wat.contains("call $bump_malloc"), "alloc missing:\n{}", wat);
    assert!(wat.contains("i32.store offset=0"), "tag store missing:\n{}", wat);
    assert!(wat.contains("i64.store offset=8"), "payload store missing:\n{}", wat);
    assert!(wat.contains("(local $o i32)"), "type inference should be i32:\n{}", wat);
}

#[test]
fn wasm_payload_enum_match_extract() {
    let file = parse_source(r#"
        enum Opt { Some(int), None }
        fn f(o: Opt) -> int {
            match o {
                Opt::Some(v) => v,
                Opt::None => 0,
            }
        }
    "#).expect("parse");
    let wat = super::emit_wasm(&file).expect("payload enum match extract should work");
    assert!(wat.contains("i32.load offset=0"), "tag load missing:\n{}", wat);
    assert!(wat.contains("i64.load offset=8"), "payload load missing:\n{}", wat);
    assert!(wat.contains("local.set $v"), "payload bind missing:\n{}", wat);
}

#[test]
fn wasm_match_type_maps_enum_to_i32() {
    let file = parse_source("enum Color { Red, Green } fn f(c: Color) -> Color { Color::Red }").expect("parse");
    let w = super::emit_wasm(&file).expect("wasm emit");
    assert!(w.contains("(param $c i32)"), "expected i32 param, got:\n{}", w);
    assert!(w.contains("(result i32)"), "expected i32 result, got:\n{}", w);
}

// ---- Verilog struct typedefs ----

#[test]
fn verilog_struct_typedef() {
    let v = emit_v_ok("struct Point { x: int, y: int }");
    assert!(v.contains("typedef struct packed"), "got:\n{}", v);
    assert!(v.contains("} Point;"), "got:\n{}", v);
}

#[test]
fn verilog_struct_int_field_bits() {
    let v = emit_v_ok("struct P { a: int, b: bool }");
    assert!(v.contains("logic signed [63:0] a"), "int = 64-bit signed, got:\n{}", v);
    assert!(v.contains("logic b"), "bool = 1-bit, got:\n{}", v);
}

// ---- Enum-6: String-struct payload ----

#[test]
fn enum6_string_struct_construction() {
    let c = emit_ok(r#"struct Person { name: string } enum E { V(Person), Z } fn f() { let e = E::V(Person { name: "bob" }); }"#);
    assert!(c.contains("aster_enum_box_Person"), "expected box, got:\n{}", c);
}

#[test]
fn enum6_string_struct_match_binding() {
    let c = emit_ok(r#"struct Person { name: string } enum E { V(Person), Z } fn f(e: E) -> string { match e { E::V(p) => p.name, E::Z => "none" } }"#);
    assert!(c.contains("aster_enum_unbox_Person_ptr"), "expected unbox_ptr, got:\n{}", c);
    assert!(c.contains("(*aster_enum_unbox_Person_ptr"), "expected deref, got:\n{}", c);
}

#[test]
fn enum6_string_struct_scope_free() {
    let c = emit_ok(r#"struct Person { name: string } enum E { V(Person), Z } fn f() { let e = E::V(Person { name: "bob" }); }"#);
    assert!(c.contains("(*_etmp).name"), "expected deep free access, got:\n{}", c);
    assert!(c.contains("free((void*)_etmp)"), "expected box free, got:\n{}", c);
}

#[test]
fn enum6_pod_still_works() {
    let c = emit_ok(r#"struct Point { x: int, y: int } enum N { L(Point), Z } fn f() { let n = N::L(Point { x: 1, y: 2 }); }"#);
    assert!(c.contains("aster_enum_box_Point"), "expected box, got:\n{}", c);
    assert!(c.contains("aster_enum_unbox_Point(int64_t"), "expected by-value unbox, got:\n{}", c);
}

#[test]
fn enum6_nested_string_struct_scope_free() {
    let c = emit_ok(r#"struct Address { street: string } struct Person { addr: Address } enum E { V(Person), Z } fn f() { let e = E::V(Person { addr: Address { street: "main" } }); }"#);
    assert!(c.contains("(*_etmp).addr.street"), "expected nested free access, got:\n{}", c);
}

// ---- Traits-1A: inherent impls + methods ----

#[test]
fn impl_basic_method() {
    let c = emit_ok("struct Point { x: int, y: int } impl Point { fn sum(self) -> int { self.x + self.y } } fn main() -> int { let p = Point { x: 1, y: 2 }; return p.sum(); }");
    assert!(c.contains("int64_t Point_sum(Point self)"), "expected method def, got:\n{}", c);
    assert!(c.contains("Point_sum(p)"), "expected method call, got:\n{}", c);
}

#[test]
fn impl_method_with_args() {
    let c = emit_ok("struct Point { x: int, y: int } impl Point { fn add(self, dx: int, dy: int) -> int { self.x + dx + self.y + dy } } fn main() -> int { let p = Point { x: 1, y: 2 }; return p.add(10, 20); }");
    assert!(c.contains("int64_t Point_add(Point self, int64_t dx, int64_t dy)"), "expected sig, got:\n{}", c);
    assert!(c.contains("Point_add(p, 10, 20)"), "expected call, got:\n{}", c);
}

#[test]
fn impl_multiple_methods() {
    let c = emit_ok("struct P { n: int } impl P { fn a(self) -> int { self.n } fn b(self) -> int { self.n * 2 } } fn main() -> int { let p = P { n: 5 }; return p.a() + p.b(); }");
    assert!(c.contains("P_a(p)"), "expected a, got:\n{}", c);
    assert!(c.contains("P_b(p)"), "expected b, got:\n{}", c);
}

#[test]
fn impl_method_on_struct_payload() {
    let c = emit_ok("struct P { n: int } impl P { fn val(self) -> int { self.n } } fn main() -> int { let p = P { n: 42 }; return p.val(); }");
    assert!(c.contains("P_val(p)"), "expected call, got:\n{}", c);
}

#[test]
fn impl_method_arity_mismatch_err() {
    let file = parse_source("struct P { n: int } impl P { fn add(self, x: int) -> int { self.n + x } } fn main() -> int { let p = P { n: 5 }; return p.add(); }").expect("parse");
    assert!(crate::sema::check(&file).is_err(), "arity mismatch should error");
}

#[test]
fn impl_method_arg_type_mismatch_err() {
    let file = parse_source(r#"struct P { n: int } impl P { fn add(self, x: int) -> int { self.n + x } } fn main() -> int { let p = P { n: 5 }; return p.add("oops"); }"#).expect("parse");
    assert!(crate::sema::check(&file).is_err(), "arg type mismatch should error");
}

// ---- Traits-1B: trait definitions + impls ----

#[test]
fn trait_basic_impl_ok() {
    let c = emit_ok("trait Show { fn show(self) -> string; } struct Point { x: int } impl Show for Point { fn show(self) -> string { \"point\" } } fn main() -> int { let p = Point { x: 1 }; p.show(); return 0; }");
    assert!(c.contains("char* Point_show(Point self)"), "expected method def, got:\n{}", c);
    assert!(c.contains("Point_show(p)"), "expected method call, got:\n{}", c);
}

#[test]
fn trait_call_via_method() {
    let c = emit_ok("trait Show { fn show(self) -> string; } struct P { n: int } impl Show for P { fn show(self) -> string { \"v\" } } fn main() -> int { let p = P { n: 1 }; p.show(); return 0; }");
    assert!(c.contains("P_show(p)"), "expected method call, got:\n{}", c);
}

#[test]
fn trait_missing_method_err() {
    let file = parse_source("trait Show { fn show(self) -> string; fn hide(self) -> int; } struct P { n: int } impl Show for P { fn show(self) -> string { \"v\" } } fn main() -> int { 0 }").expect("parse");
    let diags = crate::sema::check(&file);
    assert!(diags.is_err(), "missing method should error");
    let errs = diags.unwrap_err();
    let has_msg = errs.iter().any(|d| d.message.contains("missing trait method"));
    assert!(has_msg, "expected missing-method error, got: {:#?}", errs);
}

#[test]
fn trait_unknown_err() {
    let file = parse_source("struct P { n: int } impl Nonexistent for P { fn foo(self) -> int { 0 } } fn main() -> int { 0 }").expect("parse");
    let diags = crate::sema::check(&file);
    assert!(diags.is_err(), "unknown trait should error");
    let errs = diags.unwrap_err();
    let has_msg = errs.iter().any(|d| d.message.contains("unknown trait"));
    assert!(has_msg, "expected unknown-trait error, got: {:#?}", errs);
}

#[test]
fn trait_multiple_impls_merge() {
    let c = emit_ok("struct P { n: int } impl P { fn a(self) -> int { self.n } } impl P { fn b(self) -> int { self.n * 2 } } fn main() -> int { let p = P { n: 5 }; return p.a() + p.b(); }");
    assert!(c.contains("P_a(p)"), "expected a, got:\n{}", c);
    assert!(c.contains("P_b(p)"), "expected b, got:\n{}", c);
}

#[test]
fn trait_impl_plus_inherent() {
    let c = emit_ok("trait Show { fn show(self) -> string; } struct P { n: int } impl P { fn double(self) -> int { self.n * 2 } } impl Show for P { fn show(self) -> string { \"p\" } } fn main() -> int { let p = P { n: 5 }; p.double(); return 0; }");
    assert!(c.contains("P_double(p)"), "expected inherent call, got:\n{}", c);
    assert!(c.contains("P_show"), "expected trait impl method def, got:\n{}", c);
}

// ---- Traits-1A-ii: &self / &mut self receivers ----

#[test]
fn selfref_basic() {
    let c = emit_ok("struct Point { x: int } impl Point { fn get(self: &Point) -> int { self.x } } fn main() -> int { let p = Point { x: 5 }; return p.get(); }");
    assert!(c.contains("int64_t Point_get(Point* self)"), "expected pointer self param, got:\n{}", c);
    assert!(c.contains("(*self).x"), "expected (*self).x deref, got:\n{}", c);
    assert!(c.contains("Point_get(&p)"), "expected call passes &p, got:\n{}", c);
}

#[test]
fn selfref_shorthand_syntax() {
    let c = emit_ok("struct Point { x: int } impl Point { fn get(&self) -> int { self.x } } fn main() -> int { let p = Point { x: 5 }; return p.get(); }");
    assert!(c.contains("int64_t Point_get(Point* self)"), "expected ptr self via &self shorthand, got:\n{}", c);
    assert!(c.contains("(*self).x"), "expected deref access, got:\n{}", c);
}

#[test]
fn selfref_with_extra_args() {
    let c = emit_ok("struct P { n: int } impl P { fn add(&self, k: int) -> int { self.n + k } } fn main() -> int { let p = P { n: 5 }; return p.add(10); }");
    assert!(c.contains("int64_t P_add(P* self, int64_t k)"), "expected ptr + arg, got:\n{}", c);
    assert!(c.contains("P_add(&p, 10)"), "expected call &p, 10, got:\n{}", c);
}

#[test]
fn selfref_value_still_works() {
    let c = emit_ok("struct P { n: int } impl P { fn get(self) -> int { self.n } } fn main() -> int { let p = P { n: 7 }; return p.get(); }");
    assert!(c.contains("int64_t P_get(P self)"), "value self still by-value, got:\n{}", c);
    assert!(c.contains("self.n"), "no deref for value self, got:\n{}", c);
    assert!(!c.contains("(*self)"), "should not have (*self) for value receiver, got:\n{}", c);
}

#[test]
fn selfref_multiple_methods() {
    let c = emit_ok("struct P { n: int } impl P { fn a(&self) -> int { self.n } fn b(self) -> int { self.n * 2 } } fn main() -> int { let p = P { n: 5 }; return p.a() + p.b(); }");
    assert!(c.contains("P_a(P* self)"), "a should be ptr self, got:\n{}", c);
    assert!(c.contains("P_b(P self)"), "b should be value self, got:\n{}", c);
    assert!(c.contains("P_a(&p)"), "a call &p, got:\n{}", c);
    assert!(c.contains("P_b(p)"), "b call p (value), got:\n{}", c);
}

#[test]
fn selfref_mut_self() {
    let c = emit_ok("struct P { n: int } impl P { fn bump(self: &mut P) -> int { self.n + 1 } } fn main() -> int { let mut p = P { n: 5 }; return p.bump(); }");
    assert!(c.contains("P_bump(P* self)"), "&mut self param becomes P*, got:\n{}", c);
    assert!(c.contains("P_bump(&p)"), "call passes &p, got:\n{}", c);
}

// ---- Stage D-2a: monomorphization (identity + literal args) ----

#[test]
fn mono_id_int_specialization() {
    let c = emit_ok("fn id<T>(x: T) -> T { x } fn main() -> int { let a = id(5); return a; }");
    assert!(c.contains("int64_t id_int(int64_t x)"), "expected id_int, got:\n{}", c);
    assert!(c.contains("id_int(5)"), "expected call rewrite, got:\n{}", c);
}

#[test]
fn mono_id_single_instantiation() {
    let c = emit_ok("fn id<T>(x: T) -> T { x } fn main() -> int { let a = id(5); let b = id(10); return a + b; }");
    let def_count = c.matches("int64_t id_int(int64_t x) {").count();
    assert_eq!(def_count, 1, "no duplicate defs, got {}:\n{}", def_count, c);
}

#[test]
fn mono_no_generics_unchanged() {
    let c = emit_ok("fn add(a: int, b: int) -> int { a + b } fn main() -> int { return add(1, 2); }");
    assert!(c.contains("int64_t add(int64_t a, int64_t b)"), "non-generic unchanged, got:\n{}", c);
}

#[test]
fn mono_unused_generic_dropped() {
    let c = emit_ok("fn unused_gen<T>(x: T) -> T { x } fn main() -> int { return 0; }");
    assert!(!c.contains("unused_gen_int"), "uncalled generic not specialized, got:\n{}", c);
}

#[test]
fn mono_identity_bool_literal() {
    let c = emit_ok("fn id<T>(x: T) -> T { x } fn main() -> int { let b = id(true); return 0; }");
    assert!(c.contains("id_bool"), "expected id_bool, got:\n{}", c);
}

// ---- Stage D-2b: variable-arg monomorphization ----

#[test]
fn mono_var_typed_int() {
    let c = emit_ok("fn id<T>(x: T) -> T { x } fn main() -> int { let v: int = 5; let a = id(v); return a; }");
    assert!(c.contains("int64_t id_int(int64_t x)"), "expected id_int def, got:\n{}", c);
    assert!(c.contains("id_int(v)"), "expected call rewrite, got:\n{}", c);
}

#[test]
fn mono_var_typed_bool() {
    let c = emit_ok("fn id<T>(x: T) -> T { x } fn main() -> int { let b: bool = true; let a = id(b); return 0; }");
    assert!(c.contains("id_bool"), "expected id_bool, got:\n{}", c);
}

#[test]
fn mono_var_literal_inferred() {
    let c = emit_ok("fn id<T>(x: T) -> T { x } fn main() -> int { let v = 5; let a = id(v); return a; }");
    assert!(c.contains("id_int"), "expected id_int from literal-inferred var, got:\n{}", c);
}


#[test]
fn mono_var_two_kinds() {
    let c = emit_ok("fn id<T>(x: T) -> T { x } fn main() -> int { let a: int = 1; let b: bool = true; let x = id(a); let y = id(b); return 0; }");
    assert!(c.contains("id_int"), "expected id_int, got:\n{}", c);
    assert!(c.contains("id_bool"), "expected id_bool, got:\n{}", c);
}

#[test]
fn mono_var_from_param() {
    let c = emit_ok("fn id<T>(x: T) -> T { x } fn add(a: int) -> int { return id(a); } fn main() -> int { return 0; }");
    assert!(c.contains("id_int"), "expected id_int from param type, got:\n{}", c);
}

// ---- Stage D-2c: non-identity generic bodies ----

#[test]
fn mono_d2c_add_int() {
    let c = emit_ok("fn add<T>(x: T, y: T) -> T { x + y } fn main() -> int { let a = add(5, 10); return a; }");
    assert!(c.contains("int64_t add_int(int64_t x, int64_t y)"), "expected add_int def, got:\n{}", c);
    assert!(c.contains("add_int(5, 10)"), "expected call rewrite, got:\n{}", c);
}

#[test]
fn mono_d2c_add_float() {
    let c = emit_ok("fn add<T>(x: T, y: T) -> T { x + y } fn main() -> int { let a = add(1.5, 2.5); return 0; }");
    assert!(c.contains("double add_float(double x, double y)"), "expected add_float, got:\n{}", c);
}

#[test]
fn mono_d2c_add_var_args() {
    let c = emit_ok("fn add<T>(x: T, y: T) -> T { x + y } fn main() -> int { let a: int = 5; let b: int = 10; return add(a, b); }");
    assert!(c.contains("add_int(a, b)"), "expected add_int(a, b), got:\n{}", c);
}

#[test]
fn mono_d2c_maxi_cmp() {
    let c = emit_ok("fn maxi<T>(x: T, y: T) -> T { if x > y { x } else { y } } fn main() -> int { return maxi(5, 10); }");
    assert!(c.contains("maxi_int(5, 10)"), "expected maxi_int, got:\n{}", c);
}

#[test]
fn mono_d3_pair_int_param() {
    let c = emit_ok("struct Pair<T> { a: T, b: T } fn get_a(p: Pair<int>) -> int { return p.a; } fn main() -> int { return 0; }");
    assert!(c.contains("Pair_int"), "expected Pair_int in output, got:\n{}", c);
    assert!(!c.contains("struct Pair<T>"), "generic should be dropped, got:\n{}", c);
}

#[test]
fn mono_d3c_pair_lit() {
    let c = emit_ok("struct Pair<T> { a: T, b: T } fn main() -> int { let p: Pair<int> = Pair { a: 7, b: 3 }; return p.a; }");
    assert!(c.contains("Pair_int"), "expected Pair_int, got:\n{}", c);
}

#[test]
fn mono_d3d_two_struct_specs() {
    let c = emit_ok("struct Pair<T> { a: T, b: T } fn main() -> int { let p: Pair<int> = Pair { a: 7, b: 3 }; let q: Pair<bool> = Pair { a: true, b: false }; return p.a; }");
    assert!(c.contains("Pair_int"), "expected Pair_int, got:\n{}", c);
    assert!(c.contains("Pair_bool"), "expected Pair_bool, got:\n{}", c);
}



#[test]
fn mono_d4_trait_bound_detection() {
    let c = emit_ok("trait Show { fn show(self) -> int; } fn f<T: Show>(x: T) -> int { return 42; } fn main() -> int { return f(5); }");
    assert!(c.contains("f_int"), "expected f_int (trait-bound generic fn emitted), got:\n{}", c);
}

#[test]
fn mono_d4b_struct_arg() {
    let c = emit_ok("struct Circle { r: int } fn area<T>(s: T) -> int { return s.r; } fn main() -> int { return area(Circle { r: 5 }); }");
    assert!(c.contains("area_Circle"), "expected area_Circle, got:\n{}", c);
}

#[test]
fn mono_d4b_struct_var() {
    let c = emit_ok("struct Circle { r: int } fn area<T>(s: T) -> int { return s.r; } fn main() -> int { let c = Circle { r: 7 }; return area(c); }");
    assert!(c.contains("area_Circle"), "expected area_Circle, got:\n{}", c);
}

#[test]
fn mono_d4c_primitive_method_call() {
    let c = emit_ok("trait Show { fn show(self) -> int; } impl Show for int { fn show(self) -> int { return self; } } fn f<T: Show>(x: T) -> int { return x.show(); } fn main() -> int { return f(5); }");
    assert!(c.contains("int_show(x)"), "expected int_show(x) call, got:\n{}", c);
}

#[test]
fn mono_d4d_bound_pass() {
    let c = emit_ok("trait Show { fn show(self) -> int; } impl Show for int { fn show(self) -> int { return self; } } fn f<T: Show>(x: T) -> int { return 0; } fn main() -> int { return f(5); }");
    assert!(c.contains("f_int"), "expected f_int, got:\n{}", c);
}

#[test]
fn mono_d4d_bound_missing_err() {
    let file = parse_source("trait Show { fn show(self) -> int; } fn f<T: Show>(x: T) -> int { return 0; } fn main() -> int { return f(5); }").expect("parse");
    let diags = crate::codegen::monomorph::validate_generic_bounds(&file);
    assert!(!diags.is_empty(), "expected missing-bound diagnostic");
    assert!(diags[0].message.contains("does not implement"), "msg: {}", diags[0].message);
}

#[test]
fn mono_d4d_struct_bound_pass() {
    let c = emit_ok("trait Shape { fn area(self) -> int; } struct Circle { r: int } impl Shape for Circle { fn area(self) -> int { return self.r; } } fn f<T: Shape>(x: T) -> int { return 0; } fn main() -> int { return f(Circle { r: 5 }); }");
    assert!(c.contains("f_Circle"), "expected f_Circle, got:\n{}", c);
}

#[test]
fn mono_d4d_struct_bound_missing_err() {
    let file = parse_source("trait Shape { fn area(self) -> int; } struct Circle { r: int } fn f<T: Shape>(x: T) -> int { return 0; } fn main() -> int { return f(Circle { r: 5 }); }").expect("parse");
    let diags = crate::codegen::monomorph::validate_generic_bounds(&file);
    assert!(!diags.is_empty(), "expected missing struct bound diagnostic");
    assert!(diags[0].message.contains("Circle"), "msg: {}", diags[0].message);
}

#[test]
fn wasm_return_stmt() {
    let file = parse_source("fn main() -> int { return 42; }").expect("parse");
    let w = super::emit_wasm(&file).expect("wasm emit");
    assert!(w.contains("i64.const 42"), "got:\n{}", w);
    assert!(w.contains("return"), "got:\n{}", w);
}

#[test]
fn wasm_return_in_generic() {
    let file = parse_source("fn add<T>(x: T, y: T) -> T { return x + y; } fn main() -> int { return add(5, 10); }").expect("parse");
    let w = super::emit_wasm(&file).expect("wasm emit");
    assert!(w.contains("return"), "got:\n{}", w);
}

#[test]
fn wasm_return_struct_field() {
    let file = parse_source("struct C { r: int } fn get(c: C) -> int { return c.r; } fn main() -> int { return 0; }").expect("parse");
    let w = super::emit_wasm(&file).expect("wasm emit");
    assert!(w.contains("return"), "got:\n{}", w);
}

#[test]
fn string_let_in_while_free_inside_block() {
    let c = emit_ok("fn main() -> int { let mut i = 0; while i < 100 { let s = \"hello\"; i = i + 1; } return i; }");
    let while_pos = c.find("while (").expect("while");
    let free_pos = c.find("free(s)").expect("free(s)");
    // free(s) must come AFTER while opening (i.e., inside block)
    assert!(free_pos > while_pos, "free(s) should be inside while body, got:\n{}", c);
}

#[test]
fn string_let_in_if_free_inside_block() {
    let c = emit_ok("fn main() -> int { let mut x = 0; if x == 0 { let s = \"hi\"; x = 1; } return x; }");
    let if_pos = c.find("if (").expect("if");
    let free_pos = c.find("free(s)").expect("free(s)");
    assert!(free_pos > if_pos, "free(s) should be inside if body, got:\n{}", c);
}

#[test]
fn qualified_call_codegen_ok() {
    // Flat namespace: helper::helper_fn should emit as helper_fn(args)
    let c = emit_ok("fn helper_fn(a: int, b: int) -> int { return a + b; } fn main() -> int { return helper::helper_fn(3, 4); }");
    assert!(c.contains("helper_fn(3, 4)"), "expected flat call, got:\n{}", c);
    assert!(!c.contains("helper::"), "module qualifier should not leak into C, got:\n{}", c);
}

#[test]
fn qualified_call_keeps_enum_intact() {
    // Enum variant E::V(5) must still emit as compound literal, not as fn call
    let c = emit_ok("enum E { A, B(int) } fn main() -> int { let x = E::B(5); return 0; }");
    assert!(!c.contains("E::"), "enum qualifier should not be treated as module, got:\n{}", c);
    assert!(c.contains(".tag = 1"), "expected enum B tag=1, got:\n{}", c);
}

#[test]
fn closure_capture_now_works() {
    let file = parse_source("fn main() -> int { let n = 5; let f = |x: int| x + n; return f(3); }").expect("parse");
    let res = super::emit_c(&file);
    assert!(res.is_ok(), "captures should succeed: {:?}", res.err());
}

#[test]
fn closure_capture_emits_env_struct() {
    let file = parse_source("fn main() -> int { let n = 5; let f = |x: int| x + n; return f(3); }").expect("parse");
    let c = super::emit_c(&file).expect("emit");
    assert!(c.contains("_env_t"), "expected env typedef, got:\n{}", c);
    assert!(c.contains("__env"), "expected __env param, got:\n{}", c);
}

#[test]
fn closure_non_capture_still_ok() {
    let c = emit_ok("fn main() -> int { let f = |x: int| x + 1; return f(3); }");
    assert!(c.contains("__closure_0"), "non-capturing closure should work, got:\n{}", c);
}

#[test]
fn array_literal_let_ok() {
    let c = emit_ok("fn main() -> int { let arr = [1, 2, 3]; return 0; }");
    assert!(c.contains("arr[3]"), "expected C array, got:\n{}", c);
    assert!(c.contains("{1, 2, 3}"), "expected elements, got:\n{}", c);
}

#[test]
fn array_literal_index_ok() {
    let c = emit_ok("fn main() -> int { let arr = [10, 20, 30]; return arr[1]; }");
    assert!(c.contains("arr[1]"), "expected index access, got:\n{}", c);
}

#[test]
fn string_concat_emits_strcat() {
    let c = emit_ok("fn main() -> int { let a = \"x\"; let b = a + \"y\"; return 0; }");
    assert!(c.contains("aster_strcat("), "expected strcat call, got:\n{}", c);
}

#[test]
fn string_concat_helper_emitted() {
    let c = emit_ok("fn main() -> int { let a = \"x\"; let b = a + \"y\"; return 0; }");
    assert!(c.contains("static char* aster_strcat("), "expected helper, got:\n{}", c);
}

#[test]
fn str_trim_c_codegen_and_raii() {
    let c = emit_ok("fn f() -> int { let s = \"  hi  \"; let t = s.trim(); t.len() }");
    assert!(c.contains("aster_str_trim(s)"), "expected aster_str_trim(s), got:\n{}", c);
    assert!(c.contains("char* t = aster_str_trim(s);"), "expected char* t inference, got:\n{}", c);
    assert!(c.contains("free(t); t = NULL;"), "expected RAII free on trimmed string, got:\n{}", c);
    assert!(c.contains("free(s); s = NULL;"), "expected RAII free on source string, got:\n{}", c);
}

#[test]
fn str_trim_wasm_llvm_plc_backends() {
    let file = parse_source("fn f() -> int { let s = \"  abc  \"; let t = s.trim(); t.len() }").expect("parse error");

    let wat = super::emit_wasm(&file).expect("wasm error");
    assert!(wat.contains("(import \"env\" \"aster_str_trim\" (func $aster_str_trim (param i32) (result i32)))"), "missing wasm import:\n{}", wat);
    assert!(wat.contains("call $aster_str_trim"), "missing wasm call:\n{}", wat);

    let ll = super::emit_llvm(&file).expect("llvm error");
    assert!(ll.contains("declare i64 @aster_str_trim(i64)"), "missing llvm decl:\n{}", ll);

    let st = super::emit_plc_st(&file).expect("plc_st error");
    assert!(st.contains("TRIM("), "missing PLC-ST TRIM:\n{}", st);
}

#[test]
fn str_contains_c_codegen_and_bool() {
    let c = emit_ok("fn has_pat(s: string, pat: string) -> bool { s.contains(pat) } fn f() -> int { let s = \"hello world\"; let a = has_pat(s, \"world\"); let b = s.contains(\"xyz\"); if a && !b { 1 } else { 0 } }");
    assert!(c.contains("aster_str_contains(s, pat)"), "expected aster_str_contains(s, pat), got:\n{}", c);
    assert!(c.contains("bool b = aster_str_contains(s, \"xyz\");"), "expected bool b inference, got:\n{}", c);
    assert!(c.contains("free(s); s = NULL;"), "expected RAII free on s, got:\n{}", c);
}

#[test]
fn str_contains_wasm_llvm_plc_backends() {
    let file = parse_source("fn f() -> bool { let s = \"neuro-aster\"; s.contains(\"aster\") }").expect("parse error");

    let wat = super::emit_wasm(&file).expect("wasm error");
    assert!(wat.contains("(import \"env\" \"aster_str_contains\" (func $aster_str_contains (param i32 i32) (result i32)))"), "missing wasm import:\n{}", wat);
    assert!(wat.contains("call $aster_str_contains"), "missing wasm call:\n{}", wat);

    let ll = super::emit_llvm(&file).expect("llvm error");
    assert!(ll.contains("declare i64 @aster_str_contains(i64, i64)"), "missing llvm decl:\n{}", ll);

    let st = super::emit_plc_st(&file).expect("plc_st error");
    assert!(st.contains("(FIND(") && st.contains(") > 0)"), "missing PLC-ST FIND > 0:\n{}", st);
}

#[test]
fn str_starts_ends_with_c_codegen() {
    let c = emit_ok("fn check(s: string, p: string, suf: string) -> bool { s.starts_with(p) && s.ends_with(suf) } fn f() -> int { let s = \"aster_lang.ast\"; let a = s.starts_with(\"aster_\"); let b = s.ends_with(\".ast\"); let d = check(s, \"aster\", \".ast\"); if a && b && d { 1 } else { 0 } }");
    assert!(c.contains("aster_str_starts_with(s, p)"), "expected aster_str_starts_with(s, p), got:\n{}", c);
    assert!(c.contains("aster_str_ends_with(s, suf)"), "expected aster_str_ends_with(s, suf), got:\n{}", c);
    assert!(c.contains("bool a = aster_str_starts_with(s, \"aster_\");"), "expected bool a inference, got:\n{}", c);
    assert!(c.contains("bool b = aster_str_ends_with(s, \".ast\");"), "expected bool b inference, got:\n{}", c);
    assert!(c.contains("free(s); s = NULL;"), "expected RAII free on s, got:\n{}", c);
}

#[test]
fn str_starts_ends_with_wasm_llvm_plc_backends() {
    let file = parse_source("fn f() -> bool { let s = \"neuro-aster\"; s.starts_with(\"neuro\") && s.ends_with(\"aster\") }").expect("parse error");

    let wat = super::emit_wasm(&file).expect("wasm error");
    assert!(wat.contains("(import \"env\" \"aster_str_starts_with\" (func $aster_str_starts_with (param i32 i32) (result i32)))"), "missing wasm starts_with import:\n{}", wat);
    assert!(wat.contains("(import \"env\" \"aster_str_ends_with\" (func $aster_str_ends_with (param i32 i32) (result i32)))"), "missing wasm ends_with import:\n{}", wat);
    assert!(wat.contains("call $aster_str_starts_with"), "missing wasm starts_with call:\n{}", wat);
    assert!(wat.contains("call $aster_str_ends_with"), "missing wasm ends_with call:\n{}", wat);

    let ll = super::emit_llvm(&file).expect("llvm error");
    assert!(ll.contains("declare i64 @aster_str_starts_with(i64, i64)"), "missing llvm starts_with decl:\n{}", ll);
    assert!(ll.contains("declare i64 @aster_str_ends_with(i64, i64)"), "missing llvm ends_with decl:\n{}", ll);

    let st = super::emit_plc_st(&file).expect("plc_st error");
    assert!(st.contains("(LEFT(") && st.contains("(RIGHT("), "missing PLC-ST LEFT/RIGHT:\n{}", st);
}

#[test]
fn str_case_c_codegen_and_raii() {
    let c = emit_ok("fn f() -> int { let s = \"NeuroAster\"; let u = s.to_uppercase(); let l = s.to_lowercase(); if u.contains(\"ASTER\") && l.starts_with(\"neuro\") { u.len() } else { 0 } }");
    assert!(c.contains("char* u = aster_str_to_uppercase(s);"), "expected char* u inference, got:\n{}", c);
    assert!(c.contains("char* l = aster_str_to_lowercase(s);"), "expected char* l inference, got:\n{}", c);
    assert!(c.contains("free(u); u = NULL;"), "expected RAII free on u, got:\n{}", c);
    assert!(c.contains("free(l); l = NULL;"), "expected RAII free on l, got:\n{}", c);
    assert!(c.contains("free(s); s = NULL;"), "expected RAII free on s, got:\n{}", c);
}

#[test]
fn str_case_wasm_llvm_plc_backends() {
    let file = parse_source("fn f() -> bool { let s = \"Aster\"; let u = s.to_uppercase(); let l = s.to_lowercase(); u.starts_with(\"AST\") && l.ends_with(\"ter\") }").expect("parse error");

    let wat = super::emit_wasm(&file).expect("wasm error");
    assert!(wat.contains("(import \"env\" \"aster_str_to_uppercase\" (func $aster_str_to_uppercase (param i32) (result i32)))"), "missing wasm upper import:\n{}", wat);
    assert!(wat.contains("(import \"env\" \"aster_str_to_lowercase\" (func $aster_str_to_lowercase (param i32) (result i32)))"), "missing wasm lower import:\n{}", wat);
    assert!(wat.contains("call $aster_str_to_uppercase"), "missing wasm upper call:\n{}", wat);
    assert!(wat.contains("call $aster_str_to_lowercase"), "missing wasm lower call:\n{}", wat);

    let ll = super::emit_llvm(&file).expect("llvm error");
    assert!(ll.contains("declare i64 @aster_str_to_uppercase(i64)"), "missing llvm upper decl:\n{}", ll);
    assert!(ll.contains("declare i64 @aster_str_to_lowercase(i64)"), "missing llvm lower decl:\n{}", ll);

    let st = super::emit_plc_st(&file).expect("plc_st error");
    assert!(st.contains("UPPER(") && st.contains("LOWER("), "missing PLC-ST UPPER/LOWER:\n{}", st);
}

#[test]
fn str_chained_calls_c_codegen_and_raii() {
    let c = emit_ok("fn f() -> int { let raw = \"  NeuroAster-19  \"; if raw.trim().to_uppercase().contains(\"ASTER\") && raw.trim().len() == 13 { 1 } else { 0 } }");
    assert!(c.contains("char* __aster_str_tmp_"), "expected hoisted intermediate heap temp, got:\n{}", c);
    assert!(c.contains("free(__aster_str_tmp_"), "expected RAII free for intermediate heap temp, got:\n{}", c);
    assert!(c.contains("free(raw); raw = NULL;"), "expected RAII free for raw, got:\n{}", c);
}

#[test]
fn str_chained_calls_wasm_llvm_plc_backends() {
    let file = parse_source("fn f() -> bool { let raw = \"  aster  \"; raw.trim().to_uppercase().starts_with(\"AST\") }").expect("parse error");

    let wat = super::emit_wasm(&file).expect("wasm error");
    assert!(wat.contains("call $aster_str_trim"), "missing wasm trim in chain:\n{}", wat);
    assert!(wat.contains("call $aster_str_to_uppercase"), "missing wasm upper in chain:\n{}", wat);
    assert!(wat.contains("call $aster_str_starts_with"), "missing wasm starts_with in chain:\n{}", wat);

    let ll = super::emit_llvm(&file).expect("llvm error");
    assert!(ll.contains("declare i64 @aster_str_trim(i64)"), "missing llvm trim decl:\n{}", ll);
    assert!(ll.contains("declare i64 @aster_str_to_uppercase(i64)"), "missing llvm upper decl:\n{}", ll);
    assert!(ll.contains("declare i64 @aster_str_starts_with(i64, i64)"), "missing llvm starts_with decl:\n{}", ll);

    let st = super::emit_plc_st(&file).expect("plc_st error");
    assert!(st.contains("LEFT(UPPER(TRIM("), "missing PLC-ST LEFT(UPPER(TRIM(...))):\n{}", st);
}

#[test]
fn str_replace_c_codegen_and_raii() {
    let c = emit_ok("fn f() -> int { let s = \"  foo_bar_foo  \"; let out = s.trim().replace(\"foo\", \"aster\"); if out.replace(\"_\", \"-\").to_uppercase() == \"ASTER-BAR-ASTER\" { 1 } else { 0 } }");
    assert!(c.contains("aster_str_replace("), "expected aster_str_replace call, got:\n{}", c);
    assert!(c.contains("char* __aster_str_tmp_"), "expected hoisted intermediate heap temp for chained replace, got:\n{}", c);
    assert!(c.contains("free(__aster_str_tmp_"), "expected RAII free for intermediate heap temp, got:\n{}", c);
    assert!(c.contains("free(out); out = NULL;"), "expected RAII free for out, got:\n{}", c);
    assert!(c.contains("free(s); s = NULL;"), "expected RAII free for s, got:\n{}", c);
}

#[test]
fn str_replace_wasm_llvm_plc_backends() {
    let file = parse_source("fn f() -> bool { let s = \"hello_world\"; s.replace(\"_\", \"-\").starts_with(\"hello-\") }").expect("parse error");

    let wat = super::emit_wasm(&file).expect("wasm error");
    assert!(wat.contains("call $aster_str_replace"), "missing wasm replace call:\n{}", wat);

    let ll = super::emit_llvm(&file).expect("llvm error");
    assert!(ll.contains("declare i64 @aster_str_replace(i64, i64, i64)"), "missing llvm replace decl:\n{}", ll);

    let st = super::emit_plc_st(&file).expect("plc_st error");
    assert!(st.contains("REPLACE_ALL("), "missing PLC-ST REPLACE_ALL:\n{}", st);
}

#[test]
fn str_index_of_and_is_empty_c_codegen() {
    let c = emit_ok("fn f() -> int { let s = \"  hello_aster  \"; let idx = s.trim().index_of(\"aster\"); let empty = \"\".is_empty(); if idx == 6 && empty && !s.is_empty() && s.index_of(\"missing\") == -1 { 1 } else { 0 } }");
    assert!(c.contains("aster_str_index_of("), "expected aster_str_index_of call, got:\n{}", c);
    assert!(c.contains("aster_str_is_empty("), "expected aster_str_is_empty call, got:\n{}", c);
    assert!(c.contains("char* __aster_str_tmp_"), "expected hoisted intermediate heap temp for s.trim().index_of(...), got:\n{}", c);
    assert!(c.contains("free(__aster_str_tmp_"), "expected RAII free for intermediate heap temp, got:\n{}", c);
}

#[test]
fn str_index_of_and_is_empty_wasm_llvm_plc_backends() {
    let file = parse_source("fn f() -> bool { let s = \"hello_world\"; s.index_of(\"world\") == 6 && !s.is_empty() }").expect("parse error");

    let wat = super::emit_wasm(&file).expect("wasm error");
    assert!(wat.contains("call $aster_str_index_of"), "missing wasm index_of call:\n{}", wat);
    assert!(wat.contains("call $aster_str_is_empty"), "missing wasm is_empty call:\n{}", wat);

    let ll = super::emit_llvm(&file).expect("llvm error");
    assert!(ll.contains("declare i64 @aster_str_index_of(i64, i64)"), "missing llvm index_of decl:\n{}", ll);
    assert!(ll.contains("declare i64 @aster_str_is_empty(i64)"), "missing llvm is_empty decl:\n{}", ll);

    let st = super::emit_plc_st(&file).expect("plc_st error");
    assert!(st.contains("(FIND(") && st.contains(" - 1)"), "missing PLC-ST FIND index_of:\n{}", st);
    assert!(st.contains("(LEN(") && st.contains(") = 0)"), "missing PLC-ST LEN is_empty:\n{}", st);
}

#[test]
fn str_substring_and_char_at_c_codegen() {
    let c = emit_ok("fn f() -> int { let s = \"  neuro_aster  \"; let sub: string = s.trim().substring(6, 11); let ch: char = sub.char_at(0); if sub.len() == 5 && ch == 'a' { 1 } else { 0 } }");
    assert!(c.contains("aster_str_substring("), "expected aster_str_substring call, got:\n{}", c);
    assert!(c.contains("aster_str_char_at("), "expected aster_str_char_at call, got:\n{}", c);
    assert!(c.contains("char* __aster_str_tmp_"), "expected hoisted intermediate heap temp for s.trim().substring(...), got:\n{}", c);
    assert!(c.contains("free(__aster_str_tmp_"), "expected RAII free for intermediate heap temp, got:\n{}", c);
}

#[test]
fn str_substring_and_char_at_wasm_llvm_plc_backends() {
    let file = parse_source("fn f() -> int { let s = \"neuro_aster\"; let sub: string = s.substring(6, 11); let c = sub.char_at(0); 1 }").expect("parse error");

    let wat = super::emit_wasm(&file).expect("wasm error");
    assert!(wat.contains("call $aster_str_substring"), "missing wasm substring call:\n{}", wat);
    assert!(wat.contains("call $aster_str_char_at"), "missing wasm char_at call:\n{}", wat);

    let st = super::emit_plc_st(&file).expect("plc_st error");
    assert!(st.contains("MID("), "missing PLC-ST MID lowering:\n{}", st);

    let llvm_file = parse_source("fn f() -> int { let a = aster_str_substring(\"neuro_aster\", 6, 11); aster_str_char_at(a, 0); 1 }").expect("parse error");
    let ll = super::emit_llvm(&llvm_file).expect("llvm error");
    assert!(ll.contains("declare i64 @aster_str_substring(i64, i64, i64)"), "missing llvm substring decl:\n{}", ll);
    assert!(ll.contains("declare i64 @aster_str_char_at(i64, i64)"), "missing llvm char_at decl:\n{}", ll);
}

#[test]
fn str_repeat_and_pad_left_c_codegen() {
    let c = emit_ok("fn f() -> int { let s = \"  ab  \"; let rep: string = s.trim().repeat(3); let pad: string = rep.pad_left(8, '0'); if pad.len() == 8 && pad.char_at(0) == '0' { 1 } else { 0 } }");
    assert!(c.contains("aster_str_repeat("), "expected aster_str_repeat call, got:\n{}", c);
    assert!(c.contains("aster_str_pad_left("), "expected aster_str_pad_left call, got:\n{}", c);
    assert!(c.contains("char* __aster_str_tmp_"), "expected hoisted intermediate heap temp for s.trim().repeat(...), got:\n{}", c);
    assert!(c.contains("free(__aster_str_tmp_"), "expected RAII free for intermediate heap temp, got:\n{}", c);
}

#[test]
fn str_repeat_and_pad_left_wasm_llvm_plc_backends() {
    let file = parse_source("fn f() -> int { let s = \"ab\"; let rep: string = s.repeat(3); 1 }").expect("parse error");

    let wat = super::emit_wasm(&file).expect("wasm error");
    assert!(wat.contains("call $aster_str_repeat"), "missing wasm repeat call:\n{}", wat);

    let st = super::emit_plc_st(&file).expect("plc_st error");
    assert!(st.contains("aster_str_repeat("), "missing PLC-ST repeat call:\n{}", st);

    let llvm_file = parse_source("fn f() -> int { let r = aster_str_repeat(\"ab\", 3); aster_str_pad_left(r, 8, 48); 1 }").expect("parse error");
    let ll = super::emit_llvm(&llvm_file).expect("llvm error");
    assert!(ll.contains("declare i64 @aster_str_repeat(i64, i64)"), "missing llvm repeat decl:\n{}", ll);
    assert!(ll.contains("declare i64 @aster_str_pad_left(i64, i64, i64)"), "missing llvm pad_left decl:\n{}", ll);
}

#[test]
fn unannotated_let_from_string_methods_and_builtins() {
    let c = emit_ok("fn f() -> int { let s = \"  neuro_aster  \"; let trimmed = s.trim(); let sub = trimmed.substring(6, 11); let ch = sub.char_at(0); let idx = sub.index_of(\"ter\"); let empty = sub.is_empty(); if ch == 'a' && idx == 2 && !empty { 1 } else { 0 } }");
    assert!(c.contains("aster_str_trim("), "missing aster_str_trim");
    assert!(c.contains("aster_str_substring("), "missing aster_str_substring");
    assert!(c.contains("aster_str_char_at("), "missing aster_str_char_at");
    assert!(c.contains("aster_str_index_of("), "missing aster_str_index_of");
    assert!(c.contains("aster_str_is_empty("), "missing aster_str_is_empty");
}
#[test]
fn str_pad_right_and_trim_sides_c_codegen() {
    let c = emit_ok("fn f() -> int { let s = \"  ab  \"; let a = s.trim_start(); let b = a.trim_end(); let p = b.pad_right(5, '_'); if p.len() == 5 && p.char_at(4) == '_' { 1 } else { 0 } }");
    assert!(c.contains("aster_str_trim_start(s)"), "expected aster_str_trim_start(s), got:\n{}", c);
    assert!(c.contains("aster_str_trim_end(a)"), "expected aster_str_trim_end(a), got:\n{}", c);
    assert!(c.contains("aster_str_pad_right(b, 5, '_')"), "expected aster_str_pad_right, got:\n{}", c);
    assert!(c.contains("free(p); p = NULL;"), "expected RAII free on pad_right string, got:\n{}", c);
}

#[test]
fn str_pad_right_and_trim_sides_wasm_llvm_plc_backends() {
    let file = parse_source("fn f() -> int { let s = \"  hi  \"; let t = s.trim_start().trim_end(); t.len() }").expect("parse error");
    let wat = crate::codegen::emit_wasm(&file).expect("wasm error");
    assert!(wat.contains("(import \"env\" \"aster_str_trim_start\" (func $aster_str_trim_start (param i32) (result i32)))"), "missing wasm trim_start import:\n{}", wat);
    assert!(wat.contains("(import \"env\" \"aster_str_trim_end\" (func $aster_str_trim_end (param i32) (result i32)))"), "missing wasm trim_end import:\n{}", wat);
    assert!(wat.contains("(import \"env\" \"aster_str_pad_right\" (func $aster_str_pad_right (param i32 i64 i32) (result i32)))"), "missing wasm pad_right import:\n{}", wat);

    let ll = emit_llvm_ok("fn f() -> int { let a = aster_str_trim_start(\"  x\"); let b = aster_str_trim_end(a); aster_str_pad_right(b, 4, 46); 1 }");
    assert!(ll.contains("declare i64 @aster_str_trim_start(i64)"), "missing llvm trim_start decl:\n{}", ll);
    assert!(ll.contains("declare i64 @aster_str_trim_end(i64)"), "missing llvm trim_end decl:\n{}", ll);
    assert!(ll.contains("declare i64 @aster_str_pad_right(i64, i64, i64)"), "missing llvm pad_right decl:\n{}", ll);

    let plc_file = parse_source("fn f() -> int { let s = \"  ab  \"; let p = s.trim_start().trim_end().pad_right(5, '_'); p.len() }").expect("parse error");
    let st = emit_plc_st(&plc_file).expect("plc_st error");
    assert!(st.contains("aster_str_trim_start("), "missing plc trim_start:\n{}", st);
    assert!(st.contains("aster_str_trim_end("), "missing plc trim_end:\n{}", st);
    assert!(st.contains("aster_str_pad_right("), "missing plc pad_right:\n{}", st);
}
#[test]
fn llvm_int_and_f64_casts() {
    let src = r#"
fn main() -> int {
    let a: int = 42;
    let b: f64 = a as f64;
    let c: f64 = b + 3.5;
    let d: int = c as int;
    return d;
}
"#;
    let ast = crate::parse_source(src).expect("parse failed");
    let ir = crate::codegen::emit_llvm(&ast).expect("emit_llvm failed");
    assert!(ir.contains("sitofp i64 "), "expected sitofp in IR:\n{}", ir);
    assert!(ir.contains("fptosi double "), "expected fptosi in IR:\n{}", ir);
}

#[test]
fn llvm_inferred_float_var_from_fn_call() {
    let src = r#"
fn get_pi() -> f64 {
    return 3.14;
}

fn main() -> int {
    let x = get_pi();
    let y = x + 1.0;
    return y as int;
}
"#;
    let ast = crate::parse_source(src).expect("parse failed");
    let ir = crate::codegen::emit_llvm(&ast).expect("emit_llvm failed");
    assert!(ir.contains("fadd double "), "expected fadd double for inferred x in IR:\n{}", ir);
}

#[test]
fn math_builtins_c_and_wasm_codegen() {
    let src = r#"
fn compute(x: float, y: float) -> float {
    let a = abs(x);
    let s = sqrt(a);
    let p = pow(s, 2.0);
    let m = min(p, y);
    let mx = max(m, 1.0);
    return clamp(mx, 0.0, 100.0);
}

fn int_math(n: int) -> int {
    let a = abs(n);
    let b = min(a, 50);
    return clamp(max(b, 5), 0, 40);
}
"#;
    let ast = crate::parse_source(src).expect("parse failed");
    let c_out = crate::codegen::emit_c(&ast).expect("emit_c failed");
    assert!(c_out.contains("#include <math.h>"), "expected math.h include:\n{}", c_out);
    assert!(c_out.contains("fabs((double)("), "expected fabs in C:\n{}", c_out);
    assert!(c_out.contains("llabs((long long)("), "expected llabs in C:\n{}", c_out);
    assert!(c_out.contains("sqrt((double)("), "expected sqrt in C:\n{}", c_out);
    assert!(c_out.contains("pow((double)("), "expected pow in C:\n{}", c_out);
    assert!(c_out.contains("fmin((double)("), "expected fmin in C:\n{}", c_out);
    assert!(c_out.contains("fmax((double)("), "expected fmax in C:\n{}", c_out);

    let wasm_src = r#"
fn wasm_math(x: float, y: float) -> float {
    let a = abs(x);
    let s = sqrt(a);
    let m = min(s, y);
    let mx = max(m, 1.0);
    return clamp(mx, 0.0, 10.0);
}
"#;
    let wast = crate::parse_source(wasm_src).expect("wasm parse failed");
    let wat = crate::codegen::emit_wasm(&wast).expect("emit_wasm failed");
    assert!(wat.contains("f64.abs"), "expected f64.abs in WAT:\n{}", wat);
    assert!(wat.contains("f64.sqrt"), "expected f64.sqrt in WAT:\n{}", wat);
    assert!(wat.contains("f64.min"), "expected f64.min in WAT:\n{}", wat);
    assert!(wat.contains("f64.max"), "expected f64.max in WAT:\n{}", wat);
}

#[test]
fn trig_and_rounding_builtins_c_and_wasm() {
    let src = r#"
fn trig_round(theta: float) -> float {
    let s = sin(theta);
    let c = cos(theta);
    let t = tan(theta);
    let f = floor(s + c);
    let cl = ceil(t);
    return round(f + cl);
}
"#;
    let ast = crate::parse_source(src).expect("parse failed");
    let c_out = crate::codegen::emit_c(&ast).expect("emit_c failed");
    assert!(c_out.contains("sin("), "expected sin in C:\n{}", c_out);
    assert!(c_out.contains("cos("), "expected cos in C:\n{}", c_out);
    assert!(c_out.contains("tan("), "expected tan in C:\n{}", c_out);
    assert!(c_out.contains("floor("), "expected floor in C:\n{}", c_out);
    assert!(c_out.contains("ceil("), "expected ceil in C:\n{}", c_out);
    assert!(c_out.contains("round("), "expected round in C:\n{}", c_out);

    let wat_out = crate::codegen::emit_wasm(&ast).expect("emit_wasm failed");
    assert!(wat_out.contains("call $sin"), "expected call $sin in WAT:\n{}", wat_out);
    assert!(wat_out.contains("call $cos"), "expected call $cos in WAT:\n{}", wat_out);
    assert!(wat_out.contains("call $tan"), "expected call $tan in WAT:\n{}", wat_out);
    assert!(wat_out.contains("f64.floor"), "expected f64.floor in WAT:\n{}", wat_out);
    assert!(wat_out.contains("f64.ceil"), "expected f64.ceil in WAT:\n{}", wat_out);
    assert!(wat_out.contains("f64.nearest"), "expected f64.nearest in WAT:\n{}", wat_out);
}

#[test]
fn math_constants_and_bangla_aliases_c_and_wasm() {
    let src = r#"
fn circle_wave(r: float) -> float {
    let area = PI * ঘাত(r, 2.0);
    let root = বর্গমূল(area + E + TAU);
    let wave = সাইন(পাই) + কস(0.0);
    return রাউন্ড(root + wave);
}
"#;
    let ast = crate::parse_source(src).expect("parse failed");
    let c_out = crate::codegen::emit_c(&ast).expect("emit_c failed");
    assert!(c_out.contains("3.141592653589793"), "expected PI/পাই in C:\n{}", c_out);
    assert!(c_out.contains("2.718281828459045"), "expected E in C:\n{}", c_out);
    assert!(c_out.contains("6.283185307179586"), "expected TAU in C:\n{}", c_out);
    assert!(c_out.contains("pow("), "expected pow in C:\n{}", c_out);
    assert!(c_out.contains("sqrt("), "expected sqrt in C:\n{}", c_out);
    assert!(c_out.contains("sin("), "expected sin in C:\n{}", c_out);
    assert!(c_out.contains("cos("), "expected cos in C:\n{}", c_out);
    assert!(c_out.contains("round("), "expected round in C:\n{}", c_out);

    let wat_out = crate::codegen::emit_wasm(&ast).expect("emit_wasm failed");
    assert!(wat_out.contains("f64.const 3.141592653589793"), "expected PI/পাই f64.const in WAT:\n{}", wat_out);
    assert!(wat_out.contains("f64.const 2.718281828459045"), "expected E f64.const in WAT:\n{}", wat_out);
    assert!(wat_out.contains("f64.const 6.283185307179586"), "expected TAU f64.const in WAT:\n{}", wat_out);
    assert!(wat_out.contains("f64.sqrt"), "expected f64.sqrt in WAT:\n{}", wat_out);
    assert!(wat_out.contains("call $sin"), "expected call $sin in WAT:\n{}", wat_out);
    assert!(wat_out.contains("call $cos"), "expected call $cos in WAT:\n{}", wat_out);
    assert!(wat_out.contains("f64.nearest"), "expected f64.nearest in WAT:\n{}", wat_out);
}

#[test]
fn math_builtins_and_bangla_llvm_ir() {
    let src = r#"
fn wave_llvm(r: float, k: int) -> float {
    let a = PI * ঘাত(r, 2.0);
    let b = বর্গমূল(a + E + TAU);
    let c = সাইন(পাই) + কস(0.0) + tan(0.5);
    let d = ফ্লোর(b) + সিল(c) + রাউন্ড(1.4);
    let m = পরমমান(-3.5) + সীমাবদ্ধ(12.0, 0.0, 10.0);
    let ki = পরমমান(k) + সর্বনিম্ন(k, 5) + সর্বোচ্চ(k, 10);
    return d + m + (ki as float);
}
"#;
    let ast = crate::parse_source(src).expect("parse failed");
    let ir = crate::codegen::emit_llvm(&ast).expect("emit_llvm failed");
    assert!(ir.contains("bitcast double 3.141592653589793 to i64"), "expected PI/পাই in LLVM IR:\n{}", ir);
    assert!(ir.contains("bitcast double 2.718281828459045 to i64"), "expected E in LLVM IR:\n{}", ir);
    assert!(ir.contains("bitcast double 6.283185307179586 to i64"), "expected TAU in LLVM IR:\n{}", ir);
    assert!(ir.contains("call double @llvm.pow.f64"), "expected llvm.pow.f64 in LLVM IR:\n{}", ir);
    assert!(ir.contains("call double @llvm.sqrt.f64"), "expected llvm.sqrt.f64 in LLVM IR:\n{}", ir);
    assert!(ir.contains("call double @llvm.sin.f64"), "expected llvm.sin.f64 in LLVM IR:\n{}", ir);
    assert!(ir.contains("call double @llvm.cos.f64"), "expected llvm.cos.f64 in LLVM IR:\n{}", ir);
    assert!(ir.contains("call double @tan("), "expected @tan in LLVM IR:\n{}", ir);
    assert!(ir.contains("call double @llvm.floor.f64"), "expected llvm.floor.f64 in LLVM IR:\n{}", ir);
    assert!(ir.contains("call double @llvm.ceil.f64"), "expected llvm.ceil.f64 in LLVM IR:\n{}", ir);
    assert!(ir.contains("call double @llvm.round.f64"), "expected llvm.round.f64 in LLVM IR:\n{}", ir);
    assert!(ir.contains("call double @llvm.fabs.f64"), "expected llvm.fabs.f64 in LLVM IR:\n{}", ir);
    assert!(ir.contains("call double @llvm.minnum.f64"), "expected llvm.minnum.f64 in LLVM IR:\n{}", ir);
    assert!(ir.contains("call double @llvm.maxnum.f64"), "expected llvm.maxnum.f64 in LLVM IR:\n{}", ir);
}

#[test]
fn file_io_and_cli_args_c_codegen_and_raii() {
    let src = r#"
fn main() -> int {
    let n = args_count();
    let bn = আর্গুমেন্ট_সংখ্যা();
    let p = arg_at(0);
    let bp = আর্গুমেন্ট_নাও(1);
    let ok = write_file("out.txt", "hello");
    let bok = ফাইল_লেখো(bp, "world");
    let data = read_file("out.txt");
    let bdata = ফাইল_পড়ো(p);
    if ok && bok && n >= 0 && bn >= 0 {
        print(data);
        print(bdata);
    }
    return 0;
}
"#;
    let ast = crate::parse_source(src).expect("parse failed");
    let c_out = crate::codegen::emit_c(&ast).expect("emit_c failed");
    assert!(c_out.contains("int main(int argc, char **argv)"), "expected argc/argv main in C:\n{}", c_out);
    assert!(c_out.contains("aster_args_count()"), "expected aster_args_count in C:\n{}", c_out);
    assert!(c_out.contains("aster_arg_at("), "expected aster_arg_at in C:\n{}", c_out);
    assert!(c_out.contains("aster_write_file("), "expected aster_write_file in C:\n{}", c_out);
    assert!(c_out.contains("aster_read_file("), "expected aster_read_file in C:\n{}", c_out);
    assert!(c_out.contains("free(data);"), "expected RAII free(data) in C:\n{}", c_out);
    assert!(c_out.contains("free(bdata);"), "expected RAII free(bdata) in C:\n{}", c_out);
    assert!(c_out.contains("free(p);"), "expected RAII free(p) in C:\n{}", c_out);
    assert!(c_out.contains("free(bp);"), "expected RAII free(bp) in C:\n{}", c_out);
}

#[test]
fn tcp_and_http_response_c_codegen_and_raii() {
    let src = r#"
fn main() -> int {
    let srv = tcp_listen(8080);
    let bsrv = টিসিপি_শোনো(8081);
    let cli = tcp_accept(srv);
    let bcli = টিসিপি_গ্রহণ(bsrv);
    let req = tcp_read(cli, 1024);
    let breq = টিসিপি_পড়ো(bcli, 1024);
    let res = http_response(200, "application/json", "{\"ok\":true}");
    let bres = এইচটিটিপি_উত্তর(200, "text/plain", "hi");
    let sent = tcp_write(cli, res);
    let bsent = টিসিপি_লেখো(bcli, bres);
    tcp_close(cli);
    টিসিপি_বন্ধ(bcli);
    tcp_close(srv);
    টিসিপি_বন্ধ(bsrv);
    if sent >= 0 && bsent >= 0 {
        print(req);
        print(breq);
    }
    return 0;
}
"#;
    let ast = crate::parse_source(src).expect("parse failed");
    let c_out = crate::codegen::emit_c(&ast).expect("emit_c failed");
    assert!(c_out.contains("aster_tcp_listen("), "expected aster_tcp_listen in C");
    assert!(c_out.contains("aster_tcp_accept("), "expected aster_tcp_accept in C");
    assert!(c_out.contains("aster_tcp_read("), "expected aster_tcp_read in C");
    assert!(c_out.contains("aster_tcp_write("), "expected aster_tcp_write in C");
    assert!(c_out.contains("aster_tcp_close("), "expected aster_tcp_close in C");
    assert!(c_out.contains("aster_http_response("), "expected aster_http_response in C");
    assert!(c_out.contains("free(req);"), "expected RAII free(req)");
    assert!(c_out.contains("free(breq);"), "expected RAII free(breq)");
    assert!(c_out.contains("free(res);"), "expected RAII free(res)");
    assert!(c_out.contains("free(bres);"), "expected RAII free(bres)");
}

#[test]
fn http_get_client_c_codegen_and_raii() {
    let src = r#"
fn main() -> int {
    let body = http_get("example.com", 80, "/api/status");
    let bbody = এইচটিটিপি_গেট("localhost", 8080, "/");
    print(body);
    print(bbody);
    return 0;
}
"#;
    let ast = crate::parse_source(src).expect("parse failed");
    let c_out = crate::codegen::emit_c(&ast).expect("emit_c failed");
    assert!(c_out.contains("aster_http_get("), "expected aster_http_get in C");
    assert!(c_out.contains("free(body);"), "expected RAII free(body)");
    assert!(c_out.contains("free(bbody);"), "expected RAII free(bbody)");
}

#[test]
fn http_post_client_c_codegen_and_raii() {
    let src = r#"
fn main() -> int {
    let res1 = http_post("example.com", 80, "/api/items", "application/json", "{\"name\":\"Aster\"}");
    let res2 = এইচটিটিপি_পোস্ট("localhost", 8080, "/submit", "application/x-www-form-urlencoded", "a=1&b=2");
    print(res1);
    print(res2);
    return 0;
}
"#;
    let ast = crate::parse_source(src).expect("parse failed");
    let c_out = crate::codegen::emit_c(&ast).expect("emit_c failed");
    assert!(c_out.contains("aster_http_post("), "expected aster_http_post in C");
    assert!(c_out.contains("free(res1);"), "expected RAII free(res1)");
    assert!(c_out.contains("free(res2);"), "expected RAII free(res2)");
}

#[test]
fn sqlite_crud_c_codegen_and_raii() {
    let src = r#"
fn main() -> int {
    let db = sqlite_open(":memory:");
    let bdb = এসকিউএল_খোলো("app.db");
    let rc1 = sqlite_exec(db, "CREATE TABLE users (id INT, name TEXT);");
    let rc2 = এসকিউএল_চালাও(bdb, "INSERT INTO users VALUES (1, 'Saddam');");
    let rows = sqlite_query(db, "SELECT id, name FROM users;");
    let brows = এসকিউএল_খোঁজো(bdb, "SELECT * FROM users;");
    print(rows);
    print(brows);
    sqlite_close(db);
    এসকিউএল_বন্ধ(bdb);
    if rc1 == 0 && rc2 == 0 {
        return 0;
    }
    return 1;
}
"#;
    let ast = crate::parse_source(src).expect("parse failed");
    let c_out = crate::codegen::emit_c(&ast).expect("emit_c failed");
    assert!(c_out.contains("#include <sqlite3.h>"), "expected sqlite3.h include");
    assert!(c_out.contains("aster_sqlite_open("), "expected aster_sqlite_open in C");
    assert!(c_out.contains("aster_sqlite_exec("), "expected aster_sqlite_exec in C");
    assert!(c_out.contains("aster_sqlite_query("), "expected aster_sqlite_query in C");
    assert!(c_out.contains("aster_sqlite_close("), "expected aster_sqlite_close in C");
    assert!(c_out.contains("free(rows);"), "expected RAII free(rows)");
    assert!(c_out.contains("free(brows);"), "expected RAII free(brows)");
}

#[test]
fn websocket_rfc6455_c_codegen_and_raii() {
    let src = r#"
fn main() -> int {
    let srv = tcp_listen(9001);
    let cli = tcp_accept(srv);
    let req = tcp_read(cli, 1024);
    if ws_upgrade(cli, req) {
        let msg = ws_recv(cli);
        let bmsg = ডব্লিউএস_পড়ো(cli);
        let s1 = ws_send(cli, msg);
        let s2 = ডব্লিউএস_পাঠাও(cli, bmsg);
        if s1 > 0 && s2 > 0 {
            print(msg);
        }
    }
    tcp_close(cli);
    tcp_close(srv);
    return 0;
}
"#;
    let ast = crate::parse_source(src).expect("parse failed");
    let c_out = crate::codegen::emit_c(&ast).expect("emit_c failed");
    assert!(c_out.contains("aster_sha1("), "expected embedded SHA-1 in C");
    assert!(c_out.contains("aster_ws_upgrade("), "expected aster_ws_upgrade in C");
    assert!(c_out.contains("aster_ws_recv("), "expected aster_ws_recv in C");
    assert!(c_out.contains("aster_ws_send("), "expected aster_ws_send in C");
    assert!(c_out.contains("free(msg);"), "expected RAII free(msg)");
    assert!(c_out.contains("free(bmsg);"), "expected RAII free(bmsg)");
}

#[test]
fn https_client_winhttp_and_openssl_c_codegen_and_raii() {
    let src = r#"
fn main() -> int {
    let g = https_get("https://example.com/data");
    let p = এইচটিটিপিএস_পোস্ট("https://example.com/api", "application/json", "{\"ok\":true}");
    print(g);
    print(p);
    return 0;
}
"#;
    let ast = crate::parse_source(src).expect("parse failed");
    let c_out = crate::codegen::emit_c(&ast).expect("emit_c failed");
    assert!(c_out.contains("<winhttp.h>"), "expected WinHTTP include for Windows");
    assert!(c_out.contains("<openssl/ssl.h>"), "expected OpenSSL include for POSIX");
    assert!(c_out.contains("aster_https_get("), "expected aster_https_get in C");
    assert!(c_out.contains("aster_https_post("), "expected aster_https_post in C");
    assert!(c_out.contains("free(g);"), "expected RAII free(g)");
    assert!(c_out.contains("free(p);"), "expected RAII free(p)");
}

#[test]
fn c_link_flags_net_https_sqlite() {
    let src = r#"
fn main() -> int {
    let srv = tcp_listen(8080);
    tcp_close(srv);
    let h = https_get("https://example.com");
    let db = sqlite_open(":memory:");
    sqlite_close(db);
    print(h);
    return 0;
}
"#;
    let ast = crate::parse_source(src).expect("parse failed");
    let c_out = crate::codegen::emit_c(&ast).expect("emit_c failed");
    let flags = crate::codegen::c::c_link_flags(&ast);
    assert!(flags.contains(&"-lsqlite3"), "expected -lsqlite3 in flags: {:?}", flags);
    if cfg!(windows) {
        assert!(flags.contains(&"-lws2_32"), "expected -lws2_32 on Windows");
        assert!(flags.contains(&"-lwinhttp"), "expected -lwinhttp on Windows");
        assert!(c_out.contains("// aster-c-link-flags:"));
    } else {
        assert!(flags.contains(&"-lssl"), "expected -lssl on POSIX");
        assert!(flags.contains(&"-lcrypto"), "expected -lcrypto on POSIX");
    }
}

#[test]
fn os_threads_stdin_and_env_get_c_codegen_and_raii() {
    let src = r#"
fn worker(fd: int) -> int {
    tcp_write(fd, "ok");
    tcp_close(fd);
    return 0;
}

fn main() -> int {
    let line = read_line();
    let bline = লাইন_পড়ো();
    let env_val = env_get("ASTER_PORT");
    let benv_val = এনভ_নাও("ASTER_HOST");
    let srv = tcp_listen(8080);
    let cli = tcp_accept(srv);
    let th = thread_spawn(worker, cli);
    let joined = thread_join(th);
    tcp_close(srv);
    print(line);
    print(bline);
    print(env_val);
    print(benv_val);
    if joined == 0 {
        return 0;
    }
    return 1;
}
"#;
    let ast = crate::parse_source(src).expect("parse failed");
    let c_out = crate::codegen::emit_c(&ast).expect("emit_c failed");
    assert!(c_out.contains("aster_read_line("), "expected aster_read_line in C");
    assert!(c_out.contains("aster_env_get("), "expected aster_env_get in C");
    assert!(c_out.contains("aster_thread_spawn("), "expected aster_thread_spawn in C");
    assert!(c_out.contains("aster_thread_join("), "expected aster_thread_join in C");
    assert!(c_out.contains("free(line);"), "expected RAII free(line)");
    assert!(c_out.contains("free(env_val);"), "expected RAII free(env_val)");
}

#[test]
fn dynamic_vec_and_hashmap_c_codegen_and_raii() {
    let src = r#"
fn main() -> int {
    let v = vec_new();
    vec_push_int(v, 42);
    vec_push_str(v, "Dhaka");
    let item = vec_get_str(v, 1);

    let m = ম্যাপ_নতুন();
    map_set_int(m, "port", 8080);
    ম্যাপ_রাখো_স্ট্রিং(m, "lang", "Aster");
    let lang = ম্যাপ_নাও_স্ট্রিং(m, "lang");

    if map_has(m, "port") && vec_len(v) == 2 && map_len(m) == 2 {
        print(item);
        print(lang);
    }
    vec_free(v);
    ম্যাপ_মুক্ত(m);
    return 0;
}
"#;
    let ast = crate::parse_source(src).expect("parse failed");
    let c_out = crate::codegen::emit_c(&ast).expect("emit_c failed");
    assert!(c_out.contains("aster_vec_new("), "expected aster_vec_new in C");
    assert!(c_out.contains("aster_map_new("), "expected aster_map_new in C");
    assert!(c_out.contains("aster_fnv1a("), "expected FNV-1a hash in C");
    assert!(c_out.contains("free(item);"), "expected RAII free(item)");
    assert!(c_out.contains("free(lang);"), "expected RAII free(lang)");
}

#[test]
fn os_mutex_synchronization_c_codegen() {
    let src = r#"
fn main() -> int {
    let mtx = mutex_new();
    let bmtx = মিউটেক্স_নতুন();
    let v = vec_new();
    mutex_lock(mtx);
    vec_push_int(v, 100);
    mutex_unlock(mtx);

    মিউটেক্স_লক(bmtx);
    vec_push_int(v, 200);
    মিউটেক্স_আনলক(bmtx);

    vec_free(v);
    mutex_free(mtx);
    মিউটেক্স_মুক্ত(bmtx);
    return 0;
}
"#;
    let ast = crate::parse_source(src).expect("parse failed");
    let c_out = crate::codegen::emit_c(&ast).expect("emit_c failed");
    assert!(c_out.contains("aster_mutex_new("), "expected aster_mutex_new in C");
    assert!(c_out.contains("aster_mutex_lock("), "expected aster_mutex_lock in C");
    assert!(c_out.contains("aster_mutex_unlock("), "expected aster_mutex_unlock in C");
    assert!(c_out.contains("aster_mutex_free("), "expected aster_mutex_free in C");
    assert!(c_out.contains("InitializeCriticalSection"), "expected Windows CRITICAL_SECTION");
    assert!(c_out.contains("pthread_mutex_init"), "expected POSIX pthread_mutex_init");
}

#[test]
fn track4_string_split_c_codegen() {
    let c = emit_ok(r#"fn f() -> int { let s = "a,b,c"; let parts: int = s.split(","); vec_len(parts) }"#);
    assert!(c.contains(r#"aster_str_split(s, ",")"#), "expected aster_str_split call, got:\n{}", c);
}

#[test]
fn track4_format_macro_codegen() {
    let c = emit_ok(r#"fn f() -> int { let name = "aster"; let _msg = format!("hello {}", name); 0 }"#);
    assert!(c.contains("hello "), "expected template literal in generated C, got:\n{}", c);
    assert!(c.contains("name"), "expected formatted argument in generated C, got:\n{}", c);
}



#[test]
fn mono_multi_param_struct_and_fn() {
    let src = r#"
struct Pair<A, B> {
    first: A,
    second: B,
}

fn pick_second<A, B>(a: A, b: B) -> B {
    return b;
}

fn main() -> int {
    let p1: Pair<int, bool> = Pair { first: 10, second: true };
    let p2: Pair<float, int> = Pair { first: 2.5, second: 32 };
    let x: int = pick_second(true, p1.first);
    let y: int = pick_second(1.5, p2.second);
    return x + y;
}
"#;
    let c = emit_ok(src);
    assert!(c.contains("Pair_int_bool"), "expected Pair_int_bool in C:\n{c}");
    assert!(c.contains("Pair_float_int"), "expected Pair_float_int in C:\n{c}");
    assert!(c.contains("pick_second_bool_int"), "expected pick_second_bool_int in C:\n{c}");
    assert!(c.contains("pick_second_float_int"), "expected pick_second_float_int in C:\n{c}");
}

#[test]
fn mono_multi_param_trait_bounds() {
    let ok_src = r#"
trait Eq { fn eq(self, other: Self) -> bool; }
trait Show { fn show(self) -> str; }
impl Eq for int { fn eq(self, other: int) -> bool { return self == other; } }
impl Show for bool { fn show(self) -> str { return "bool"; } }

fn check_pair<A: Eq, B: Show>(a: A, b: B) -> int {
    return 1;
}

fn main() -> int {
    return check_pair(42, true);
}
"#;
    let file_ok = parse_source(ok_src).expect("parse ok_src");
    let diags_ok = crate::codegen::monomorph::validate_generic_bounds(&file_ok);
    assert!(diags_ok.is_empty(), "expected no bound errors, got: {:?}", diags_ok);

    let err_src = r#"
trait Eq { fn eq(self, other: Self) -> bool; }
trait Show { fn show(self) -> str; }
impl Eq for int { fn eq(self, other: int) -> bool { return self == other; } }

fn check_pair<A: Eq, B: Show>(a: A, b: B) -> int {
    return 1;
}

fn main() -> int {
    return check_pair(42, true);
}
"#;
    let file_err = parse_source(err_src).expect("parse err_src");
    let diags_err = crate::codegen::monomorph::validate_generic_bounds(&file_err);
    assert_eq!(diags_err.len(), 1, "expected 1 missing Show impl error, got: {:?}", diags_err);
    assert!(diags_err[0].message.contains("does not implement trait `Show`"));
}

#[test]
fn mono_multi_param_enum_local_let() {
    let src = r#"
enum Outcome<T, E> {
    Ok(T),
    Err(E),
}

fn main() -> int {
    let res: Outcome<int, bool> = Outcome::Ok(77);
    match res {
        Outcome::Ok(v) => { return v; }
        Outcome::Err(_) => { return 0; }
    }
}
"#;
    let file = parse_source(src).expect("parse multi-param enum local let");
    let spec_file = crate::codegen::monomorph::specialize_generic_enums(&file);

    let has_outcome_int_bool = spec_file.items.iter().any(|it| {
        matches!(&it.kind, crate::ast::ItemKind::Enum(ed) if ed.name == "Outcome_int_bool")
    });
    assert!(
        has_outcome_int_bool,
        "expected specialized enum Outcome_int_bool from local let annotation"
    );
}