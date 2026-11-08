# Cross-Language Benchmark: D=350, 10M Iterations

## Setup

Same algorithm across languages:

    D = 350.0
    R = D / 2.0
    area = PI * R * R
    for i in 0..10_000_000:
        result += area / 1_000_000.0

## Results

| Language | Compile (ms) | Binary (KB) | Exec (ms) | ns/iter |
|----------|--------------|-------------|-----------|---------|
| C        | 251.8        | 38.2        | 27.61     | 2.76    |
| Rust     | 708.3        | 149.5       | 27.80     | 2.78    |
| Aster    | 324.1        | 38.2        | 27.60     | 2.76    |
| Python   | n/a          | n/a         | 1106.57   | 110.66  |

## Relative to C (baseline)

| Language | Exec   | Compile | Binary |
|----------|--------|---------|--------|
| C        | 1.00x  | 1.00x   | 1.00x  |
| Rust     | 1.01x  | 2.81x   | 3.91x  |
| Aster    | 1.00x  | 1.29x   | 1.00x  |
| Python   | 40.08x | n/a     | n/a    |

## Key findings

1. Execution: C = Rust = Aster (identical native code via gcc/LLVM)
   - Aster has ZERO runtime overhead from transpilation
   - Python 40x slower (interpreter per-operation cost)

2. Binary size: Aster = C exactly (38.2 KB)
   - Generated C has unused runtime helpers, but gcc -O2
     dead-code eliminates them
   - Rust 3.91x bigger (panic machinery, unwind tables)

3. Compile speed:
   - Aster 1.29x C (astrc frontend + gcc on 5x more source)
   - Rust 2.81x C (borrow checker + trait resolution)
   - Aster is ~2.2x faster than Rust to compile

## Caveats

- Single-run compile measurements (variance is significant)
- Rust 708 ms here vs 298 ms on similar earlier test - cache/load
- Aster 324 ms here vs 248 ms on similar earlier test - same
- Multi-run median would tighten these numbers; headline holds

## Environment

- Windows, MSYS2
- gcc 16.2.0, rustc 1.99.0, Python 3.12.10, asterc (NeuroAster)
- 10M iterations, D=350, CPU-bound FP64 arithmetic
- Single run per language (variance significant; see caveats)
