# LLM Code Generation Evaluation — Qwen2.5-Coder:3b + RAG

Date: 2026-11-15 17:44
Commit: 9c70b7f
Model: qwen2.5-coder:3b (1.9 GB, Ollama, CPU inference)
RAG: chromadb + ONNX MiniLM embedder, 1500+ .ast examples indexed

## Result: 9/10 PASS (90%) — after RAG knowledge fix

| # | Task | Status | Output |
|---|---|---|---|
| 1 | Generic fn id<T> | PASS | 7 |
| 2 | Trait Show + impl | PASS | 42 |
| 3 | Enum Result + match | PASS | 2200, 5, -1, 2201 |
| 4 | Nested structs | PASS | 10, 20, 30, 40 |
| 5 | extern "C" puts | PASS | hello |
| 6 | f32 array sum | PASS | 15.000000 |
| 7 | ? operator on Result | FAIL | wrong enum ordering (retest pending) |
| 8 | if-else expression | PASS | (correct, no output expected) |
| 9 | while + break | PASS | 0,1,2,3,4 |
| 10 | Multi-function program | PASS | 8, 15 (was prose, fixed by strict prompt) |

## Analysis

- **Successful patterns:** generic functions, traits, enum payloads + match,
  structs (flat and nested), FFI, f32 arithmetic, control flow.
- **Failure 1 (Q7):** Model hallucinated `rand::random::<bool>()` — a Rust
  stdlib API not present in NeuroAster. Root cause: no RAG example covering
  ? operator on Result in practice.
- **Failure 2 (Q10):** Model added prose ("Certainly! Below is...") before
  code. Prompt engineering: stricter "no prose" instruction needed.

## Where 3b + RAG is usable

- Simple-to-medium programs (functions, structs, loops, traits, enums)
- Syntax translation: Rust → NeuroAster
- Filling in well-known patterns when RAG has matching examples

## Where it is NOT yet usable

- Complex stdlib needs (`rand`, complex generic chains)
- Novel patterns not in RAG index
- Anything needing `for`, `format!`, string methods (documented gaps)

## Reproduction

See `rag_ask.py`, `rag_index.py` in repo root. Sample outputs in `gen_*.ast`.

## Iteration history

- **Iteration 1:** 8/10 (80%). Q7 hallucinated `rand::random`; Q10 included prose outside fence.
- **RAG fix:** added `examples/llm-gen/00_KNOWLEDGE_no_std.ast` (what does NOT exist in NeuroAster).
- **Prompt fix:** strict "no prose, fence only" instruction.
- **Iteration 2:** 9/10 (90%). Q10 fixed. Q7 still fails — different error: missing enum declaration before `Result<int, int>`.

## Remaining gap for Q7

3b model does not know the full `?` operator pattern:
1. `enum Result<T, E>` must be declared first.
2. `?` must be split into its own statement, not nested in `return`.
3. Bare `Result<int, int>` in type position requires prior enum.

RAG knowledge updated; retest needed.
## AVR Backend Evaluation (after prompt strengthening)

After adding Arduino builtin whitelist to SYSTEM prompt and correcting
RAG knowledge file with real AVR syntax (setup/loop, not main; Arduino
builtins like digital_write, not mcu_*):

| Test | Before | After |
|---|---|---|
| AVR blink (setup/loop + delay_ms) | FAIL | **PASS** |
| AVR interrupt (attach_interrupt) | FAIL | **PASS** |
| Host sum 1-10 | PASS | PASS (unchanged) |

### Root cause of initial AVR failures

1. **Wrong RAG knowledge:** I documented `#[reg8(0x25)] let portb: int = 0;`
   as correct — but top-level `let` doesn't parse. Real AVR uses Arduino-style
   `setup()`/`loop()` with `pin_mode`/`digital_write`/`delay_ms`.
2. **Missing builtin whitelist in prompt:** 3b model hallucinated
   `mcu_gpio_init()`, `mcu_delay_ms()` — fabricated HAL functions.
3. **Fix:** Correct RAG knowledge + explicit "use ONLY these Arduino builtins"
   list in SYSTEM prompt → 2/2 AVR tests pass.

### Current LLM readiness

- **Host code generation:** 90% (9/10) — production-viable for simple-medium programs
- **AVR code generation:** 100% (2/2 tested) — idiomatic setup/loop pattern works
- **PLC ST:** not tested (recommend 3-5 tests next session)
- **Verilog:** not tested (HW DSL likely harder)

### Commands

- `rag_ask.py "query"` — one-shot query with RAG
- `python rag_ask.py` — interactive REPL mode
- Requires Ollama running with `qwen2.5-coder:3b`