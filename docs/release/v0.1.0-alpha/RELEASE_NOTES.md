# NeuroAster v0.1.0-alpha - Release Notes

**Date:** 2026-11-15
**Commit:** 0199e79
**Status:** alpha (feature-complete for MVP; documented gaps)

## What works

A single Aster source compiles to seven targets:

| Backend | % of feature matrix |
|---|---|
| C / host   | 88.9% (5 gaps, all documented) |
| Verilog    | 88.9% (same 5 gaps) |
| bare (MCU) | 88.9% (same 5 gaps) |
| AVR        | 75.6% |
| PLC ST     | 73.3% |
| WASM       | 48.9% |
| LLVM text  | 48.9% |

Full matrix (45 features x 7 backends = 315 cells):
docs/release/v0.1.0-alpha/matrix.md

## Verified test status

- Unit: 632 passed, 0 failed, 4 ignored (all documented)
- E2E: 37 passed, 0 failed
- LSP: 24 passed, 0 failed
- asterpkg: 15 passed, 0 failed
- Smoke: 56 passed, 0 failed
- Build warnings: 0
- Clippy warnings: 0

**Total: 764 tests passing, 0 failing, 4 documented ignore**

Evidence: logs in this directory (test-*.log, build.log, clippy.log)

## Hardware deployment (prior sessions)

| Type | Platform | Size | Freq | Status |
|---|---|---|---|---|
| MLP | iCE40 (iCEBreaker) | 408 LUTs | 16 MHz | Real bitstream |
| SNN | iCE40 | 201 LUTs | 61 MHz | Real bitstream |
| CNN | ECP5 (OrangeCrab/ULX3S) | 3929 LUTs | 8.79 MHz | Real bitstream |
| XOR NN | STM32F4 | 3468 B | n/a | Real .elf |
| SNN LIF | STM32F4 | 2828 B | 7 us/100 steps | Real .elf |

## Known gaps (documented, not bugs)

**Universal across all 7 backends:**
- tuple literals `(1, 2)` not yet - use array literals `[1, 2]`; array destructure `let (a, b) = arr;` IS supported
- for_loop - for x in v
- format_mac - format! macro
- str_method - .len(), .split(), .trim()
- mod_system - multi-file modules (asterpkg strips mod/use before combining)

**Per-backend:**
- WASM/LLVM: 16 UNSUP (basic ops like ~x, &x, |, <<)
- AVR: 5 UNSUP (if-expr, ?, casts, closures, async)
- PLC ST: 5 UNSUP (same as AVR + struct generics)
- Traits: 3/7 backends only (host, verilog, bare)

**NLL borrow checker:** ~42% complete
Field-level disjoint borrow read-side gap, deferred to v0.1.1

**Not yet:**
- Real STM32 hardware flash (needs OpenOCD + board)
- Android / macOS CI
- Python deps for tools/onnx2verilog.py - see tools/requirements.txt

## How to build

cargo build --release -p asterc
target\release\asterc.exe hello.ast -o hello.c
gcc hello.c -o hello.exe
hello.exe

## License

See LICENSE file.
