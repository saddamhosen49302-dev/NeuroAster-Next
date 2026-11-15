
# Feature x Backend Matrix v2 (corrected)
Date: 2026-11-15 06:32
HEAD: 098076e


## Matrix (45 features x 7 backends = 315 cells)

| feature | host | wasm | avr | plc-st | verilog | llvm | bare |
|---|---|---|---|---|---|---|---|
| neg | PASS | PASS | PASS | PASS | PASS | PASS | PASS | 
| not | PASS | PASS | PASS | PASS | PASS | PASS | PASS | 
| bitnot | PASS | UNSUP | PASS | PASS | PASS | UNSUP | PASS | 
| deref | PASS | UNSUP | PASS | PASS | PASS | UNSUP | PASS | 
| ref_mut | PASS | UNSUP | PASS | PASS | PASS | UNSUP | PASS | 
| add | PASS | PASS | PASS | PASS | PASS | PASS | PASS | 
| sub | PASS | PASS | PASS | PASS | PASS | PASS | PASS | 
| mul | PASS | PASS | PASS | PASS | PASS | PASS | PASS | 
| div | PASS | PASS | PASS | PASS | PASS | PASS | PASS | 
| mod | PASS | UNSUP | PASS | PASS | PASS | PASS | PASS | 
| cmp_eq | PASS | PASS | PASS | PASS | PASS | PASS | PASS | 
| cmp_lt | PASS | PASS | PASS | PASS | PASS | PASS | PASS | 
| and | PASS | UNSUP | PASS | PASS | PASS | PASS | PASS | 
| or | PASS | UNSUP | PASS | PASS | PASS | PASS | PASS | 
| bitand | PASS | UNSUP | PASS | PASS | PASS | PASS | PASS | 
| bitor | PASS | UNSUP | PASS | PASS | PASS | PASS | PASS | 
| bitxor | PASS | UNSUP | PASS | PASS | PASS | PASS | PASS | 
| shl | PASS | UNSUP | PASS | PASS | PASS | PASS | PASS | 
| shr | PASS | UNSUP | PASS | PASS | PASS | PASS | PASS | 
| if_expr | PASS | PASS | UNSUP | UNSUP | PASS | UNSUP | PASS | 
| while | PASS | PASS | PASS | PASS | PASS | PASS | PASS | 
| fn_call | PASS | PASS | PASS | PASS | PASS | PASS | PASS | 
| struct_def | PASS | PASS | PASS | PASS | PASS | UNSUP | PASS | 
| enum_def | PASS | PASS | PASS | PASS | PASS | UNSUP | PASS | 
| match_val | PASS | UNSUP | PASS | PASS | PASS | UNSUP | PASS | 
| generic_fn | PASS | PASS | PASS | PASS | PASS | PASS | PASS | 
| generic_st | PASS | PASS | PASS | PASS | PASS | UNSUP | PASS | 
| trait_impl | PASS | ERR | PASS | ERR | PASS | ERR | PASS | 
| trait_bound | PASS | ERR | ERR | ERR | PASS | ERR | PASS | 
| question_op | PASS | UNSUP | UNSUP | UNSUP | PASS | UNSUP | PASS | 
| array | PASS | PASS | PASS | PASS | PASS | UNSUP | PASS | 
| typed_arr | PASS | PASS | PASS | PASS | PASS | UNSUP | PASS | 
| string_lit | PASS | PASS | PASS | PASS | PASS | PASS | PASS | 
| float_lit | PASS | PASS | PASS | PASS | PASS | UNSUP | PASS | 
| f32_type | PASS | PASS | PASS | PASS | PASS | UNSUP | PASS | 
| as_cast | PASS | UNSUP | UNSUP | UNSUP | PASS | UNSUP | PASS | 
| closure | PASS | UNSUP | UNSUP | UNSUP | PASS | UNSUP | PASS | 
| tuple_destr | ERR | ERR | ERR | ERR | ERR | ERR | ERR | 
| for_loop | ERR | ERR | ERR | ERR | ERR | ERR | ERR | 
| format_mac | ERR | ERR | ERR | ERR | ERR | ERR | ERR | 
| str_method | ERR | ERR | ERR | ERR | ERR | ERR | ERR | 
| mod_system | ERR | ERR | ERR | ERR | ERR | ERR | ERR | 
| async_await | PASS | UNSUP | UNSUP | UNSUP | PASS | UNSUP | PASS | 
| extern_c | PASS | PASS | PASS | PASS | PASS | PASS | PASS | 
| const_ptr | PASS | PASS | PASS | PASS | PASS | PASS | PASS | 

## Per-backend PASS summary

| backend | PASS | UNSUP | ERR | PANIC | FAIL | % PASS |
|---|---|---|---|---|---|---|
| host | 40 | 0 | 5 | 0 | 0 | 88.9% |
| wasm | 22 | 16 | 7 | 0 | 0 | 48.9% |
| avr | 34 | 5 | 6 | 0 | 0 | 75.6% |
| plc-st | 33 | 5 | 7 | 0 | 0 | 73.3% |
| verilog | 40 | 0 | 5 | 0 | 0 | 88.9% |
| llvm | 22 | 16 | 7 | 0 | 0 | 48.9% |
| bare | 40 | 0 | 5 | 0 | 0 | 88.9% |
