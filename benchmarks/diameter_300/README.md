# Diameter 300 Benchmark

## Purpose

Compare execution speed, compile speed, and binary size across C, Rust, and Aster (Rust-like language transpiling to C).

## Scenario

Compute the area of a 300mm-diameter circle: area = pi * (300/2)^2 = 70685.83 mm^2, then accumulate over 100 million iterations.

expected_output = 7068583.463785

CPU-bound FP64 loop - measures raw CPU throughput, not language semantics.

## Files

- bench.c: hand-written C reference
- bench.rs: hand-written Rust reference
- bench.ast: Aster source
- bench_aster.c: Aster-generated C (asterc output)

## Environment

- Windows (MSYS2)
- gcc 16.2.0
- rustc 1.99.0
- asterc (NeuroAster, target/release/asterc.exe)
- Go: NOT installed on this system

## Build

cd benchmarks/diameter_300
gcc -O2 bench.c -o bench_c.exe
rustc -O bench.rs -o bench_rust.exe
..\..\target\release\asterc.exe bench.ast --target host -o bench_aster.c
gcc -O2 bench_aster.c -o bench_aster.exe

## Results (2026-11-08)

### Output correctness

All 3 binaries print 7068583.463785 - verified identical.

### Compile time (3-run avg)

| Language | Compile |
|----------|---------|
| C (gcc -O2)            | 248.1 ms |
| Aster (asterc+gcc -O2) | 247.9 ms |
| Rust (rustc -O)        | 297.6 ms |

### Execution time (5-run avg)

| Language | Avg      | Min      |
|----------|----------|----------|
| Rust     | 145.89 ms | 145.30 ms |
| C        | 146.12 ms | 145.41 ms |
| Aster    | 150.73 ms | 145.00 ms |

All within noise - the loop is CPU-bound.

### Binary size

| Language | Size | Relative |
|----------|------|----------|
| C        | 39,104 B (38.2 KB) | baseline |
| Aster    | 39,104 B (38.2 KB) | identical |
| Rust     | 153,088 B (149.5 KB) | 4x bigger |

## Interpretation

- Aster compile speed = C (astrc overhead negligible vs gcc)
- Aster binary size = C (same gcc post-optimization)
- Aster execution = C (same emitted FP64 instruction)
- Rust slower to compile (+20%) and bigger binary (4x) - expected; Rust ships panic machinery even for trivial programs

Not proven by this benchmark: that Aster is faster than Rust at execution - the loop is CPU-bound, both compile to equivalent code.

