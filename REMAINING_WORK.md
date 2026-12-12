# NeuroAster — Remaining Work

**Last updated:** 2026-12-12 (session 21 — Verilog Match Codegen, RISC-V MMIO Verification & Release Build)
**Current version:** `0.1.0-alpha.58` (HEAD `118b4db`)
**Overall score:** 8.5/10

## Legend

| Symbol | Meaning |
|---|---|
| ✅ | Working — verified end-to-end, real binary |
| ⚠️ | Stub — exit 0 but fake output |
| ❌ | Broken — known bug |
| ❓ | Untested |
| 🔴 | Critical — shipping blocker |
| 🟡 | Important |
| 🟢 | Nice-to-have |

---
## 1) Platform Targets

### ✅ Working (15 real)

| Platform | Alias | Output | Size |
|---|---|---|---|
| Linux x64 | `linux`, `linux-x64`, `linux-x86_64` | ELF | 9.2 KB |
| Linux ARM64 | `linux-arm64`, `pi*`, `raspberrypi` | ELF | 10.7 KB |
| Linux ARMv6 | `pi-zero`, `pizero`, `pi1`, `armv6` | ELF | 724 KB |
| Windows host | — | EXE | — |
| Android ARM64 | `android` | `.so` | 6.9 KB |
| Android APK | `android-apk` | `.apk` | 21 KB |
| STM32F4 | `stm32`, `stm32f4` | ELF | 37.8 KB |
| RP2040 | `pico`, `rp2040`, `pico-w`, `picow` | UF2 | 16.9 KB |
| RP2350 | `pico2`, `rp2350` | UF2 | 16.9 KB |
| Bare RISC-V | `bare` | `.elf/.bin/.mem` | 11.3 KB (434 words) |
| 8085 | `8085`, `i8085`, `mcs85` | `.asm`+`.hex` | 410 B |
| Verilog | `verilog` | RTL+TB | Verified in Icarus Verilog |
| LLVM IR | `llvm` | `.ll` | 8.6 KB |
| PLC-ST | `plc-st` | XML | 1.2 KB |
| WASM | `wasm` | `.wasm` | 4.4 KB |

### ⚠️ Stub (exit 0, fake output)

| Target | Current | Needs |
|---|---|---|
| 🔴 PIC (`pic`, `pic16`, `pic18`, `pic32`) | `.pic.c` (1702 B) | real `.hex` via `pic-as` |
| 🔴 ESP32 Xtensa (`esp32`, `esp32s3`, `esp32-xtensa`) | `.bin` = header + raw C | ESP-IDF image (segments+CRC+SHA256) |
| 🔴 ESP32 RISC-V (`esp32c3`, `esp32c6`, `esp32-riscv`) | `.elf` = raw C | Real RISC-V ELF |
| 🟡 AVR (`--mcu atmega328p/uno/nano/mega/leonardo/avr128da48`) | `.avr.c` (1699 B) | real `.hex` via `avr-gcc` |

---
## 2) ML / AI (ONNX)

### ✅ Verified Real

- ONNX protobuf parser (`c.rs:1536 aster_read_varint`, `:1549 aster_parse_onnx_floats`)
- MatMul (`c.rs:1524 aster_matmul_f32`)
- ONNX→C (XOR) — end-to-end, correct outputs
- ONNX→Verilog — RTL + `` `.mem` + MMIO peripheral verified in `iverilog`/`vvp`
- ONNX→STM32/Pico/RISC-V — real ELF & `.mem`

### ⚠️ Stub — confirmed by source inspection

| Layer | Location | Stub code |
|---|---|---|
| 🔴 Conv2D | `c.rs:1624 aster_cnn_conv2d` | `for (i) f[i] = 0.5f;` |
| 🔴 MaxPool2d | `c.rs:1632 aster_cnn_maxpool2d` | `aster_tensor_alloc(1)` |
| 🔴 SNN LIF | `c.rs:~1645 aster_snn_lif_layer` | `s[i] = (float)threshold;` |

### ❓ Unverified

- LSTM / GRU
- BatchNorm
- Quantization (int8, QAT)
- Large nets (MobileNetV2, LeNet)
- CNN → FPGA
- ONNX opset version (13? 17? 21?)

---
## 3) Priority List (remaining open tasks only)

| # | Task | Effort | Impact | Status |
|---|---|---|---|---|
| ১ | **CNN Conv2D + MaxPool2d real** (`c.rs`) | 2-3 ঘণ্টা | Core ML inference claim | 🔴 open |
| ২ | **SNN LIF real** (`v_mem/tau/refractory` in `c.rs`) | 2 ঘণ্টা | Neuromorphic/SNN claim | 🔴 open |
| ৩ | **AVR `.hex`** (6 aliases via `avr-gcc` + `avr-objcopy`) | 2 ঘণ্টা | Arduino ecosystem | 🟡 open |
| ৪ | **PIC `.hex`** (via `pic-as` / `xc8`) | 4-6 ঘণ্টা | Microchip ecosystem | 🔴 open |
| ৫ | **ESP32 real image** (Xtensa & RISC-V ELF/image) | 1 দিন | ESP ecosystem | 🔴 open |
| ৬ | **Quantization verify** (int8 / QAT code path) | 1 দিন | Edge ML optimization | ❓ open |
| ৭ | **Verilog `collect_used_primitives` in `HwStmt::Match`** | 30 মিনিট | Primitives inside `match` arms | 🟢 open |

---
## 4) Recent Session Log (Do Not Regress)

- **Session 21 (2026-12-12):**
  - Tracked `HwStmt::Match` output assignments (`output reg`) and fixed `UnOp::Not` / `BitNot` in `compiler/src/codegen/verilog.rs` (commit `b7422e2`).
  - Added `tools/mcu-riscv/aster_mmio.c` and updated bare-metal MCU runtime stubs/linkers (commit `85e80a9`).
  - Verified NeuroAster-generated MMIO GPIO peripheral (`mmio_gpio_periph.v`) and ONNX bare-metal `.mem` firmware in Icarus Verilog (`iverilog`/`vvp`).
  - Built optimized release binary `target/release/asterc.exe`.
  - Added compile-time ONNX byte blob embedding and freestanding bare-metal shims in C codegen (commit `30c1d3e`).
  - Inferred `cnn`/`LIFStep` return types in C codegen and fixed Bangla math aliases in WASM (commit `5856cb2`).
- **Session 20 (2026-12-11):**
  - Fixed WASM `` and RP2350/Pico2 M33 soft-float/linker build (commit `d05e8a7`).
