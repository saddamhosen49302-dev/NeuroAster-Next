# NeuroAster-Next (Aster)

![Latest Release](https://img.shields.io/github/v/release/saddamhosen49302-dev/NeuroAster-Next?label=release)
![License](https://img.shields.io/github/license/saddamhosen49302-dev/NeuroAster-Next)
![Targets](https://img.shields.io/badge/backends-12-blue)
![RTL Verified](https://img.shields.io/badge/Q7.8_RTL-bit--exact_PASS-brightgreen)

**One memory-safe language from Edge AI to Bare-Metal & RTL.**

NeuroAster-Next (Aster) is an open-source systems, embedded, and AI programming language featuring Rust-inspired static memory/concurrency verification, native `Tensor` and SNN/CNN primitives, bilingual (English & বাংলা) syntax, and **12 compilation backends**—from Linux, WASM, and Android to STM32, AVR, PLC-ST, and Verilog RTL.

### Verified Milestone (`v0.1.61`)
- **Static Safety:** Type checking, NLL borrow checking, and thread-safety analysis.
- **Q7.8 RTL Lowering:** Verified `conv + bias + pool + LIF` and `fc_144x4 + argmax4` pipelines.
- **Bit-Exact Testing:** `tb_cnn_conv_bias.v` and `verify_conv_bias.py` passing alongside ARM/STM32 codegen guards.
- **Reproducible Releases:** Release builds verified with SHA-256 checksums.

### Sponsor & Support
NeuroAster-Next is built in the open to lower the barrier for safe, auditable Edge-AI and custom RTL tooling—without proprietary compiler lock-in.

Your support directly funds:
- **FPGA Hardware-in-the-Loop (HIL) Verification:** Bringing up the Q7.8 CNN/LIF micro-RTL core on Artix-7 / Zynq boards with documented LUT, BRAM, and DSP telemetry.
- **CI & Release Reliability:** Automated FFI/ABI smoke tests, cross-target builds, and signed checksum gates.
- **Open Documentation:** Reproducible quickstarts, benchmarks, and bilingual (English & বাংলা) learning guides.

👉 **[Sponsor on GitHub](https://github.com/sponsors/saddamhosen49302-dev)** | **[Latest Release (`v0.1.61`)](https://github.com/saddamhosen49302-dev/NeuroAster-Next/releases/tag/v0.1.61)**