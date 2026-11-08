# WASM Closures — Design Document

**Status:** Planned for Phase 5 (not yet implemented)

**Current behavior:** ExprKind::Closure emits clear error: "closures not yet supported in WASM backend (planned Phase 5)"

## Why closures are hard in WASM MVP

WASM MVP (1.0) does not have first-class function references in the type system. To pass a function as a value you need:

1. A function table: (table N funcref) - array of function pointers
2. An elem section initializing table entries
3. A type section entry for each signature used via call_indirect
4. call_indirect (type $sig_N) at call sites

Closures additionally need environment capture - captured variables must be stored somewhere and passed to the lambda body.

## Design decision (recommended: {fptr, env} struct)

Represent a closure value as an 8-byte heap struct:

- offset 0: i32 fptr (index into closure table)
- offset 8: i32 env (pointer to captured variables block)

### Construct |x| x + captured_y

```wat
; allocate closure struct
i32.const 8
call $bump_malloc
local.set $closure

; store function pointer (table index)
local.get $closure
i32.const <table_idx>
i32.store offset=0
```

### Call c(arg)

```wat
local.get $c
i32.load offset=0    ; fptr
local.get $c
i32.load offset=8    ; env
local.get $arg
call_indirect (type $sig_closure_N)
```

### Module preamble additions

```wat
(type $sig_closure_0 (param i32 i64) (result i64))
(table $closure_table 8 funcref)
(elem (i32.const 0) $lambda_0 $lambda_1 ...)
```

## Implementation steps (Phase 5, estimated 3-4 hr)

| # | Task | Effort |
|---|------|--------|
| 1 | Add type section per closure signature | 30 min |
| 2 | Add table + elem sections | 20 min |
| 3 | Pre-scan AST for closures, assign table indices | 30 min |
| 4 | Emit closure construct (alloc + capture env) | 1 hr |
| 5 | Emit call_indirect at call sites | 1 hr |
| 6 | Extend WasmTy with Closure variant or side map | 30 min |
| 7 | Tests + wat2wasm validation | 30 min |

## Risks

- Module-level changes (table/elem/type all new); a mistake means the whole module fails wat2wasm
- AST pre-scan complexity (nested closures)
- Type inference extension touches infer_ty, ty_to_wasm, everywhere WasmTy is matched
- Testing surface is large (closures interact with fn calls, match, loops, structs)

## Decision pending before Phase 5

- Path A: Implement using {fptr, env} struct design (recommended)
- Path B: Permanently document as out-of-scope
- Path C: Wait for WASM GC proposal + funcref (future, out of MVP)

Recommend: Path A if closures are a real user need; Path B otherwise.
