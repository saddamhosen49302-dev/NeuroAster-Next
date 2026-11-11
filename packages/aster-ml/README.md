# aster-ml

Core Machine Learning primitives for the Aster language.

## What's inside

Activation functions, loss functions, and array/matrix helpers that
any ML code in Aster needs.

| Category | Functions |
|---|---|
| Activation | `sigmoid`, `sigmoid_pade` (no libm), `relu`, `tanh_act` |
| Loss | `mse`, `bce` (binary cross-entropy) |
| 1D helpers | `dot`, `argmax`, `max_val` |
| 2D helpers | `matmul_2d` (row-major, m x k * k x n) |
| Optimizer | `sgd_step` |

## Install

    asterpkg add aster-ml

Then in your code, call e.g. `sigmoid(x)`.

## Two sigmoid variants

- `sigmoid(x)` — uses `exp()` FFI. Fast, accurate, needs libm. Use on
  desktop / server / WASM.
- `sigmoid_pade(x)` — Pade tanh approximation, pure arithmetic, no libm
  dependency. Use on STM32F4, AVR, or any bare-metal target.

Both produce equivalent outputs (Pade error < 1e-3 over [-4, 4]).

## Example

    extern "C" {
        fn exp(x: float) -> float;
        fn log(x: float) -> float;
    }

    fn main() -> int {
        let x = sigmoid(0.0);       // 0.5
        let y = sigmoid_pade(0.0);  // ~0.5
        print_float(x);
        print_float(y);
        return 0;
    }

## Verified deployment targets

- Native C (desktop) via `asterc --target host`
- WASM (browser) via `asterc --target wasm`
- STM32F4 bare-metal via `asterpkg build --target stm32f4`

Same source, same weights, three runtimes.