# Iterator Methods — Backend Matrix

**Current:** 13 methods, 7/7 backends (all PASS)

| Method | Type | host | wasm | avr | plc-st | verilog | llvm | bare |
|---|---|---|---|---|---|---|---|---|
| .len() | const | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| .count() | const | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| .is_empty() | const | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| .sum() | unroll | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| .product() | unroll | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| .min() | unroll | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| .max() | unroll | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| .first() | unroll | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| .last() | unroll | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| .contains(x) | unroll | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| .index_of(x) | unroll | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| .any(closure) | subst | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| .all(closure) | subst | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |

## How it works

- **const methods** (`.len`, `.count`, `.is_empty`): parser rewrites to `Lit::Int(N)` / `Lit::Bool(N==0)` — no codegen needed
- **unroll methods** (`.sum`, `.product`, `.min`, `.max`, `.first`, `.last`): parser unrolls to N-term expression
- **contains/index_of**: parser unrolls to OR chain / if-expr chain, with argument expression
- **any/all**: parser substitutes closure body inline (param → `v[i]`), then OR/AND chain

**Why 7/7 now:** LLVM gained `ExprKind::Array` + `ExprKind::Index` codegen (alpha.58). Prior 6/7 was because LLVM only had Index in `collect_free_vars`, not `emit_expr`.

## Deferred (need larger features)

| Method | Blocker |
|---|---|
| `.map(f)` | Needs array return type + closure trait |
| `.filter(f)` | Needs array return type |
| `.fold(init, f)` | Needs 2-arg closure + array return |
| `.collect()` | Needs array return type |
| `.find(f)` | Needs Option<T> type |
| Vec<T> iteration | Needs runtime-length tracking |
