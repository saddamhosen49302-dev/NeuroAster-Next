# NeuroAster Project Index

**Status: v0.1.0-alpha, local-only**
**Backup: C:\backup\aster.git**

## Quick state check

    cd C:\Users\hp\NeuroAster-Next
    git log --oneline -1
    git status --short
    git tag
    git remote -v
    asterpkg search

## Layout

| Path | What |
|------|------|
| compiler/ | Rust compiler (7 codegen backends) |
| tools/asterc/ | CLI compiler driver |
| tools/aster-lsp/ | Language server |
| asterpkg/ | Package manager |
| packages/aster-ml/ | First published package |
| stdlib/ | Core stdlib (.a archives) |
| tools/mcu-stm32f4/ | STM32F4 bare-metal |
| examples/ | ONNX, NN, SNN, CNN, STM32 |
| smoke_tests/ | 121 tests (56 automated) |
| bench/ | 100 microbenchmarks |
| docs/ | Design + benchmark reports |

## Known gaps

**Missing language features:** iterators (for x in v), string methods (.len/.split/.trim), format! macro, mod multi-file (asterpkg strips mod/use), tuple destructure, closures, generic methods, associated types, HRTB, covariance

**Ecosystem:** 0 published packages (aster-ml local-only), 1 contributor

**Infra:** real STM32 flash not tested (needs OpenOCD+board), 94 orphan smoke tests, Android/Linux not in CI

## Test status

| Suite | Count |
|---|---|
| Lib | 634 pass + 2 ignored |
| E2E | 37 pass |
| LSP | 24 pass |
| asterpkg | 15 pass |
| Smoke | 56/56 |
| Warnings | 0 |
| Production unwrap | 0 |

## Benchmarks (zig cc -O3)

| Metric | Value |
|---|---|
| Aster vs C | 0.98x |
| Aster vs Rust | 1.06x |
| Aster faster than Rust | 17/99 |
| Aster faster than C | 6/99 |

Report: docs/benchmark_2026.md
CSV: bench/_run/bench_zigcc.csv

## Known gaps

**Missing language features:** iterators (for x in v), string methods (.len/.split/.trim), format! macro, mod multi-file (asterpkg strips mod/use), tuple destructure, closures, generic methods, associated types, HRTB, covariance

**Ecosystem:** 0 published packages (aster-ml local-only), 1 contributor

**Infra:** real STM32 flash not tested (needs OpenOCD+board), 94 orphan smoke tests, Android/Linux not in CI

## Test status

| Suite | Count |
|---|---|
| Lib | 634 pass + 2 ignored |
| E2E | 37 pass |
| LSP | 24 pass |
| asterpkg | 15 pass |
| Smoke | 56/56 |
| Warnings | 0 |
| Production unwrap | 0 |

## Benchmarks (zig cc -O3)

| Metric | Value |
|---|---|
| Aster vs C | 0.98x |
| Aster vs Rust | 1.06x |
| Aster faster than Rust | 17/99 |
| Aster faster than C | 6/99 |

Report: docs/benchmark_2026.md
CSV: bench/_run/bench_zigcc.csv

## Backup

| What | Where |
|---|---|
| Git bare | C:\backup\aster.git |
| Working tree | C:\Users\hp\NeuroAster-Next |
| Registry | C:\Users\hp\.asterpkg\registry\ |
| Tag | v0.1.0-alpha |

Restore: git clone C:\backup\aster.git C:\Users\hp\NeuroAster-Restored

## Recent commits

| Commit | Work |
|---|---|
| 417e6e9 | aster-ml v0.1.0 |
| 6cf1418 | asterpkg strips mod/use |
| 6aadcf9 | ONNX → WASM |
| b8c9d97 | WASM f64 ops |
| 085387c | ONNX → STM32F4 .elf |
| b461123 | ONNX transpiler |
| e456a21 | CNN inference |
| dd0752f | XOR NN |
| 59b0de6 | Match-as-value fix |
| bb031af | ? operator fix |

## Find things

| Looking for | Check |
|---|---|
| Capabilities | This file + README.md + smoke_tests/ |
| Tests | cargo test --lib, smoke.ps1 |
| Examples | examples/ + smoke_tests/ |
| Internals | compiler/src/ + docs/ |
| History | git log --oneline |
| Backup status | git log -1 vs git --git-dir=C:\backup\aster.git log -1 |

## Next session candidates

| Task | Effort |
|---|---|
| Iterators, string methods, format! | 1-2 weeks |
| Real STM32 flash (needs board) | 30 min |
| GitHub publish | 30 min |
| ONNX Conv/ReLU/MaxPool | 1-2 weeks |
| Real mod support | 1 week |
| Doc book | 2-3 weeks |

*Update this file when project changes.*
