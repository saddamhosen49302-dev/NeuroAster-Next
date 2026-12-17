# Parameterized Benchmark & Issue Diagnostic Report

- **Timestamp:** 2026-12-17 16:42:38
- **Backends Tested:** host, wasm, avr, plc-st, verilog, llvm
- **Iterations / Sample:** 5 (after 1 warmup)
- **Slow Threshold:** 200 ms

## 1. Detected Issues & Root Causes
- [SLOW > ms] arith_mix.ast | backend=host | median=86.78ms max=88.79ms
- [SLOW > ms] arith_mix.ast | backend=wasm | median=86.52ms max=104.33ms
- [SLOW > ms] arith_mix.ast | backend=avr | median=1414.62ms max=1630.23ms
- [SLOW > ms] arith_mix.ast | backend=plc-st | median=88.21ms max=90.6ms
- [SLOW > ms] arith_mix.ast | backend=verilog | median=98.25ms max=112.94ms
- [SLOW > ms] arith_mix.ast | backend=llvm | median=86.22ms max=107.65ms
- [SLOW > ms] cnn_conv2d_f32.ast | backend=host | median=110.31ms max=131.79ms
- [SLOW > ms] cnn_conv2d_f32.ast | backend=wasm | median=97.84ms max=113.56ms
- [SLOW > ms] cnn_conv2d_f32.ast | backend=avr | median=1604.49ms max=2061.15ms
- [SLOW > ms] cnn_conv2d_f32.ast | backend=plc-st | median=98.93ms max=119.83ms
- [SLOW > ms] cnn_conv2d_f32.ast | backend=verilog | median=97.62ms max=113.63ms
- [SLOW > ms] cnn_conv2d_f32.ast | backend=llvm | median=100.58ms max=154.11ms
- [SLOW > ms] cnn_conv2d_int8.ast | backend=host | median=159.31ms max=214.83ms
- [SLOW > ms] cnn_conv2d_int8.ast | backend=wasm | median=101.52ms max=109.34ms
- [SLOW > ms] cnn_conv2d_int8.ast | backend=avr | median=1720.14ms max=2108.89ms
- [SLOW > ms] cnn_conv2d_int8.ast | backend=plc-st | median=112.67ms max=125.95ms
- [SLOW > ms] cnn_conv2d_int8.ast | backend=verilog | median=203.59ms max=403.48ms
- [SLOW > ms] cnn_conv2d_int8.ast | backend=llvm | median=161.94ms max=253.51ms
- [SLOW > ms] fib35.ast | backend=host | median=123.13ms max=144.93ms
- [SLOW > ms] fib35.ast | backend=wasm | median=135.17ms max=151.33ms
- [SLOW > ms] fib35.ast | backend=avr | median=1544.19ms max=1974.05ms
- [SLOW > ms] fib35.ast | backend=plc-st | median=89.55ms max=132.76ms
- [SLOW > ms] fib35.ast | backend=verilog | median=84.58ms max=89.14ms
- [SLOW > ms] fib35.ast | backend=llvm | median=128.12ms max=130.54ms
- [SLOW > ms] nn_mlp_onnx.ast | backend=host | median=86.34ms max=101.83ms
- [SLOW > ms] nn_mlp_onnx.ast | backend=wasm | median=85.17ms max=89.03ms
- [SLOW > ms] nn_mlp_onnx.ast | backend=avr | median=1915.97ms max=2338.04ms
- [SLOW > ms] nn_mlp_onnx.ast | backend=plc-st | median=111.82ms max=118.43ms
- [SLOW > ms] nn_mlp_onnx.ast | backend=verilog | median=91.72ms max=123.47ms
- [SLOW > ms] nn_mlp_onnx.ast | backend=llvm | median=107.16ms max=123.33ms
- [SLOW > ms] snn_lif_sim.ast | backend=host | median=131.95ms max=154.48ms
- [SLOW > ms] snn_lif_sim.ast | backend=wasm | median=99.76ms max=109.47ms
- [SLOW > ms] snn_lif_sim.ast | backend=avr | median=1390.92ms max=1526.38ms
- [SLOW > ms] snn_lif_sim.ast | backend=plc-st | median=86.73ms max=88.21ms
- [SLOW > ms] snn_lif_sim.ast | backend=verilog | median=85.69ms max=112.39ms
- [SLOW > ms] snn_lif_sim.ast | backend=llvm | median=84.53ms max=91.58ms

