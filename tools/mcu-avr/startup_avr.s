; ATmega328P minimal startup: init stack, call main
.section .vectors, "ax", @progbits
.global __vectors
__vectors:
    jmp __start

.section .text
.global __start
__start:
    ; Init SP to end of RAM (0x08FF for ATmega328P, 2KB RAM)
    ldi r16, 0xFF
    out 0x3D, r16       ; SPL = 0xFF
    ldi r16, 0x08
    out 0x3E, r16       ; SPH = 0x08
    call main
    ; If main returns, hang
1:  jmp 1b