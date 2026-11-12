# aster-hal

Hardware Abstraction Layer for MCUs. Traits + per-MCU implementations.

## API

    trait GpioOut {
        fn init(self) -> int;
        fn high(self) -> int;
        fn low(self) -> int;
        fn toggle(self) -> int;
    }

    struct Pin { port: int, pin: int }

## Usage (STM32F4 Discovery, green LED = PA5)

    let led = Pin { port: 0, pin: 5 };
    led.init();
    let mut i = 0;
    while i < 10 {
        led.toggle();
        delay_ms(500);
        i = i + 1;
    }

## Ports/pins

| Port | Value |
|------|-------|
| A | 0 |
| B | 1 |
| C | 2 |
| D | 3 |
| E | 4 |

## Backends

- STM32F4 (implemented, v0.1)
- AVR (planned, v0.2)