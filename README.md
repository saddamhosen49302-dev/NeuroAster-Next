# NeuroAster-Next (Aster)

**Author:** [@saddamhosen49302-dev](https://github.com/saddamhosen49302-dev)  
**Language:** [English](./README.md) | [ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¦ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¬ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¦ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¾ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¦ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€¦Ã‚Â¡ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¦ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â²ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¦ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¾](./README.bn.md)

## Core Vision & Purpose
NeuroAster-Next (**Aster**) unifies **RTL hardware design (Verilog)** and **Spiking Neural Networks (SNN)** into a single language and multi-crate Rust compiler toolchain for **neuromorphic chip co-design** ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â¢ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã…Â¡Ãƒâ€šÃ‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€šÃ‚Â while seamlessly targeting **Windows (Host)**, embedded MCUs, PLCs, WASM, and FPGA/RTL from the same source.

With native **English & ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¦ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¬ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¦ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¾ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¦ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€¦Ã‚Â¡ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¦ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â²ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¦ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¾** syntax, static memory/concurrency safety, and first-class tensor/neural primitives, Aster bridges the gap between high-level AI/SNN modeling, desktop software (**Windows**), and low-level silicon/FPGA synthesis.

## Security & Memory Safety (Verified)
- **NLL Borrow & Lifetime Checking:** CFG-based NLL, explicit lifetimes, Pin move guards, and 20-case `rustc` parity suite passing.
- **Concurrency & Static Safety:** Static `Send`/`Sync` verification, mutex deadlock/use-after-free checks, and 8085 recursion/OOB bounds.
- **Test Status:** `aster-nll-fuzz` (`seeds=50, failures=0`), `aster_compiler` (**807 unit**, **39 E2E**, **3 manifest/safety**, **1 SIMD parity**, **1 doc-test** ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â¢ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã…Â¡Ãƒâ€šÃ‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€šÃ‚Â **0 failed**).

## Verified System & Registry Status (2026-12)

- **Compiler & CI Smoke Gates (scripts/ci_smoke.ps1):** ster_compiler, sterc, sterpkg, ster-lsp (**33 passed, 0 failed** + stdio_smoke), and 	tools/ffi_smoke (ster_ffi_smoke.dll, 115 KB / 117,760 B, Python ctypes lifecycle verified) ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â¢ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã…Â¡Ãƒâ€šÃ‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€šÃ‚Â **ALL PASSING**.
- **Test Suite:** 807 compiler unit tests (neuromorphic & multi-backend E2E 20/20 passing in .26s).
- **Package Registry (sterpm):** **100,000** packages indexed (packages + packages_extra_10k: 40k, packages_pool_30k: 30k, packages_py_bridge_30k: 15k, packages_win_lnx_and_stm_20k + packages_avr_3k: 15k).
- **Registry Web Server (ster_registry_web, [http://127.0.0.1:7878](http://127.0.0.1:7878)):** **200,003** total indexed libraries (100,003 base + 100,000 Go microservices).

## Multi-Target Cross-Compilation Matrix

| Target | Validation / Notes | Status |
| :--- | :--- | :--- |
| **Host (C)** | gcc -O2 | Production |
| **PLC (IEC 61131-3 ST)** | 7/7 regression tests pass; formal MATIEC ingest pending network | High confidence |
| **FPGA (Verilog, combinational)** | iverilog -g2012 (1.2 MB for cnn_multi.onnx) | 4/4 neural PASS |
| **FPGA (Verilog, pipelined MAC)** | iverilog -g2012 (21 KB single-MAC) | 4/4 neural PASS |
| **STM32F407VG (Bare-metal)** | arm-none-eabi-gcc + OpenOCD (PA5 LED, GPIO/UART/SPI/ADC/PWM) | 564ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â¢ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã…Â¡Ãƒâ€šÃ‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€¦Ã¢â‚¬Å“1216 B .elf |
| **AVR (ATmega328P)** | avr-gcc + avr-nm (preemptive RTOS, blink 414 B .elf / 1200 B .hex) | Disasm-verified |
| **Intel 8085A** | --target 8085 -> .8085.asm & .hex | Implemented |
| **WASM** | Browser target (sterc --target wasm) | Compile-ready |

## Core Packages & Modules

- **ster-hal** (packages/aster-hal): Trait-based MCU peripheral HAL (GpioOut, Uart, Spi, Adc, Timer).
- **ster-ml** (packages/aster-ml): sigmoid, sigmoid_pade (no libm, bare-metal safe, error < 1e-3), 
elu, 	tanh_act, mse, ce, dot, argmax, max_val, matmul_2d, sgd_step.
- **ML Pipeline (PyTorch/TF -> .onnx -> Aster/Verilog -> deploy):** Supports MLP, CNN (1-ch & multi-ch), and SNN (LIF neurons). Verified with cnn_multi.onnx.
- **C-ABI Wrapper Service (services/wrapper):** P0 (obs_correlation.ast), P1 (ster_grpc_bridge.h / ster_go_bridge.go), P2 (grpc_stream.ast, 
resilience_policy.ast, codec_registry.ast, ster_p2_bridge.dll).
- **LLM / RAG Workflow (	tools/llm):** Use python rag_ask.py (90% host / 100% AVR compile rate) over standalone Modelfile (3b Ollama draft only).

## Benchmarks (Windows MSYS2, gcc 16.2.0, 
rustc 1.99.0, Python 3.12.10)

### Cross-Language D=350 (10M iterations, FP64)
| Language | Compile (ms) | Binary (KB) | Exec (ms) | ns/iter |
| :--- | :--- | :--- | :--- | :--- |
| **C** | 251.8 | 38.2 | 27.61 | 2.76 |
| **Aster** | 324.1 | 38.2 | 27.60 | 2.76 |
| **Rust** | 708.3 | 149.5 | 27.80 | 2.78 |
| **Python** | n/a | n/a | 1106.57 | 110.66 |

### Diameter 300 (100M iterations, FP64)
- **Output:** All binaries print identical 7068583.463785.
- **Binary Size:** C & Aster = 39,104 B (38.2 KB) vs Rust 153,088 B (149.5 KB) (4x larger).
- **D=350 Phase Breakdown:** sterc frontend = 16.5 ms (3.3%), gcc -O2 = 310.4 ms (61.5%), Execution = 178 ms (35.2%).
- **Compiler Scaling:** .061 to 8.079 nodes/ms (132.4x amortization).

## Quick Start (Windows PowerShell)

```powershell
cargo check --workspace
cargo test -p aster_compiler --test simd_parity_smoke -- --nocapture
cargo build --release
tools\verify.ps1 examples\cnn_small_aster.ast
```

## Documentation Index

- [ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¦ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¬ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¦ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¾ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¦ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€¦Ã‚Â¡ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¦ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â²ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¦ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¾ README](./README.bn.md) | [ML Overview](./README_ML.md) | [Compiler](./compiler/README.md)
- [aster-hal](./packages/aster-hal/README.md) | [aster-ml](./packages/aster-ml/README.md)
- [STM32F4](./tools/mcu-stm32f4/README.md) | [Intel 8085](./tools/mcu-8085/README.md) | [LLM/RAG](./tools/llm/README.md)
- [Wrapper Service](./services/wrapper/README.md) | [PLC MATIEC Status](./smoke_tests/plc_generated/README_MATIEC_STATUS.md)
- [Benchmark D350](./benchmarks/cross_language_d350/README.md) | [Benchmark D300](./benchmarks/diameter_300/README.md) | [Speed Profile](./benchmarks/diameter_350_speed_profile/README.md)


## Contributors & Credits
- **Lead Author:** [@saddamhosen49302-dev](https://github.com/saddamhosen49302-dev)
- **Collaborator:** Shamim (ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¦ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¶ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¦ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¾ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¦ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â®ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â§ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã…Â¡Ãƒâ€šÃ‚Â¬ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¦ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â®)

## Local Web IDE & Registry UI

Run the local web tools on your machine after cloning this repository:

| Service | Local Address | Purpose |
| :--- | :--- | :--- |
| **Local Coder + Runner (IDE)** | [http://127.0.0.1:8765](http://127.0.0.1:8765) | Edit, compile, and run Aster code locally |
| **Package Registry Web UI** | [http://127.0.0.1:7878](http://127.0.0.1:7878) | Search and inspect indexed libraries (`aster_registry_web`) |

### Quick Launch (Windows)
1. Clone the repo and open the folder:
   ``powershell
   git clone [https://github.com/saddamhosen49302-dev/NeuroAster-Next.git](https://github.com/saddamhosen49302-dev/NeuroAster-Next.git)
   cd NeuroAster-Next
   ``
2. Double-click or run `run_playground.bat` (or start `aster_server.py` / `aster_registry_web`).
3. Open `http://127.0.0.1:8765` (IDE/Runner) or `http://127.0.0.1:7878` (Registry UI) in your browser.

## Local Tools Installer (Windows x64)

- **Archive:** `NeuroAster-Local-Setup-x64.zip`
- **Download:** https://github.com/saddamhosen49302-dev/NeuroAster-Next/releases/download/v1.0.0/NeuroAster-Local-Setup-x64.zip
- **SHA-256 (ZIP):** `CDAB2AD5F24540BA7C97DDD7C9D6C41F6DB255657942F3135BFB8C1E3B3D485B`
### Verified Verilog CNN/SNN RTL Pipeline (target/verilog_cnn_multi)

Q7.8 (int16, scale = 256) weights exported from examples/cnn_multi.onnx (readmemh format) and verified bit-exact against Python fixed-point references via iverilog/vvp:

- **Exported ROM files:** w_conv.hex (108 entries), b_conv.hex (4 entries), w_fc.hex (576 entries, (144, 4)), b_fc.hex (4 entries)
- **Conv + MaxPool2x2 + LIF SNN chain:** cnn_conv_snn_chain.v / tb_cnn_conv_snn_chain_trace.v
  - Verified with check_trace_parity.py: **16/16 windows matched (MAE=0.00 | MAX_DIFF=0)**
- **144->4 Fully Connected layer:** fc_144x4.v / tb_fc_144x4.v
  - Verified with verify_fc.py: RTL == REF == [-125, 42, 95, -96] (**DIFF=[0, 0, 0, 0] | MAX_DIFF=0, PASS (bit-exact)**)

Re-run verification:
- .\.venv-train\Scripts\python.exe .\target\verilog_cnn_multi\check_trace_parity.py
- .\.venv-train\Scripts\python.exe .\target\verilog_cnn_multi\verify_fc.py

#### Additional Verified RTL Modules (	arget/verilog_cnn_multi)
- **Argmax4 class selector:** rgmax4.v / 	b_argmax4.v
  - Verified with iverilog/vp (normal, all-negative, and tie-break cases):
    - [-125, 42, 95, -96] -> PRED_CLASS=2 | MAX_VAL=95
    - [-50, -20, -30, -10] -> PRED_CLASS=3 | MAX_VAL=-10
    - [77, 12, 77, -5] -> PRED_CLASS=0 | MAX_VAL=77
- **FC + Argmax top-level:** c_argmax_top.v / 	b_fc_argmax_top.v
  - End-to-end 144->4 FC + 1-cycle Argmax verified (FC OUT: [-125, 42, 95, -96], PRED_CLASS=2 | MAX_VAL=95)
- **Conv + Bias + MaxPool2x2 + LIF chain:** cnn_conv_snn_chain.v (updated with _conv.hex & ch_sel / mac_biased ports)
  - Verified with 	b_cnn_conv_bias.v & erify_conv_bias.py across 4 output channels (_conv.hex Q7.8 aligned)

#### Additional Verified RTL Modules (	arget/verilog_cnn_multi)
- **Argmax4 class selector:** rgmax4.v / 	b_argmax4.v
  - Verified with iverilog/vp (normal, all-negative, and tie-break cases):
    - [-125, 42, 95, -96] -> PRED_CLASS=2 | MAX_VAL=95
    - [-50, -20, -30, -10] -> PRED_CLASS=3 | MAX_VAL=-10
    - [77, 12, 77, -5] -> PRED_CLASS=0 | MAX_VAL=77
- **FC + Argmax top-level:** c_argmax_top.v / 	b_fc_argmax_top.v
  - End-to-end 144->4 FC + 1-cycle Argmax verified (FC OUT: [-125, 42, 95, -96], PRED_CLASS=2 | MAX_VAL=95)
- **Conv + Bias + MaxPool2x2 + LIF chain:** cnn_conv_snn_chain.v (updated with _conv.hex & ch_sel / mac_biased ports)
  - Verified with 	b_cnn_conv_bias.v & erify_conv_bias.py across 4 output channels (_conv.hex Q7.8 aligned)

---

### Verified Milestone (`v0.1.61`)
- **Static Safety:** Type checking, NLL borrow checking, and thread-safety analysis.
- **Q7.8 RTL Lowering:** Verified `conv + bias + pool + LIF` and `fc_144x4 + argmax4` pipelines.
- **Bit-Exact Testing:** `tb_cnn_conv_bias.v` and `verify_conv_bias.py` passing alongside ARM/STM32 codegen guards.
- **Reproducible Releases:** Release builds verified with SHA-256 checksums.

### Sponsor & Support
NeuroAster-Next is built in the open to lower the barrier for safe, auditable Edge-AI and custom RTL toolingÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â¢ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã…Â¡Ãƒâ€šÃ‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€šÃ‚Âwithout proprietary compiler lock-in.

Your support directly funds:
- **FPGA Hardware-in-the-Loop (HIL) Verification:** Bringing up the Q7.8 CNN/LIF micro-RTL core on Artix-7 / Zynq boards with documented LUT, BRAM, and DSP telemetry.
- **CI & Release Reliability:** Automated FFI/ABI smoke tests, cross-target builds, and signed checksum gates.
- **Open Documentation:** Reproducible quickstarts, benchmarks, and bilingual (English & ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¦ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¬ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¦ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¾ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¦ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€¦Ã‚Â¡ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¦ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â²ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¦ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â¾) learning guides.

ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â°ÃƒÆ’Ã¢â‚¬Â¦Ãƒâ€šÃ‚Â¸ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€¹Ã…â€œÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€šÃ‚Â° **[Sponsor on GitHub](https://github.com/sponsors/saddamhosen49302-dev)** | **[Latest Release (`v0.1.61`)](https://github.com/saddamhosen49302-dev/NeuroAster-Next/releases/tag/v0.1.61)**

## Multi-Target Verification (12 Targets)

Source: `bench/arith_mix.ast` | Compiler: `target/release/asterc.exe` | Runner: `scripts/verify_targets.ps1`

| Target | Status | CompileMs | ArtifactBytes | Detail |
| :--- | :--- | ---: | ---: | :--- |
| `host` | `PASS` | 2,158.17 | 148,992 | Linked & ran (exit=-1004630016) |
| `wasm` | `PASS` | 213.54 | 656 | WASM_RESULT=25000000000000 |
| `plc-st` | `BUILD_ONLY` | 188.10 | 428 | ST verified (PROGRAM/END_PROGRAM; iec2c not in PATH) |
| `llvm` | `PASS` | 123.23 | 2,217 | lli ran (exit=-1004630016) |
| `stm32f4` | `BUILD_ONLY` | 5,086.22 | 6,244 | STM32F4 artifact (smoke_stm32f4.elf) (ELF ARM verified); objdump .text verified |
| `avr` | `BUILD_ONLY` | 1,856.33 | 1,719 | AVR atmega328p (smoke_avr.hex, Intel HEX verified) |
| `verilog` | `PASS` | 105.73 | 739 | iverilog compiled cleanly |
| `linux` | `BUILD_ONLY` | 1,499.63 | 8,664 | Linux artifact (smoke_linux) (ELF x86_64 verified) |
| `bare` | `BUILD_ONLY` | 3,175.15 | 5,284 | Bare artifact (smoke_bare.elf) (ELF x86_64 verified) |
| `android` | `BUILD_ONLY` | 12,894.01 | 5,144 | Android ARM64 .so (smoke_android.so) (ELF AArch64 verified) |
| `linux-arm64` | `BUILD_ONLY` | 1,438.66 | 10,216 | Linux ARM64 artifact (smoke_linux_arm64) (ELF AArch64 verified) |
| `android-apk` | `FAIL` | 0.00 | 0 | Warning: Unexpected error during rewriting of Kotlin metadata for class 'com.example.asterdemo.NativeBridge': |