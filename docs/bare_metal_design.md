
# Bare-Metal Target Design

Status: pending implementation
First MCU: STM32F4 (ARM Cortex-M4)
Effort estimate: 3-5 sessions for first LED blink

## Goal

Compile a subset of Aster programs to run on bare-metal microcontrollers
(STMicroelectronics STM32, Raspberry Pi Pico RP2040, ESP32, etc.) with
no libc, no OS, and direct hardware access via FFI.

## Scope (from 2026-11-11 investigation)

Aster source files in repo, split by bare-compat:
- 48 files (40%) are bare-compatible: no print_int/print_str/print,
  no Vec/String/HashMap, no dynamic allocation
- 69 files (60%) need runtime support (any of the above)

Bare-compatible subset uses:
- int/float/bool/char scalar types
- structs, enums, impl methods
- generic fns, generic structs
- match, if/while/for
- extern "C" FFI (this is the primary hardware interface)

NOT supported bare (until runtime shim):
- print_int / print_str / print (uses printf)
- String type (uses malloc + strdup)
- Vec / HashMap (uses malloc/calloc/realloc)
- File I/O (uses fopen)
- panic handler (uses exit/fprintf)

## Runtime contract for bare mode

A bare-mode Aster program declares these as extern "C" fns (user provides
the C implementations, one file per MCU):

  _start / Reset_Handler   entry point (startup.s)
  print_int(int64_t)        optional, wired to UART by user
  print_str(const char*)    optional
  malloc / calloc / realloc optional, or use static buffers
  strlen / memcpy / memset  optional, or inline via -ffreestanding

If the program does NOT use any print/Vec/String, no runtime needed --
it is pure compute + FFI. That is the 48-file target.

## Codegen changes needed in compiler/src/codegen/c.rs

1. New --target bare flag on asterc (parallel to --target host/avr)
2. In emit_file (line ~578), skip these includes when bare:
   - stdio.h (line 580)
   - stdlib.h (line 1365)
   - string.h (line 1366)
   Keep: stdint.h, stdbool.h (freestanding headers, always available)
3. In emit_fn_body helpers block, when bare:
   - Skip aster_strdup, aster_strcat, aster_strcat_inplace
   - Skip aster_enum_str
   - Skip aster_await_* helpers (or keep, they are pure C)
4. In emit_expr Call builtin handler, when bare:
   - print_int/print_str/print_bool/print_float/print_char: emit
     error "print_* not available in bare mode; use extern FFI"
   - strdup implicit (String literal): emit error "String not available
     in bare mode"
5. Link step: no -lm, no -static (bare linker script provided by MCU
   package)

## STM32F4 minimal package (asterpkg --target stm32f4)

Package layout:

stm32f4/
  aster.toml              kind="target", cpu="cortex-m4", toolchain=arm-none-eabi-gcc
  startup_stm32f4.s       Vector table (128 entries) + Reset_Handler -> main
  stm32f4.ld              FLASH@0x08000000 1MB, RAM@0x20000000 192KB
  uart_stub.c             minimal_printf -> USART2 write byte (register-level)
  gpio_hal.c              ext_gpio_set(pin, val) -> GPIOA->ODR bit

Aster user program (blink.ast):

  extern "C" {
      fn ext_gpio_set(pin: int, val: int) -> unit;
      fn ext_delay_ms(ms: int) -> unit;
  }
  fn main() -> int {
      while 1 == 1 {
          ext_gpio_set(13, 1);
          ext_delay_ms(500);
          ext_gpio_set(13, 0);
          ext_delay_ms(500);
      }
      return 0;
  }

Build command (once asterpkg --target support lands):

  asterpkg build --target stm32f4
  -> asterc blink.ast --target bare --emit c -o blink.c
  -> arm-none-eabi-gcc blink.c uart_stub.c gpio_hal.c startup_stm32f4.s
     -T stm32f4.ld -o blink.elf -ffreestanding -nostdlib
  -> arm-none-eabi-objcopy -O binary blink.elf blink.bin
  asterpkg flash --target stm32f4
  -> st-flash write blink.bin 0x08000000

## Session plan (incremental, verified per session)

Session A -- asterc --target bare flag:
  - Add Bare to Target enum
  - Skip 3 includes when bare
  - Emit error on print_*/String usage in bare
  - Verification: compile a no-print fn-only program to C, check output
    has no stdio/stdlib/string includes, links with -ffreestanding

Session B -- minimal STM32F4 package:
  - tools/mcu-stm32f4/ directory
  - startup_stm32f4.s (vendor vector table copy)
  - stm32f4.ld (vendor memory map copy)
  - uart_stub.c, gpio_hal.c (30-50 lines each)
  - Verification: manual arm-none-eabi-gcc build of a bare Aster program,
    st-flash write, LED blink on real Blue Pill

Session C -- asterpkg --target support:
  - [target] section in aster.toml
  - kind="target" package discovery
  - asterc invocation with --target bare
  - arm-none-eabi-gcc invocation with MCU-specific startup/linker/HAL
  - Verification: asterpkg build --target stm32f4 + asterpkg flash

Session D (optional) -- UART printf shim:
  - Implement minimal_printf in uart_stub.c
  - Re-enable print_int in bare mode pointing to it
  - 60% of Aster files become bare-compatible instead of 40%

## Non-goals for v1

- Interrupt handlers in Aster (use FFI to C handlers)
- Async runtime on MCU (eager await is identity, no suspend)
- Dynamic allocation on MCU (static buffers only in v1)
- String type on MCU (ASCII C strings via FFI)
- Multi-core (RP2040 dual core, ESP32 dual core) in v1
- RTOS integration (FreeRTOS, Zephyr) -- separate project

## Reference: arm-none-eabi-gcc installed

Verified on this machine:
  arm-none-eabi-gcc.exe (GCC) 16.1.0
  arm-none-eabi-objcopy.exe: present
  st-flash.exe v1.8.0: present
  PATH: msys64/ucrt64/bin already included

No additional toolchain install needed for STM32F4 development.
