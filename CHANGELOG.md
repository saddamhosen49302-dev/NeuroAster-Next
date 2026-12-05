# Changelog

All notable changes to **NeuroAster-Next (ster_compiler)** are documented in this file.

## [0.1.0-alpha.32] - 2026-12-01
- **perf(codegen):** Reduced C code generation latency by ~21% (285 µs) by eliminating redundant string allocations during receiver/method resolution.

## [0.1.0-alpha.31] - 2026-12-01
- **perf(codegen):** Reduced HRTB/CapFn monomorphization latency by ~42% via zero-allocation buffer mangling (write_ty_mangle_part) and direct std::fmt::Write C buffer emission.

## [0.1.0-alpha.30] - 2026-12-01
### Performance
- **C Codegen (c.rs):** Pre-allocated output buffer (String::with_capacity(32 * 1024)) to avoid repeated heap reallocations during emission.
- **Closure Collection (c.rs):** Replaced per-closure HashSet<String> and 26 heap String allocations with module-level C_CLOSURE_BUILTINS slice lookup.
- **Benchmark Baseline:** Recorded fter_capturing_hrtb Criterion baseline (~860.68 µs full pipeline across all targets).

## [0.1.0-alpha.29] - 2026-12-01
### Fixed
- **C Codegen (c.rs — 1a026e6):** Preserved closure_defs after closure definition emission so capturing HRTB closure call sites retain environment struct metadata.
- **LLVM IR Codegen (llvm_text.rs — e2ad54f):** Tracked n_ret_floats across module signatures so unannotated let bindings initialized from 64/loat functions emit floating-point instructions (add double, etc.).
### Testing
- Added llvm_inferred_float_var_from_fn_call unit test (all 665 unit tests, 37 E2E tests, and 1 doc-test passing).

## [0.1.0-alpha.28] - 2026-11-30
### Added
- **Capturing HRTB Closures (monomorph.rs, c.rs, wasm.rs, llvm_text.rs):** Full environment struct (_env_t), trampoline generation, and end-to-end runtime/Wasm/LLVM support for capturing higher-ranked trait bound closures.

All notable changes to NeuroAster.

## [v0.1.0-alpha] — 2026-11-14

First alpha. Aster compiles one source to C, WASM, AVR, STM32F4, Verilog, PLC ST, and LLVM (partial). ML pipeline deploys XOR / SNN / CNN to real FPGA and MCU hardware.

### Added — language

- Functions, structs, enums (payload + generics), traits + impls
- Pattern matching + guards + struct destructuring
- Generics (fn + struct), trait bounds (`<T: Show>`)
- `?` operator for Int/Float payload propagation
- `as` numeric casts, `~` bitwise NOT
- Stack arrays `[1.0, 2.0]` + typed `[f32; N]`
- `f32` type (hardware float on STM32F4)
- `const T*` FFI type — direct C stdlib calls without shim
- Async/await (eager, undocumented)
- String RAII, struct pattern destructuring

### Added — backends (7)

- **C** (default) — full
- **WebAssembly** — struct/generic/return; closures unsupported (test 37)
- **AVR** — MVP; 14/14 smoke tests
- **STM32F4** bare-metal — startup.s + linker.ld
- **Verilog** — struct/module
- **PLC ST** — MATIEC-validated (POU, FUNCTION_BLOCK)
- **LLVM** text — partial

### Added — ML pipeline

- ONNX → Verilog transpiler (`tools/onnx2verilog.py`, 740 LOC) — Conv2d, sliding window, adder tree, pipelined time-multiplexed MAC
- ONNX → Aster (native C, WASM, STM32F4 `.elf`)
- First CNN deployed to ECP5 FPGA — real bitstream (commit `aaed8f1`)
- XOR NN on STM32F4 — 3468 bytes, bit-matches Python reference
- SNN LIF on MCU — 2828 bytes, ~7 µs @ 168 MHz (100 timesteps)
- PLC ST neural network + CNN inference pipelines (validated)
- `f32` on STM32F4: 14.6× faster than f64 emulation

### Added — tooling

- `asterpkg` package manager — `new`, `build`, `run`, `flash`, `publish`, `add`, `search`
- `aster-lsp` language server (24 tests)
- `smoke.ps1` cross-target validation harness
- `tools/verify.ps1` — one-command cross-target check
- Levenshtein "did you mean" diagnostic hints
- `asterc --emit ast` AST dump

### Added — performance work

- Board-level clock gating (`clk_en` output)
- `-noabc` synthesis mode (1.55× faster, 2.7× more cells — honest trade-off)
- INT8 weights (4-5% reduction)
- AVR sleep modes for edge-AI SNN workloads

### Known limitations

- **NLL**: ~42% complete
- **Not implemented**: iterators (`for x in v`), string methods (`.len`, `.split`, `.trim`), `format!` macro, multi-file `mod` (asterpkg strips `mod`/`use` before combining), closures (all backends), tuple destructure, generic methods, associated types, HRTB (`for<'a>`), covariance
- **Async/await**: eager only, undocumented
- **f32**: not exposed as first-class source type yet (2-4 weeks future work); `float` is f64
- **Ecosystem**: 0 public published packages, 1 contributor (bus factor 1)
- **CI**: Linux + Windows only; macOS untested
- **Smoke tests**: 56/121 automated; 65 require external libs / hardware

### Corrections from earlier claims

- Earlier "464-byte NN" was gcc const-folding on fixed inputs. Real XOR NN = **3468 bytes**. Documented in README.

### Fixed

- WASM f64 ops were always emitted as i64
- Top module name for SNN bitstream was `ton` not `snn_layer`
- NLL read-while-mutably-borrowed gap
- `-noabc` perf claim (was inaccurate — corrected to 1.55× / 2.7× cells)
- `Index` type inference in PLC ST

---

[Unreleased]: https://github.com/<you>/NeuroAster/compare/v0.1.0-alpha...HEAD

## v0.1.0-alpha.39 (2026-12-05)
- **Semantic Analyzer (CFG Ownership):** Added path-sensitive field-level partial move tracking and ownership state merging across if/else, match, while, and or..in control-flow boundaries (308/308 sema tests passing).

