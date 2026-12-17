# NeuroAster-Next (`aster`) Language Reference

Compact reference of verified syntax and targets. Verified across **803 compiler tests** (`20/20` multi-backend E2E) and an **80,003-library indexed registry**.

## Program Structure
A program is a sequence of top-level items: `fn`, `struct`, `enum`, `trait`, `impl`, and `hw` (hardware RTL modules). Exactly one `fn main() -> int` is required for executable targets.

## Core Types
| Type | Notes |
| :--- | :--- |
| `int` | 64-bit signed integer |
| `float` | 64-bit IEEE-754 |
| `bool` | `true` / `false` |
| `char` | Single codepoint |
| `string` | UTF-8, auto-freed (RAII) |
| `()` | Unit type |
| `[T]` | Slice / array |
| `*T` / `&'a T` | Raw pointer / borrowed reference with lifetime |
| `fn(A) -> B` | Function pointer |
| `Tensor` / `NeuralModule` | First-class ML & neuromorphic types |

## Compilation Targets & Verified Status
```powershell
asterc file.ast --target host     -o file.c    # C (~95%, production)
asterc file.ast --target plc-st   -o file.st   # PLC-ST (~96%, MATIEC 6/6)
asterc file.ast --target avr      -o file.S    # AVR (~90%, disasm verified)
asterc file.ast --target wasm     -o file.wat  # WASM (~70%, compile-ready)
asterc file.ast --target verilog  -o file.v    # Verilog RTL (~70%, iverilog 7/7 incl. SNN LIF)
asterc file.ast --target llvm     -o file.ll   # LLVM IR (~30%, basic IR)
```

## Verified Registry Readiness (`aster_registry_web`)
- **Total Indexed Libraries:** `80,003`
- **LLVM / CPU / Android Ready:** `80,003`
- **AVR / MCU Ready:** `79,966`
- **PLC-ST Ready:** `76,820`
- **Verilog RTL Ready:** `76,650`
- **SNN + Verilog RTL Matches:** `38,000`

## Current Limitations (Roadmap)
- `ONNX -> Verilog` direct pipeline is not yet implemented (`onnx_to_aster*.py` currently emits `fn`-only `.ast`).
- Multi-file modules (`mod foo;`), closures, `async/await`, and multi-parameter generics (`<A, B>`).
