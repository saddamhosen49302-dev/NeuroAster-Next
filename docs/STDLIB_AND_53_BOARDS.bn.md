# NeuroAster-Next - Bangla Standard Library & 53-Board Reference

**Version:** v0.1.0-alpha.58 | **Targets:** 53 Chip & Board Aliases

## 1. Stdlib Modules
- **math**: abs, min, max, clamp, sqrt_i32, sin_q15, cos_q15
- **gpio**: mode(pin,dir), write(pin,val), read(pin), toggle(pin), delay_ms(ms)
- **uart**: init(baud), write_byte(b), read_byte(), available()
- **gfx**: init(w,h), clear(rgb), pixel(x,y,rgb), rect(x,y,w,h,rgb), present()
- **plc**: ton(in,pt), tof(in,pt), ctu(cu,pv), coil(addr,state)

## 2. All 53 Targets
- **Host**: host | **Linux/Pi**: linux, linux-x64, linux-x86_64, linux-arm64, pi, raspberrypi, pi-zero, pizero, pi1, armv6
- **Android**: android, android-so, android-apk, apk | **ESP32**: esp32, esp32s3, esp32-xtensa, esp32c3, esp32c6, esp32-riscv
- **ARM/Pico**: stm32, stm32f4, pico, rp2040, pico-w, picow, pico2, rp2350, bare | **PIC**: pic, pic16, pic18, pic32
- **AVR/Arduino**: avr, atmega328p, atmega328, avr128da48, uno, nano, mega, leonardo, atmega2560, atmega32u4
- **Retro/HDL/PLC**: 8085, i8085, mcs85, verilog, llvm, wasm, wat, plc-st, plc
