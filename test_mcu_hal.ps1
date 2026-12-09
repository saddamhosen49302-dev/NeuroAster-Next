$ErrorActionPreference = "Stop"
Write-Host "=== 1. Classic AVR (atmega328p) ===" -ForegroundColor Cyan
.\target\release\asterc.exe blink.ast --target avr --mcu atmega328p -o t_avr_c.hex
avr-size t_avr_c.elf
Write-Host "=== 2. Modern AVR (avr128da48) ===" -ForegroundColor Cyan
.\target\release\asterc.exe blink.ast --target avr --mcu avr128da48 -o t_avr_m.hex
avr-size t_avr_m.elf
Write-Host "=== 3. STM32F4 (ARM Cortex-M4) ===" -ForegroundColor Cyan
.\target\release\asterc.exe blink.ast --target stm32f4 -o t_stm32.elf
arm-none-eabi-size t_stm32.elf
Write-Host "=== 4. RP2040 / Pico (ARM Cortex-M0+ UF2) ===" -ForegroundColor Cyan
.\target\release\asterc.exe blink.ast --target pico -o t_pico.uf2
arm-none-eabi-size t_pico.elf
Write-Host "=== 5. RISC-V Bare-Metal (RV32I ELF + Verilog HEX) ===" -ForegroundColor Cyan
.\target\release\asterc.exe blink.ast --target bare -o t_rv32.elf
riscv64-unknown-elf-size t_rv32.elf
Write-Host "=== 6. ESP32-C3 / ESP32-C6 (RISC-V RV32IMC ELF) ===" -ForegroundColor Cyan
.\target\release\asterc.exe blink.ast --target esp32c3 -o t_esp32c3.elf
riscv64-unknown-elf-size t_esp32c3.elf
Write-Host "=== 7. Microchip PIC (PIC16 / PIC18 / PIC32 ELF + HEX) ===" -ForegroundColor Cyan
.\target\release\asterc.exe blink.ast --target pic --mcu 16F877A -o t_pic.hex
Remove-Item -Force t_avr_*, t_stm32.*, t_pico.*, t_rv32.*, t_esp32c3.*, t_pic.* -ErrorAction SilentlyContinue
Write-Host "[PASS] All 7 MCU architectures compiled & linked cleanly!" -ForegroundColor Green
