# Array Destructure - Per-Backend Result (v0.1.0-alpha.2)

Verified: 2026-11-15
Test: let arr = [1, 2]; let (a, b) = arr; return a + b;

| backend | status |
|---|---|
| host    | PASS |
| wasm    | PASS |
| avr     | PASS |
| plc-st  | PASS |
| verilog | PASS |
| bare    | PASS |
| llvm    | UNSUP (LLVM backend stub, 374 LOC) |

**6/7 backends PASS** (LLVM UNSUP as documented).
Tuple *literals* `(1, 2)` remain unsupported; use array literals `[1, 2]`.
This is desugar-based: `let (a, b) = arr;` -> `let a = arr[0]; let b = arr[1];`
