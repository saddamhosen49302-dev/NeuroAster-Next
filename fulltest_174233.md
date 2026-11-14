

## 0. Environment
date: 2026-11-14 17:42:33
head: aaed8f1

## 1. Build
RESULT: PASS
cargo.exe : warning: unreachable pattern
At line:12 char:13
+ $buildOut = & cargo build --release -p asterc 2>&1 | Out-String
+             ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
    + CategoryInfo          : NotSpecified: (warning: unreachable pattern:String) [], RemoteException
    + FullyQualifiedErrorId : NativeCommandError
 
    --> compiler\src\codegen\c.rs:3743:17
     |
3742 |                 UnOp::BitNot => self.infer_ty(expr),
     |                 ------------ matches all the relevant values
3743 |                 UnOp::BitNot => self.infer_ty(expr),
     |                 ^^^^^^^^^^^^ no value can reach this
     |
     = note: `#[warn(unreachable_patterns)]` (part of `#[warn(unused)]`) on by default

warning: unreachable pattern
    --> compiler\src\codegen\c.rs:3744:17
     |
3742 |                 UnOp::BitNot => self.infer_ty(expr),
     |                 ------------ matches all the relevant values
3743 |                 UnOp::BitNot => self.infer_ty(expr),
3744 |                 UnOp::BitNot => self.infer_ty(expr),
     |                 ^^^^^^^^^^^^ no value can reach this

warning: unreachable pattern
    --> compiler\src\codegen\c.rs:3901:9
     |
3900 |         UnOp::BitNot => "~",
     |         ------------ matches all the relevant values
3901 |         UnOp::BitNot => "~",
     |         ^^^^^^^^^^^^ no value can reach this

warning: unreachable pattern
    --> compiler\src\codegen\c.rs:3902:9
     |
3900 |         UnOp::BitNot => "~",
     |         ------------ matches all the relevant values
3901 |         UnOp::BitNot => "~",
3902 |         UnOp::BitNot => "~",
     |         ^^^^^^^^^^^^ no value can reach this

warning: unreachable pattern
   --> compiler\src\codegen\plc_st.rs:900:21
    |
