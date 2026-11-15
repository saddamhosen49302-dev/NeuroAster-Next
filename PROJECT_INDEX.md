# NeuroAster Project Index

**Status: v0.1.0-alpha, local-only**
**Backup: C:\backup\aster.git (synced with master)**

This file is a map — where everything is. Any future session opens this first.

---

## Quick state check

    cd C:\Users\hp\NeuroAster-Next
    git log --oneline -1
    git status --short
    git tag
    git remote -v
    asterpkg search

---

## Layout

| Path | What |
|------|------|
| compiler/ | Rust compiler (lexer, parser, sema, 7 codegen backends) |
| tools/asterc/ | CLI compiler driver |
| tools/aster-lsp/ | Language server (24 tests) |
| asterpkg/ | Package manager (build/run/flash/publish/add/search) |
| packages/aster-ml/ | First published package (ML primitives) |
| stdlib/ | Core stdlib (.a archives: vec, string, hashmap) |
| tools/mcu-stm32f4/ | STM32F4 bare-metal (startup.s, linker.ld, gpio_hal.c) |
| examples/ | ONNX, NN, SNN, CNN, STM32 demos |
| smoke_tests/ | 113 .ast files, 222 total (56 automated, 7 backends) |
| bench/ | 100 microbenchmarks (Aster/C/Rust) |
| docs/ | Design + benchmark reports |
| STATE.md | Development history by stage |
| .github/workflows/ | CI (ubuntu + windows) |

---

## What works (verified end-to-end)

**Language:** functions, structs, enums (payload+generics), traits, pattern matching + guards + struct destructuring, `?` operator (Int/Float payloads), match-as-value, array indexing inference, generics (fn + struct), String RAII, FFI (`extern "C"`)

**Backends (7):** C (default), WASM, AVR, STM32F4 bare-metal, Verilog, PLC ST, LLVM

**ML demos:**
- examples/xor_nn.ast — NN training + backprop (converges)
- examples/snn_lif.ast — SNN spiking (software)
- examples/snn_verilog_layer.ast — SNN 3 LIF neurons (Verilog RTL)
- examples/cnn_inference.ast — CNN conv+ReLU+pool (classifies)
- examples/xor_from_onnx.ast — ONNX model → native C (bit-match Python)
- examples/xor_from_onnx_mcu.ast — ONNX model → STM32F4 .elf (3468 Bytes)
- examples/xor_from_onnx_wasm.ast — ONNX model → WASM (682 bytes)

**Package manager (asterpkg):**
- new <name> / build / run
- build --target stm32f4 / flash --target stm32f4
- publish / add <name> / search [query]
- Registry: %USERPROFILE%\.asterpkg\registry\ (override ASTERPKG_REGISTRY)

---

## Known gaps (documented, not bugs)

**Missing language features:** iterators (`for x in v`), string methods (`.len/.split/.trim`), `format!` macro, `mod` multi-file (asterpkg strips `mod X;`/`use X::Y;` before combining), tuple destructure `let (a,b) = pair`, closures (all backends), generic methods, associated types, HRTB (`for<'a>`, `#[ignore]`), covariance (`#[ignore]`), async/await (eager only)

**Ecosystem:** 0 public published packages (aster-ml local-only), 1 contributor (bus factor 1)

**Infra:** real STM32 flash not tested (needs OpenOCD + board), 57 additional .ast tests not in smoke.ps1 (FFI/system-lib dependent), Android/Linux not in CI

---

## Test status

| Suite | Count | Command |
|---|---|---|
| Lib | 632 pass + 4 ignored | cargo test --lib |
| E2E | 37 pass | cargo test --test e2e |
| LSP | 24 pass | cargo test -p aster-lsp |
| asterpkg | 15 pass | cargo test -p asterpkg |
| Smoke | 56/56 | powershell -File smoke.ps1 |
| Warnings | 0 | cargo build --release |
| Production unwrap | 0 | git grep (test files excluded) |

---

## Benchmarks (fair — zig cc -O3, Aster's actual default)

| Metric | Value |
|---|---|
| Aster vs C (median) | 0.98x (Aster slightly faster) |
| Aster vs Rust (median) | 1.06x (essentially equal) |
| Aster faster than Rust | 17 / 99 benches |
| Aster faster than C | 6 / 99 benches |

Full: docs/benchmark_2026.md, CSV: bench/_run/bench_zigcc.csv

---

## Backup

| What | Where |
|---|---|
| Git bare | C:\backup\aster.git |
| Working tree | C:\Users\hp\NeuroAster-Next |
| asterpkg registry | C:\Users\hp\.asterpkg\registry\ |
| Tag | v0.1.0-alpha |

**Restore:** `git clone C:\backup\aster.git C:\Users\hp\NeuroAster-Restored`

---

## Recent commits (newest first)

| Commit | Work |
|---|---|
| ONNX CNN transpiler | Conv(1ch & 3ch)+ReLU+Flatten+FC+Argmax (CNN v0.2) |
| aster-hal v0.4 | All 5 traits on STM32F4 + AVR ATmega328P (414-1216 B demos) |
| const T* FFI | Direct C stdlib calls (system, puts, strlen) — no shim |
| [T; N] typed array | Explicit size: let a: [f32; 4] = [...]; |
| Stack array | [1.0, 2.0] index inference fixed; no malloc for NN |
| f32 type | Hardware float, 14.6× faster on STM32F4 |
| PROJECT_INDEX commit | This map |
| 417e6e9 | aster-ml v0.1.0 (first published package) |
| 6cf1418 | asterpkg strips mod/use before combining |
| 6aadcf9 | ONNX → WASM |
| b8c9d97 | WASM f64 ops (was always i64) |
| 085387c | ONNX → STM32F4 .elf (3468 Bytes) |
| b461123 | ONNX-to-Aster transpiler |
| e456a21 | CNN inference demo |
| 767fe2e | Index infer_ty fix |
| a8e8ca7 | SNN hardware (Verilog) |
| 86c61da | SNN software (LIF) |
| dd0752f | XOR NN training |
| 59b0de6 | Match-as-value inference fix |
| 801bcf7 | Enum payload field + write cast |
| bb031af | `?` operator Ok payload type |

---

## Find things

| Looking for | Check |
|---|---|
| Capabilities | This file + README.md + smoke_tests/ |
| Tests | cargo test --lib, smoke.ps1, cargo test -p asterpkg |
| Examples | examples/ + smoke_tests/ |
| Internals | compiler/src/ + docs/ |
| History | git log --all --grep=fix |
| Backup status | git log -1 vs git --git-dir=C:\backup\aster.git log -1 |
| Package manager | asterpkg/src/ + packages/aster-ml/ |

---

## Session 2026-11-12 — MCU honesty

- Fixed false "464-byte NN" claim → real 3468 B (const-folded before)
- Created snn_lif_mcu.ast (MCU-safe, no malloc)
- Documented 4 MCU limitations: f64 emulation, no f32, no stack array, no const T*
- Next priority: f32 type (2-4 weeks) → MCU speed 10-50× faster
## Next session candidates

| Task | Effort | Priority |
|---|---|---|
| Language features (iterators, string methods, format!) | 1-2 weeks | High |
| Real STM32 flash (needs OpenOCD + board) | 30 min (with HW) | Medium |
| GitHub publish (Tier 1) | 30 min | Optional |
| ONNX Conv/ReLU/MaxPool (real CNNs) | 1-2 weeks | Medium |
| Real mod support (not shim) | 1 week | High |
| Doc book / tutorial | 2-3 weeks | Low |

---

*Update this file when project layout or capabilities change.*