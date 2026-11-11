
# Generic Enum Specialization — B.1 Design

**Status:** pending implementation (B.0 shipped at `d7d30b9`)
**Target test:** `smoke_tests/115_result_enum.ast`
**Estimate:** ~200 lines, 3-5 hr across 2-3 sessions

## Goal

Make `enum Result<T, E> { Ok(T), Err(E) }` usable end-to-end:
`fn safe_div(...) -> Result<int, string>` returning `Result::Ok(a/b)` /
`Result::Err("...")`, matched with `Result::Ok(v) => print_int(v)`.

## Current state (B.0)

Test 115 produces 5 errors:
1-2. `qualified types are not yet supported` at return type (line 6)
3. `Result::Err payload type mismatch: expected E, got string` (line 7)
4. `Result::Ok payload type mismatch: expected T, got int` (line 8)
5. `argument 1 has type T, expected int` (line 14, match binding)

## Failed attempt — B.1a (reverted)

Added `specialize_generic_enums` mirroring struct specialization, plus
match-arm compat rule. Result: 5 -> 8 errors. Reverted.

Four distinct sub-problems exposed:

| # | Error | Root cause |
|---|---|---|
| 1 | `unknown type 'Result_int_string'` | Specialization appended to file.items; sema pass-1 fn-sig check runs BEFORE enum registration |
| 2 | `return type mismatch: got Result` | Constructor `Result::Ok(x)` yields `Enum("Result")`, not contextualized to specialization |
| 3 | `match must be exhaustive` | Exhaustiveness on `Result_int_string` scrutinee; arms name `Result::Ok` — needs prefix match |
| 4 | `argument 1 has type T, expected int` | Pattern bind `Ok(v)` uses `enum_payloads["Result"]["Ok"] = [Generic("T")]`, needs `["Result_int_string"]["Ok"] = [Int]` |

## Correct design

Pre-sema rewrite (mirror structs, but **prepend** specializations so
registration order is correct):

1. `specialize_generic_enums(file) -> File` — prepend specialized EnumDef
2. Rewrite fn-signature types: `Path(["Result","int","string"])` -> `Path(["Result_int_string"])`
3. Leave constructor calls untouched (`Result::Ok(x)` stays `Path(["Result","Ok"])`)

Sema fixes:

4. Constructor contextualization — in Call with Path(["Result","Ok"]),
   look up `self.expected_ret`. If Enum("Result_int_string"), resolve
   against `enum_payloads["Result_int_string"]["Ok"] = [Int]`.
5. Match binding specialization — scrutinee Enum("Result_int_string"),
   pattern EnumVariant{enum_name:"Result"}, look up specialization
   payloads for binding types.
6. Exhaustiveness prefix match — arms covering `Result::Ok/Err` count
   as covering `Result_int_string::Ok/Err`.

## Test plan (incremental, NOT batched)

| Step | Verify | Expected |
|---|---|---|
| 1 | Add pre-sema enum specialize + prepend | errors: 5 -> 2 (items 3,4 remain) |
| 2 | Constructor contextualization | errors: 2 -> 1 (item 3 gone) |
| 3 | Match binding specialization | errors: 1 -> 0 |
| 4 | Full build + run | 2200 / 5 / -1 / 2201 / exit=0 |
| 5 | Full regression | 620 lib + 37 e2e + 6 asterpkg + calc + Vec_f64 + benchmark all green |

Each step = own commit. Do NOT batch (B.1a failed because it tried all at once).

## Non-goals for B.1

- Concurrent multi-specialization (`Result<int,string>` AND `Result<float,int>`) — B.2
- Recursive generics (`enum Tree<T> { Node(T, Tree<T>) }`) — B.3
- Generic methods on generic enums — deferred
- Trait bounds on enum generics — deferred

## Cross-references

- Slice A (parse): `8d835b6`
- Slice B.0 (sema scope): `d7d30b9`
- Failed B.1a: attempted post-d7d30b9, tree reverted
- 3 codegen bugs closed while this was deferred: `07cd905`, `e40ff4d`, `65bfb5b`

## B.1.3 codegen findings (post-investigation, 2026-11-11)

Original design said "no codegen change needed" — WRONG. Investigation
revealed B.1.3 requires sema + codegen work, ~80-120 lines (not 15).

### Codegen dependencies on base generic enum

1. emit_file enum registration (c.rs ~L471): base `Result<T,E>` calls
   `ty_to_ctype(Generic("T"))`, hits `_ =>` arm, emits `unknown type 'T'`,
   returns CType::Int fallback. No clean base generic enum in codegen.

2. Constructor emission: `Result::Ok(a/b)` in return position emits
   `(Result){...}` struct literal referencing base name. Skip-emit
   without contextual constructor → undefined type error.

3. Pattern binding CType: `Result::Ok(v)` binding uses
   `enum_payloads["Result"]["Ok"]` CTypes = Int-fallback, not
   specialized Int from `Result_int_string`.

### Incremental path (revised)

- **B.1.3a**: sema-only match-arm specialization (prefix compat +
  effective_enum binding). Verified: 0 sema errors, but 2 codegen
  errors (`unknown type 'T'/'E'`) — commit as partial.
- **B.1.3b**: codegen skip-emit base generic enum + contextual
  constructor emission. ~50-80 lines. Test 115 reaches astrc=0.
- **B.1.3c**: pattern binding CType specialization.

Each = own commit, verified independently.

### Design doc correction

Top-section estimate "~200 lines" should be understood as ~200 sema +
~100 codegen across B.1.1-B.1.3c.

## B.1 COMPLETE — 2026-11-11

Test 115 now runs end-to-end: `astrc=0`, `gcc=0`, `2200 / 5 / -1 / 2201`, `run exit=0`.

Shipped:
- B.1.1 (759bfc1): pre-sema enum specialization, prepend + keep original
- B.1.2 (fc4dbfe): constructor contextualization (expected_ret prefix match)
- B.1.3a (31275f9): match-arm prefix compat + effective_enum binding lookup
- B.1.3b: body/pattern rewrite (single_spec_map) + codegen skip base generic enum

Multi-spec detection: single_spec_map only fires when exactly ONE
specialization exists for a base enum name in the file. Multi-spec cases
(Result<int,string> AND Result<float,int>) build `multi_spec` list and are
left ambiguous → those need B.2's per-construction-site typing.

Deferred:
- Multi-spec — B.2
- Recursive generics — B.3
- Generic methods, trait bounds — later

Verified state: 620 lib + 37 e2e tests green, all smoke regressions pass.
