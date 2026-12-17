# NeuroAster-Next (`aster`) — Getting Started & How It Works

## 1. What Problem It Solves
NeuroAster-Next compiles `.ast` programs and ML/SNN models across software, microcontrollers, industrial PLCs, and FPGA/ASIC Verilog RTL while checking memory, stack, and recursion safety.

## 2. Run Existing Verification Tests
```powershell
cd C:\Users\hp\NeuroAster-Next
cargo test --lib e2e_all_six_backends_tests
```

## 3. Search & Inspect the 80,003-Library Registry
```powershell
Invoke-RestMethod -Uri "[http://127.0.0.1:7878/api/stats](http://127.0.0.1:7878/api/stats)"
Invoke-RestMethod -Uri "[http://127.0.0.1:7878/api/search?q=snn&backend=verilog&limit=5](http://127.0.0.1:7878/api/search?q=snn&backend=verilog&limit=5)"
```

## 4. Available Targets
- **Software / Cross-Platform:** Host C, LLVM IR, WASM, Linux, Windows, Android
- **Microcontrollers:** STM32F4, AVR (ATmega), Intel 8085, bare-metal targets
- **Industrial & Hardware:** IEC 61131-3 PLC Structured Text, Verilog RTL (SNN/MAC)
