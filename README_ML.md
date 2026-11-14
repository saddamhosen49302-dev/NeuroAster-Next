# NeuroAster-Next

**Aster** - a 6-backend cross-compiler with ML deployment pipeline.

## What it does

Same `.ast` source (or trained ONNX model) deploys to:

| Target | Validation | Status |
|---|---|---|
| **PLC** (IEC 61131-3 ST) | MATIEC (iec2c -l) | 6/6 neural examples PASS |
| **FPGA** (Verilog, combinational) | iverilog -g2012 | 4/4 neural examples PASS |
| **FPGA** (Verilog, single-MAC pipelined) | iverilog -g2012 | 4/4 neural examples PASS |
| **AVR** (Arduino, preemptive RTOS) | avr-gcc + avr-nm | disasm-verified |
| **WASM** | compile-ready | - |
| **Host** (C) | gcc | production |

## ML pipeline

```
PyTorch/TF -> .onnx -> transpile -> Aster (or Verilog) -> deploy
```

Supported architectures: MLP, CNN (1-ch and multi-ch), SNN (LIF neurons).

## Validated cross-target

One `.onnx` file (cnn_multi.onnx) deploys to:

- **PLC**: IEC 61131-3 ST -> MATIEC -> POUS.c
- **FPGA combinational**: 1.2 MB Verilog -> iverilog PASS
- **FPGA pipelined**: 21 KB Verilog (single MAC) -> iverilog PASS

## Toolchain

```powershell
# Build
cargo build --release

# Cross-target validation (one command)
tools\verify.ps1 examples\cnn_small_aster.ast

# ML deploy
python tools\onnx2verilog.py model.onnx -o model.v --pipelined
python examples\onnx_to_aster.py model.onnx -o model.ast
```

## Not yet

- Yosys synthesis validation (FPGA timing)
- INT8 quantization (FP16 fixed-point only)
- Live hardware flash (needs USBasp/Arduino)
- STM32 target