## 2. Results Matrix
| File | Backend | Median (ms) | Max (ms) | Status | Detail |
| :--- | :--- | :---: | :---: | :--- | :--- |
| arith_mix.ast | host | 86.78 | 88.79 | **PASS** |  |
| arith_mix.ast | wasm | 86.52 | 104.33 | **PASS** |  |
| arith_mix.ast | avr | 1414.62 | 1630.23 | **PASS** |  |
| arith_mix.ast | plc-st | 88.21 | 90.6 | **PASS** |  |
| arith_mix.ast | verilog | 98.25 | 112.94 | **PASS** |  |
| arith_mix.ast | llvm | 86.22 | 107.65 | **PASS** |  |
| cnn_conv2d_f32.ast | host | 110.31 | 131.79 | **PASS** |  |
| cnn_conv2d_f32.ast | wasm | 97.84 | 113.56 | **PASS** |  |
| cnn_conv2d_f32.ast | avr | 1604.49 | 2061.15 | **PASS** |  |
| cnn_conv2d_f32.ast | plc-st | 98.93 | 119.83 | **PASS** |  |
| cnn_conv2d_f32.ast | verilog | 97.62 | 113.63 | **PASS** |  |
| cnn_conv2d_f32.ast | llvm | 100.58 | 154.11 | **PASS** |  |
| cnn_conv2d_int8.ast | host | 159.31 | 214.83 | **PASS** |  |
| cnn_conv2d_int8.ast | wasm | 101.52 | 109.34 | **PASS** |  |
| cnn_conv2d_int8.ast | avr | 1720.14 | 2108.89 | **PASS** |  |
| cnn_conv2d_int8.ast | plc-st | 112.67 | 125.95 | **PASS** |  |
| cnn_conv2d_int8.ast | verilog | 203.59 | 403.48 | **PASS** |  |
| cnn_conv2d_int8.ast | llvm | 161.94 | 253.51 | **PASS** |  |
| fib35.ast | host | 123.13 | 144.93 | **PASS** |  |
| fib35.ast | wasm | 135.17 | 151.33 | **PASS** |  |
| fib35.ast | avr | 1544.19 | 1974.05 | **PASS** |  |
| fib35.ast | plc-st | 89.55 | 132.76 | **PASS** |  |
| fib35.ast | verilog | 84.58 | 89.14 | **PASS** |  |
| fib35.ast | llvm | 128.12 | 130.54 | **PASS** |  |
| nn_mlp_onnx.ast | host | 86.34 | 101.83 | **PASS** |  |
| nn_mlp_onnx.ast | wasm | 85.17 | 89.03 | **PASS** |  |
| nn_mlp_onnx.ast | avr | 1915.97 | 2338.04 | **PASS** |  |
| nn_mlp_onnx.ast | plc-st | 111.82 | 118.43 | **PASS** |  |
| nn_mlp_onnx.ast | verilog | 91.72 | 123.47 | **PASS** |  |
| nn_mlp_onnx.ast | llvm | 107.16 | 123.33 | **PASS** |  |
| snn_lif_sim.ast | host | 131.95 | 154.48 | **PASS** |  |
| snn_lif_sim.ast | wasm | 99.76 | 109.47 | **PASS** |  |
| snn_lif_sim.ast | avr | 1390.92 | 1526.38 | **PASS** |  |
| snn_lif_sim.ast | plc-st | 86.73 | 88.21 | **PASS** |  |
| snn_lif_sim.ast | verilog | 85.69 | 112.39 | **PASS** |  |
| snn_lif_sim.ast | llvm | 84.53 | 91.58 | **PASS** |  |
