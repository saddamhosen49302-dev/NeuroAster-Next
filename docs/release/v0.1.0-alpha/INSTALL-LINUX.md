# Building NeuroAster on Linux

## From tar.gz archive

    tar -xzf NeuroAster-v0.1.0-alpha.2-*.tar.gz
    cd NeuroAster-Next
    cargo build --release -p asterc
    ./target/release/asterc examples/cookbook/01_hello.ast -o hello.c
    gcc hello.c -o hello
    ./hello

## From bare git repo (with full history + tags)

    git clone /path/to/aster.git NeuroAster-Restored
    cd NeuroAster-Restored
    git checkout v0.1.0-alpha.2
    cargo build --release -p asterc

## Python tools (ONNX transpiler)

    pip install -r tools/requirements.txt

## Backend targets

    --target host     → C (native, full)
    --target wasm     → WebAssembly (48.9% features)
    --target avr      → ATmega328P (75.6%)
    --target plc-st   → IEC 61131-3 (73.3%)
    --target verilog  → RTL (88.9%)
    --target llvm     → LLVM IR (partial, 48.9%)
    --target bare     → STM32F4 bare-metal (88.9%)

## Tests

    cargo test --lib           # 632 pass, 4 documented ignore
    cargo test --test e2e      # 37 pass
    cargo test -p aster-lsp    # 24 pass
    cargo test -p asterpkg     # 15 pass
    pwsh -File smoke.ps1       # 57 pass (Linux: use pwsh)

## Known gaps (v0.1.0-alpha.2)

See docs/release/v0.1.0-alpha/RELEASE_NOTES.md
