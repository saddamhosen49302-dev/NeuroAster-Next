# LLM Code Generation Evaluation — Qwen2.5-Coder:3b + RAG

Date: 2026-11-15 17:44
Commit: 9c70b7f
Model: qwen2.5-coder:3b (1.9 GB, Ollama, CPU inference)
RAG: chromadb + ONNX MiniLM embedder, 1500+ .ast examples indexed

## Result: 8/10 PASS (80%)

| # | Task | Status | Output |
|---|---|---|---|
| 1 | Generic fn id<T> | PASS | 7 |
| 2 | Trait Show + impl | PASS | 42 |
| 3 | Enum Result + match | PASS | 2200, 5, -1, 2201 |
| 4 | Nested structs | PASS | 10, 20, 30, 40 |
| 5 | extern "C" puts | PASS | hello |
| 6 | f32 array sum | PASS | 15.000000 |
| 7 | ? operator on Result | FAIL | hallucinated `rand::random` |
| 8 | if-else expression | PASS | (correct, no output expected) |
| 9 | while + break | PASS | 0,1,2,3,4 |
| 10 | Multi-function program | FAIL | prose + code, fence strip failed |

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