900 |                     _ => {
    |                     ^ no value can reach this
    |
note: multiple earlier patterns match some of the same values
   --> compiler\src\codegen\plc_st.rs:900:21
    |
891 |                     BinOp::BitAnd | BinOp::And => "AND",
    |                     -------------------------- matches some of the same values
892 |                     BinOp::BitOr | BinOp::Or => "OR",
    |                     ------------------------ matches some of the same values
893 |                     BinOp::BitXor => "XOR",
    |                     ------------- matches some of the same values
894 |                     BinOp::Add => "+", BinOp::Sub => "-",
    |                     ---------- matches some of the same values
...
900 |                     _ => {
    |                     ^ ...and 12 other patterns collectively make this unreachable

warning: unreachable pattern
  --> compiler\src\parser\expr.rs:82:13
   |
77 |             TokenKind::Tilde => {
   |             ---------------- matches all the relevant values
...
82 |             TokenKind::Tilde => {
   |             ^^^^^^^^^^^^^^^^ no value can reach this

warning: unreachable pattern
  --> compiler\src\parser\expr.rs:87:13
   |
77 |             TokenKind::Tilde => {
   |             ---------------- matches all the relevant values
...
87 |             TokenKind::Tilde => {
   |             ^^^^^^^^^^^^^^^^ no value can reach this

warning: unreachable pattern
    --> compiler\src\sema\checker.rs:2588:13
     |
2587 |             UnOp::BitNot => t,
     |             ------------ matches all the relevant values
2588 |             UnOp::BitNot => t,
     |             ^^^^^^^^^^^^ no value can reach this

warning: unreachable pattern
    --> compiler\src\sema\checker.rs:2589:13
     |
2587 |             UnOp::BitNot => t,
     |             ------------ matches all the relevant values
2588 |             UnOp::BitNot => t,
2589 |             UnOp::BitNot => t,
     |             ^^^^^^^^^^^^ no value can reach this

warning: unreachable pattern
   --> compiler\src\format.rs:656:9
    |
655 |         UnOp::BitNot => "~",
    |         ------------ matches all the relevant values
656 |         UnOp::BitNot => "~",
    |         ^^^^^^^^^^^^ no value can reach this

warning: unreachable pattern
   --> compiler\src\format.rs:657:9
    |
655 |         UnOp::BitNot => "~",
    |         ------------ matches all the relevant values
656 |         UnOp::BitNot => "~",
657 |         UnOp::BitNot => "~",
    |         ^^^^^^^^^^^^ no value can reach this

warning: `aster_compiler` (lib) generated 11 warnings
    Finished `release` profile [optimized] target(s) in 0.07s


## 2. Test suites (summaries only)

### lib
```

running 636 tests
....................................................................................... 87/636
....................................................................................... 174/636
....................................................................................... 261/636
....... 268/636
lexer::tests::error_on_unknown_char --- FAILED
....................................................................................... 356/636
......................................................... 413/636
sema::tests::disjoint_field_mut_refs_no_conflict --- FAILED
....................................................................................... 501/636
.... 505/636
sema::tests::nested_disjoint_field_refs_ok --- FAILED
........................i.i............................................................ 593/636
...........................................
failures:

---- lexer::tests::error_on_unknown_char stdout ----

thread 'lexer::tests::error_on_unknown_char' (9700) panicked at compiler\src\lexer\tests.rs:302:5:
assertion failed: matches!(one("#"), TokenKind::Error(_))
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- sema::tests::disjoint_field_mut_refs_no_conflict stdout ----

thread 'sema::tests::disjoint_field_mut_refs_no_conflict' (11116) panicked at compiler\src\sema\tests.rs:3411:5:
disjoint field &mut should sema-pass: Some(["cannot use `p` because it was mutably borrowed"])

---- sema::tests::nested_disjoint_field_refs_ok stdout ----

thread 'sema::tests::nested_disjoint_field_refs_ok' (6948) panicked at compiler\src\sema\tests.rs:3449:5:
nested disjoint &mut o.inner.x + &mut o.inner.y should sema-pass: Some(["cannot use `o` because it was mutably borrowed"])


failures:
    lexer::tests::error_on_unknown_char
    sema::tests::disjoint_field_mut_refs_no_conflict
    sema::tests::nested_disjoint_field_refs_ok

test result: FAILED. 631 passed; 3 failed; 2 ignored; 0 measured; 0 filtered out; finished in 2.89s


```

### e2e
```

running 37 tests
.....................................
test result: ok. 37 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s


```

### lsp
```

running 24 tests
........................
test result: ok. 24 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s


```

### asterpkg
```

running 9 tests
.........
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s


running 6 tests
......
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.80s


```

## 3. Smoke tests
RESULT: PASS
PASS: 57  FAIL: 1

## 4. Compile every cookbook example (host backend)
PASS  01_hello.ast
PASS  02_functions.ast
PASS  03_structs.ast
PASS  04_methods.ast
PASS  05_traits.ast
PASS  06_generic_fn.ast
PASS  07_generic_struct.ast
PASS  08_control_flow.ast
PASS  09_while.ast
PASS  10_trait_bound.ast
total: 10 / pass: 10

## 5. Compile every ML example (host backend)
PASS  calculator.ast
PASS  cnn_inference.ast
PASS  cnn_maxpool_aster.ast
PASS  cnn_maxpool_int8.ast
PASS  cnn_maxpool_int8_pure.ast
PASS  cnn_multi_aster.ast
PASS  cnn_small_aster.ast
PASS  snn_lif.ast
PASS  snn_lif_mcu.ast
PASS  snn_verilog_layer.ast
PASS  stm32f4_blink_hal.ast
PASS  stm32f4_uart_echo.ast
PASS  xor_from_onnx.ast
PASS  xor_from_onnx_mcu.ast
PASS  xor_from_onnx_wasm.ast
PASS  xor_nn.ast

## 6. Backend matrix (all 7 targets)
PASS  host
PASS  wasm
PASS  avr
PASS  plc-st
PASS  verilog
PASS  llvm
FAIL  stm32f4

## 7. Feature claims vs reality
FAIL (not impl)  const_ptr
FAIL (not impl)  generic_struct
PASS (works)  as_cast
FAIL (not impl)  iterator
PASS (works)  closure
FAIL (not impl)  tuple_destructure
FAIL (not impl)  enum_generic
FAIL (not impl)  struct_destructure
FAIL (not impl)  format_macro
PASS (works)  generic_fn
PASS (works)  stack_array
FAIL (not impl)  mod_multi
PASS (works)  trait_impl
FAIL (not impl)  string_method
PASS (works)  f32_type
PASS (works)  typed_array

## 8. Ignored tests
test result: FAILED. 0 passed; 2 failed; 0 ignored; 0 measured; 634 filtered out; finished in 0.02s

## 9. Source stats (top 20 files)
  3882  compiler\src\codegen\c.rs
  3381  compiler\src\sema\tests.rs
  2819  compiler\src\sema\checker.rs
  1744  compiler\src\codegen\tests.rs
  1438  compiler\src\codegen\monomorph.rs
  1210  compiler\src\codegen\wasm.rs
   953  compiler\src\codegen\plc_st.rs
   947  compiler\src\codegen\avr.rs
   811  compiler\src\parser\decl.rs
   710  compiler\src\format.rs
   681  compiler\src\codegen\verilog.rs
   560  compiler\src\lexer\tokenizer.rs
   507  compiler\src\symbols.rs
   494  compiler\src\parser\expr.rs
   477  compiler\src\parser\tests.rs
   457  compiler\src\parser\mod.rs
   374  compiler\src\codegen\llvm_text.rs
   299  compiler\src\lexer\tests.rs
   292  compiler\src\parser\hw.rs
   289  compiler\src\parser\stmt.rs

## 10. Warnings in release build
warning: unreachable pattern
warning: unreachable pattern
warning: unreachable pattern
warning: unreachable pattern
warning: unreachable pattern
warning: unreachable pattern
warning: unreachable pattern
warning: unreachable pattern
warning: unreachable pattern
warning: unreachable pattern
warning: unreachable pattern
warning: `aster_compiler` (lib) generated 11 warnings

## 11. Production unwraps
asterpkg/src/dep_graph.rs:137:        std::fs::write(path, content).unwrap();
asterpkg/src/dep_graph.rs:143:        std::fs::create_dir_all(&d).unwrap();
asterpkg/src/dep_graph.rs:151:        let m = manifest::parse_file(&root.join("aster.toml")).unwrap();
asterpkg/src/dep_graph.rs:152:        let g = resolve(&m, &root).unwrap();
asterpkg/src/dep_graph.rs:164:        let m = manifest::parse_file(&root.join("aster.toml")).unwrap();
asterpkg/src/dep_graph.rs:165:        let g = resolve(&m, &root).unwrap();
asterpkg/src/dep_graph.rs:180:        let m = manifest::parse_file(&root.join("aster.toml")).unwrap();
asterpkg/src/dep_graph.rs:181:        let g = resolve(&m, &root).unwrap();
asterpkg/src/dep_graph.rs:194:        let m = manifest::parse_file(&root.join("aster.toml")).unwrap();
asterpkg/src/dep_graph.rs:207:        let m = manifest::parse_file(&root.join("aster.toml")).unwrap();
asterpkg/src/registry.rs:138:    Ok(sorted.into_iter().next().unwrap())
asterpkg/src/scaffold.rs:10:    let first = name.chars().next().unwrap();
compiler/src/codegen/plc_st.rs:511:                format!("%{}X{}", rest.chars().next().unwrap(), &rest[1..])
compiler/src/loader.rs:169:        fs::create_dir_all(&dir).unwrap();
compiler/src/loader.rs:176:        fs::write(dir.join("main.ast"), "mod helper; fn main() -> int { return 0; }").unwrap();
compiler/src/loader.rs:177:        fs::write(dir.join("helper.ast"), "fn helper() -> int { return 1; }").unwrap();
compiler/src/loader.rs:178:        let main_src = fs::read_to_string(dir.join("main.ast")).unwrap();
compiler/src/loader.rs:192:        fs::write(dir.join("main.ast"), "mod nope; fn main() -> int { return 0; }").unwrap();
compiler/src/loader.rs:193:        let main_src = fs::read_to_string(dir.join("main.ast")).unwrap();
compiler/src/loader.rs:202:        fs::write(dir.join("main.ast"), "mod a; fn main() -> int { return 0; }").unwrap();
compiler/src/loader.rs:203:        fs::write(dir.join("a.ast"), "mod b; fn a() -> int { return 0; }").unwrap();
compiler/src/loader.rs:204:        fs::write(dir.join("b.ast"), "mod a; fn b() -> int { return 0; }").unwrap();
compiler/src/loader.rs:205:        let main_src = fs::read_to_string(dir.join("main.ast")).unwrap();
compiler/src/loader.rs:214:        fs::write(dir.join("main.ast"), "mod a; fn main() -> int { return 0; }").unwrap();
compiler/src/loader.rs:215:        fs::write(dir.join("a.ast"), "mod b; fn a() -> int { return 0; }").unwrap();
compiler/src/loader.rs:216:        fs::write(dir.join("b.ast"), "fn b() -> int { return 0; }").unwrap();
compiler/src/loader.rs:217:        let main_src = fs::read_to_string(dir.join("main.ast")).unwrap();
compiler/src/loader.rs:233:    fs::create_dir_all(&dir).unwrap();
compiler/src/loader.rs:234:    fs::write(dir.join("main.ast"), "mod helper; fn main() -> int { return 0; }").unwrap();
compiler/src/loader.rs:235:    fs::write(dir.join("helper.ast"), "pub fn helper_fn() -> int { return 1; }").unwrap();
compiler/src/loader.rs:236:    let main_src = fs::read_to_string(dir.join("main.ast")).unwrap();
compiler/src/symbols.rs:455:        let x_pos = src.find("return x").unwrap() + 7; // position of `x`
compiler/src/symbols.rs:466:        let r_pos = src.rfind("return r").unwrap() + 7; // position of second `r`
compiler/src/symbols.rs:477:        let a_pos = src.find("return a").unwrap() + 7;
compiler/src/symbols.rs:488:        let x_pos = src.find("return x").unwrap() + 7;
compiler/src/symbols.rs:502:        let x_pos = src.find("return x").unwrap() + 7;
compiler/src/symbols.rs:517:        let r_pos = src.find("return 0").unwrap() + 7;
tools/aster-lsp/src/autocomplete.rs:122:        let offset = s.find("return r").unwrap() + "return r".len();
tools/aster-lsp/src/autocomplete.rs:135:        let offset = s.find("    add\n").unwrap() + "    add".len();
tools/aster-lsp/src/hover.rs:101:        let r = ident_at_offset(s, 5).unwrap();
tools/aster-lsp/src/hover.rs:108:        let r = ident_at_offset(s, 3).unwrap();
tools/aster-lsp/src/hover.rs:115:        assert!(ident_at_offset(s, 1).is_none() || ident_at_offset(s, 1).unwrap().0 != "+");
tools/aster-lsp/src/hover.rs:127:        let add_pos = s.find("add(").unwrap() + 1;
tools/aster-lsp/src/hover.rs:130:        let (md, _, _) = h.unwrap();
tools/aster-lsp/src/hover.rs:137:        let add_call_pos = s.rfind("add").unwrap() + 1;
tools/aster-lsp/src/hover.rs:140:        let (ds, de) = def.unwrap();
tools/aster-lsp/src/signature.rs:109:        let off = src.find("one(5)").unwrap() + 4; // after `(`
tools/aster-lsp/src/signature.rs:112:        let s = sig.unwrap();
tools/aster-lsp/src/signature.rs:120:        let off = src.find("add(1, ").unwrap() + 7 + 1; // after `1, ` = second param
tools/aster-lsp/src/signature.rs:123:        let s = sig.unwrap();
tools/aster-lsp/src/signature.rs:131:        let off = src.find("let x").unwrap() + "let x".len();
tools/aster-lsp/src/signature.rs:139:        let off = src.find("greet()").unwrap() + 6;
tools/aster-lsp/src/signature.rs:142:        assert_eq!(sig.unwrap().active_parameter, Some(0));
tools/aster-lsp/src/signature.rs:149:        let ps = p.unwrap();
