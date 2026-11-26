# Match on WASM — investigation notes (2026-11-26)

## Finding
Match with return-arms (\match x { 5 => return 1, _ => return 0 }\) fails on WASM
with 'wat2wasm: type mismatch in implicit return, expected [i64] but got []'.

## Root cause
- Parser wraps \=> return e\ into ExprKind::Block { stmts: [Return], tail: None }
- WASM emit_match_chain emits if/else with the arm body as result expression
- Each Return diverges (no value left on stack)
- After if/else, WAT expects i64 for main's result type -> type mismatch

## What DOESN'T fix it
Adding ExprKind::Block to emit_expr (just calls emit_stmt for each stmt):
- Return emits the 'return' instruction
- But if/else still has no result value
- WAT type checker rejects

## Proper fix (next session, 1-2 hrs)
1. Detect diverging match (all arms return/panic/break)
2. Emit 'if cond { return ... } else { return ... }' pattern with no
   if/else result value
3. If needed, follow chain with 'unreachable' to satisfy type checker
4. Mirrors C backend's arm_body_is_statement_like + emit_match_diverging

## Current status (alpha.11)
- match on WASM: FAILS (return arms)
- match as value (let y = match x { 5 => 1, _ => 0 }): PASSES on WASM
- 6/7 backends for the return-match case (llvm fails as stub)

## Cross-backend match
host/avr/plc-st/verilog/bare: PASS
wasm: FAIL (needs diverging emitter)
llvm: FAIL (stub)
