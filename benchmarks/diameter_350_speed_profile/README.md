# Diameter 350 Speed Profile

## Part 1: Phase breakdown at D=350

| Phase | Avg (5 runs) | % |
|-------|--------------|---|
| astrc (parse+sema+codegen) | 16.5 ms | 3.3% |
| gcc -O2 | 310.4 ms | 61.5% |
| Execution (100M) | 178 ms | 35.2% |

## Part 2: Compiler speed vs program size

| Nodes | astrc (ms) | Speed (nodes/ms) |
|-------|------------|------------------|
| 1 | 16.34 | 0.061 |
| 5 | 12.95 | 0.386 |
| 10 | 13.68 | 0.731 |
| 25 | 13.45 | 1.858 |
| 50 | 14.92 | 3.35 |
| 100 | 17.2 | 5.813 |
| 150 | 26.39 | 5.684 |
| 200 | 25.37 | 7.884 |
| 300 | 34.79 | 8.623 |
| 350 | 43.32 | 8.079 |

Speed range: 0.061 to 8.079 nodes/ms (132.4x amortization)

Interpretation: for small programs, fixed startup dominates (low nodes/ms).
For large programs, per-node processing dominates (high nodes/ms).
This is expected behavior - fixed compiler overhead amortized across work.
