# aster-hal

Hardware Abstraction Layer for MCUs. Trait-based peripheral abstraction.

## Peripheral traits

| Trait | Peripheral | Since |
|-------|-----------|-------|
| `GpioOut` | Digital output (high/low/toggle) | v0.1 |
| `Uart` | Serial TX/RX (putc/getc) | v0.2 |
| `Spi` | SPI master (transfer) | v0.3 |
| `Adc` | 12-bit single-shot (0-4095) | v0.3 |
| `Timer` | PWM output (0-100% duty) | v0.3 |

## Usage

    let led = Pin { port: 0, pin: 5 };
    led.init();
    led.toggle();
    hal_delay_ms(500);

## Ports / pins

| Port | Value |
|------|-------|
| A | 0 |
| B | 1 |
| C | 2 |
| D | 3 |
| E | 4 |

## AVR ATmega328P ports

| Port | Value |
|------|-------|
| B (PB0-7, PB5 = Arduino onboard LED) | 0 |
| C (PC0-6) | 1 |
| D (PD0-7) | 2 |

## Verified sizes

| Demo | .elf text | .hex |
|------|-----------|------|
| STM32F4 GPIO blink | 692 B | — |
| STM32F4 UART echo | 1216 B | — |
| STM32F4 SPI | 960 B | — |
| STM32F4 ADC | 564 B | — |
| STM32F4 Timer PWM | 840 B | — |
| **AVR blink (ATmega328P)** | **414 B** | **1200 B** |

## Verified sizes (STM32F4, bare-metal)

| Demo | Text | Insns |
|------|------|-------|
| GPIO blink | 692 B | 115 |
| UART echo | 1216 B | 257 |
| SPI transfer | 960 B | 199 |
| ADC read | 564 B | 65 |
| Timer PWM | 840 B | 154 |

## Build

Requires tools/mcu-stm32f4/ in repo root. C shims are auto-globbed.

    asterpkg build --target stm32f4

## Known limitations

- No volatile in Aster — register access via C shims
- UART: polling only (no RX interrupt)
- ADC: single-shot polled
- SPI: master only
- BRR hardcoded for 16 MHz APB clock