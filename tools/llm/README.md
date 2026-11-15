# NeuroAster Modelfile (Ollama)

Custom Ollama model with NeuroAster syntax rules baked into system prompt.

## Build

    ollama create neuroaster-coder -f tools/llm/Modelfile

## Use

    ollama run neuroaster-coder "write a NeuroAster program that sums 1 to 10"

## Quality - honest assessment

**NOT production-ready.** Tested on 5 queries: 0/5 compiled.

Why: 3b model has overwhelming Rust bias. A short system prompt cannot
override billions of lines of Rust/C++ training data.

Common failures:
- Uses `println!`, `print_string`, `format!` (Rust idioms)
- Hallucinates: `print()`, `read_int()`, `stdin.read()`, `parse::<int>()`
- AVR: uses `OUTPUT`/`HIGH`/`LOW` constants instead of `"out"`/`1`/`0`
- AVR: adds `main()` when setup/loop is correct
- Adds explanatory prose around code

## What actually works

**RAG** (`python rag_ask.py "..."` in repo root):
- 9/10 host queries compile (90%)
- 2/2 AVR queries compile (100%)
- Slower (~45s per query) but reliable

The RAG pipeline injects 5 real `.ast` examples per query. This works;
the Modelfile alone does not.

## Recommendation

- Best quality: use `rag_ask.py`
- Quick draft: Modelfile is faster but expect to fix Rust idioms
- Production: consider Groq API (Qwen2.5-Coder-32B, free tier) with RAG

Modelfile kept for reproducibility/experimentation, not as recommended workflow.
