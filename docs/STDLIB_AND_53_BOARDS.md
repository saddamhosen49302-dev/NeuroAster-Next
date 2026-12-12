# NeuroAster-Next - Standard Library & 53-Target Hardware Reference

**Version:** v0.1.0-alpha.58 | **Targets:** 53 Chip & Board Aliases

## 1. Standard Library Modules
- **math**: abs, min, max, clamp, sqrt_i32, sin_q15, cos_q15
- **gpio**: mode(pin,dir), write(pin,val), read(pin), toggle(pin), delay_ms(ms)
- **uart**: init(baud), write_byte(b), read_byte(), available()
- **gfx**: init(w,h), clear(rgb), pixel(x,y,rgb), rect(x,y,w,h,rgb), present()
- **plc**: ton(in,pt), tof(in,pt), ctu(cu,pv), coil(addr,state)

## 2. All 53 Chip & Board Aliases
- **Host**: host (.exe)
- **Linux / SBC**: linux, linux-x64, linux-x86_64, linux-arm64, pi, raspberrypi, pi-zero, pizero, pi1, armv6 (.elf)
- **Android**: android, android-so, android-apk, apk (.so / .apk)
- **ESP32 Xtensa**: esp32, esp32s3, esp32-xtensa (.bin / .elf, esp32.ld)
- **ESP32 RISC-V**: esp32c3, esp32c6, esp32-riscv (EM_RISCV ELF32)
- **STM32**: stm32, stm32f4 (.elf / .bin)
- **RP2040 / RP2350**: pico, rp2040, pico-w, picow, pico2, rp2350 (.elf / .uf2)
- **Microchip PIC**: pic, pic16, pic18, pic32 (Intel .hex)
- **AVR / Arduino**: avr, atmega328p, atmega328, avr128da48, uno, nano, mega, leonardo, atmega2560, atmega32u4 (.S / .hex)
- **Retro 8085**: 8085, i8085, mcs85 (.asm)
- **HDL / PLC / IR**: verilog (.v), llvm (.ll), wasm/wat (.wat), plc-st/plc (.st), bare (.elf)
