# Getting Started with NeuroAster-Next (`aster`)

NeuroAster-Next (`aster`) is a **Neuromorphic Chip & Cross-Platform Software Co-Design Language** built in Rust and C.

## Prerequisites
- **Rust toolchain** (stable) — builds the compiler and `asterpm`
- **GCC / MinGW** — links generated C code
- **Icarus Verilog (`iverilog`)** — optional, for RTL simulation/verification
- **PowerShell** (Windows) or **bash** (Linux/macOS)

## Step 1: Build & Verify the Compiler
```powershell
cd C:\Users\hp\NeuroAster-Next
cargo build --release -p asterc
cargo test --lib e2e_all_six_backends_tests   # 20/20 E2E passing (803 total compiler tests)
```

## Step 2: Run Your First Program
Create `hello.ast`:
```rust
fn main() -> int {
    return 42;
}
```
Compile and run:
```powershell
target\release\asterc.exe hello.ast -o hello.c
gcc hello.c -o hello.exe
.\hello.exe
echo $LASTEXITCODE   # 42
```

## Step 3: Explore the Cookbook & 80,003-Library Registry
- Browse `examples/cookbook/` for verified end-to-end examples.
- Query the live registry (`aster_registry_web` on port `7878`):
```powershell
Invoke-RestMethod -Uri "[http://127.0.0.1:7878/api/stats](http://127.0.0.1:7878/api/stats)"
Invoke-RestMethod -Uri "[http://127.0.0.1:7878/api/search?q=snn&backend=verilog&limit=5](http://127.0.0.1:7878/api/search?q=snn&backend=verilog&limit=5)"
```

## Next Steps
- [Language Reference](./language-reference.md)
- [RTL (Verilog) Backend Audit Report](./RTL_BACKEND_REPORT.md)
- [Stdlib & 53 Boards (English)](./STDLIB_AND_53_BOARDS.md) | [বাংলা](./STDLIB_AND_53_BOARDS.bn.md)
- [Documentation Index](../README.md)
