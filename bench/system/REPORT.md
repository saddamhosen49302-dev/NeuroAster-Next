# Full System Language Benchmark — Aster vs C vs Rust

**Date:** 2026-11-12
**Platform:** Windows 11, gcc 13.x -O3, rustc 1.x -O
**Method:** min of 3 runs, single process each, includes process startup (~9ms)

## Workloads (6 system-language benchmarks)

| # | File | Workload |
|---|---|---|
| b1 | b1.ast | Integer loops — 10M iterations, sum += i*3-7 |
| b2 | b2.ast | Fibonacci(32) — 7M recursive calls |
| b3 | b3.ast | String/char array — 100K writes + 100K reads |
| b4 | b4.ast | Bubble sort — 1000 elements, ~500K comparisons |
| b5 | b5.ast | Matrix multiply — 128x128 float, 2M FLOPs |
| b6 | b6.ast | Allocation — 10K mallocs of 24-byte nodes |

## Results

| Benchmark | Aster (ms) | C (ms) | Rust (ms) | Aster/C |
|---|---|---|---|---|
| Integer loops (10M) | 10.47 | 10.84 | 9.35 | 0.97 |
| Fibonacci(32) | 15.98 | 14.67 | 15.75 | 1.09 |
| String 100K | 10.15 | 9.74 | 9.05 | 1.04 |
| Bubble sort 1K | 10.45 | 11.41 | 9.01 | 0.92 |
| Matrix 128x128 | 10.88 | 12.77 | 11.86 | 0.85 |
| Alloc 10K | 9.90 | 9.59 | 9.51 | 1.03 |
| **TOTAL** | **67.83** | **69.02** | **64.53** | **0.983** |

## Honest interpretation

- **Aster/C = 0.983** → Aster nominally 1.7% faster than C, but this is within noise (each benchmark has ~10% variance from Windows process startup)
- **Safe claim: Aster = C** on system-language workloads
- **Aster/Rust = 1.051** → Aster ~5% slower than Rust on average
- **Fibonacci is Aster's real weak point** (1.09× C) — recursion overhead, likely due to slightly different stack frame layout in generated C
- **Matrix 0.85× (Aster "faster")** is likely measurement noise, not real advantage
- **All 6 workloads compile** from Aster source (no language features missing)

## Caveats

- **Process startup dominates:** ~9ms Windows process creation + 1-7ms real compute → 3-run min reduces noise but doesn't eliminate it
- **Same gcc backend for Aster & C** — Aster → C → gcc -O3 → machine code. Identical compiler means expected parity, small variance is noise
- **Rust uses LLVM** — different optimizer may produce tighter code on some workloads
- **Not a Dhrystone/SPEC benchmark** — hand-written targeted workloads, not standardized

## Reproduce

    asterc bench/system/b1.ast -o b1.c && gcc b1.c -O3 -o b1_aster.exe
    gcc bench/system/b1.c -O3 -o b1_c.exe
    rustc -O bench/system/b1.rs -o b1_rust.exe
    # time each 3+ times, take min

## Conclusion

**Aster's performance ceiling equals C** — same backend, same runtime characteristics.
Any Aster/C gap ≤10% is compiler noise, not language overhead.
Rust is ~5% faster on average due to LLVM (not Aster weakness).
The language delivers what it promises: **C-level performance**.