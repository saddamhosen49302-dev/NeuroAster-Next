# NeuroAster-Next (aster)

**Memory-Safe Systems, Edge AI & Hardware Co-Design Programming Language — Powered by NLL/Polonius Borrow Checking, Native C/Verilog Codegen, Multilingual (Bangla & English) Syntax, and 6,000 Verified Hardware & AI Packages.**

---

## Overview

**NeuroAster-Next** (ster) bridges high-assurance systems software, bare-metal embedded firmware, Edge AI tensor runtimes, and digital RTL hardware synthesis. Built in **Rust** and **C**, the ster compiler translates a single memory-safe codebase into optimized **ANSI/Embedded C** or synthesizable **Structural Verilog**, backed by **6,000 compile-verified native packages**.

### Key Capabilities
* **Polonius-Grade Memory Safety:** Non-Lexical Lifetimes (NLL) and path-sensitive **Polonius** borrow checking for zero-cost memory safety on constrained microcontrollers.
* **Software + Hardware Co-Design:** Emit C firmware for MCUs alongside structural Verilog RTL modules from the same HIR/MIR pipeline.
* **6,000 Verified Native Packages:** Out-of-the-box support for Raspberry Pi Pico, Espressif ESP32/ESP8266, STMicroelectronics STM32/STM8, Microchip PIC, Intel 8085, TFLM, CMSIS-NN, ONNX, WAMR, and Verilator.
* **Native Multilingual Syntax (ster_multilang):** First-class lexical and parser support for both English and Bangla keywords.

---

## Package Ecosystem (6,000 Verified Packages)

| Domain | Package Prefix | Count | Highlights |
| :--- | :--- | :---: | :--- |
| **Raspberry Pi Pico** | ster-pico-* | **1,116** | RP2040 & RP2350 SDK, PIO, DMA, Multicore, USB, CYW43 |
| **Espressif SoCs** | ster-esp* | **1,000** | ESP32, S2, S3, C2, C3, C6, H2, P4, ESP8266, Wi-Fi, BLE, ESP-NN |
| **STMicroelectronics** | ster-stm* | **1,000** | STM32F0/F1/F3/F4/F7/G0/G4/H5/H7/L0/L4/U5/WB, STM8, HAL & LL |
| **Microchip PIC & dsPIC** | ster-pic*, ster-dspic-* | **690** | PIC16F, PIC18F, PIC24FJ, dsPIC33CK, PIC32MX/MZ & MCC Drivers |
| **Intel 8085 Microprocessor** | ster-8085-* | **125** | 8085 Core/Opcodes, 8255 PPI, 8253/54 PIT, 8259 PIC, 8251, 8237 DMA |
| **Edge AI, Wasm, RTL & Core** | ster-* | **2,069** | TFLM, CMSIS-NN, ONNX Runtime, WAMR/WASI, Verilator RTL, Core Stdlib |
| **Total Verified Ecosystem** | **packages/aster-*** | **6,000** | **100% Compile-Verified via sterc** |

---

## Toolchain & Workspace

* **ster_compiler** — Lexer, parser, HIR/MIR lowering, Polonius borrow checker, C emitter, and structural Verilog generator.
* **ster_runtime** — Lightweight runtime with CPU tensor backends and ONNX execution.
* **ster_std & ster_multilang** — Standard library primitives and bilingual (English/Bangla) keyword frontend.
* **sterc, sterfmt, sterpm** — CLI compiler, formatter, and package manager.

## Quick Start

```powershell
cargo build --release
.\target\release\asterc.exe .\packages\aster-esp32s3-esp-nn-conv\tests\smoke.ast -o build\app.c
```

## License

Copyright (c) 2026 Saddam Hosen. All rights reserved.
