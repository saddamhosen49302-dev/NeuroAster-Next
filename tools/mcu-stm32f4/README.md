# STM32F4 bare-metal package (minimal)

Target: STM32F407VG (Discovery board).

Files:
- startup_stm32f4.s : vector table + Reset_Handler + weak defaults
- stm32f4.ld        : FLASH 1MB @ 0x08000000, RAM 128KB @ 0x20000000, CCM 64KB
- stm32f4.h         : GPIOA / RCC register stubs
- gpio_hal.c        : gpio_init / gpio_toggle / delay_ms  (PA5 = green LED)

Build:
   asterc blink.ast --target bare -o blink.c
   arm-none-eabi-gcc -mcpu=cortex-m4 -mthumb -O2 -ffreestanding -nostdlib -nostartfiles -T stm32f4.ld -I . startup_stm32f4.s gpio_hal.c blink.c -o blink.elf

Flash (Discovery, via OpenOCD):
   openocd -f board/stm32f4discovery.cfg -c "program blink.elf verify reset exit"
