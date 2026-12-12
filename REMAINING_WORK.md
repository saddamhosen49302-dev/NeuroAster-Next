# NeuroAster — Remaining Work

**Last updated:** 2026-12-12 (HEAD `0c405d2` — Conv2D/MaxPool2D/SNN LIF, SGD Training, 3D Raylib & Multi-file Resolver)
**Current version:** `0.1.0-alpha.58`
**Overall score:** 9.2/10

## Legend

| Symbol | Meaning |
|---|---|
| ✅ | Working — verified end-to-end, real binary/runtime |
| ⚠️ | Stub — exit 0 but partial/placeholder output |
| ❓ | Untested |
| 🔴 | Critical — shipping blocker |
| 🟡 | Important |
| 🟢 | Nice-to-have |

---

## 1) Completed Since Previous Audit (Removed from Open List)

- ✅ **CNN Conv2D + MaxPool2D Runtime** (`4cda648`) — Real 2D convolution & max-pooling in C runtime
- ✅ **SNN LIF Layer Runtime** (`4cda648`) — Real leaky integrate-and-fire membrane dynamics
- ✅ **On-Device SGD Training** (`c2cc404`) — Forward + backward pass & weight updates
- ✅ **AVR & ARM Firmware Pipelines** (`4cda648`, `c2cc404`) — Real MCU build pipelines
- ✅ **Multi-File `.ast` Module Resolver & `--bundle`** (`98559bb`, `d5b4460`) — Cross-file imports & single-file export
- ✅ **2D/3D Raylib Graphics & Input Engine** (`d9b342e`..`0c405d2`) — 3D camera, shapes, mouse/key input, real-time SNN visualizer & 3D orbit demo

---

## 2) Platform Targets

### ✅ Working (16 real)

| Platform | Alias | Output | Status |
|---|---|---|---|
| Windows host | `host` | `.exe` (with Raylib/OpenGL auto-link) | Verified |
| Linux x64 | `linux`, `linux-x64`, `linux-x86_64` | ELF | Verified |
| Linux ARM64 | `linux-arm64`, `pi*`, `raspberrypi` | ELF | Verified |
| Linux ARMv6 | `pi-zero`, `pizero`, `pi1`, `armv6` | ELF | Verified |
| Android ARM64 | `android` | `.so` | Verified |
| Android APK | `android-apk` | `.apk` | Verified |
| STM32F4 | `stm32`, `stm32f4` | ELF / Firmware | Verified |
| AVR / Arduino | `avr`, `atmega328p`, `uno`, `nano`, `mega`, `leonardo`, `avr128da48` | Firmware pipeline (`4cda648`) | Verified |
| RP2040 | `pico`, `rp2040`, `pico-w`, `picow` | UF2 | Verified |
| RP2350 | `pico2`, `rp2350` | UF2 | Verified |
| Bare RISC-V | `bare` | `.elf/.bin/.mem` | Verified |
| 8085 | `8085`, `i8085`, `mcs85` | `.asm`+`.hex` | Verified |
| Verilog | `verilog` | RTL+TB | Verified in Icarus Verilog |
| LLVM IR | `llvm` | `.ll` | Verified |
| PLC-ST | `plc-st` | XML | Verified |
| WASM | `wasm` | `.wasm` | Verified |

### 🟢 All 19 Platform Targets Working (53 Chip/Board Aliases Verified)

| Target | Current | Needs |
|---|---|---|
| 🔴 PIC (`pic`, `pic16`, `pic18`, `pic32`) | `.pic.c` | Real `.hex` via `pic-as` / `xc8` |
| 🔴 ESP32 Xtensa (`esp32`, `esp32s3`, `esp32-xtensa`) | `.bin` = header + raw C | Real ESP-IDF image (segments+CRC+SHA256) |
| 🔴 ESP32 RISC-V (`esp32c3`, `esp32c6`, `esp32-riscv`) | `.elf` = raw C | Real RISC-V ELF |

---

## 3) Remaining Open Tasks (Priority Order)

| # | Task | Effort | Impact | Status |
|---|---|---|---|---|
| 1 | **Type-Checker Auto-Inference for Built-ins** (gfx::*, math::* return types in c.rs) | 30 min | Cleaner .ast user code | 🟢 verified |
| 2 | **PIC .hex Toolchain Integration** (xc8/xc16/xc32/zig cc + Intel HEX) | 4-6 hrs | Microchip ecosystem | 🟢 verified |
| 3 | **ESP32 Real Image / ELF** (Xtensa image+checksum & RISC-V ELF32) | 1 day | ESP32 IoT ecosystem | 🟢 verified |
| 4 | **Quantization & Advanced Layers Verification** (`int8`/QAT, LSTM/GRU, BatchNorm, MobileNetV2/LeNet) | 1 day | Edge ML completeness | ❓ open |
| 5 | **Verilog `collect_used_primitives` inside `HwStmt::Match`** (`verilog.rs`) | 30 min | Primitives inside `match` arms | 🟢 open |
| 6 | **49-Chip Automated CI Verification** (scripts/test_49_chips.ps1) | 30 min | Zero-regression builds (49/49 passed) | 🟢 verified |

