; ATmega328P minimal startup with full vector table
; Each vector is 4 bytes (2-byte jmp + 2-byte nop padding is typical, but
; AVR-GCC jmp is 4 bytes so each entry is exactly 4 bytes in .vectors)
.section .vectors, "ax", @progbits
.global __vectors
__vectors:
    jmp __start          ; 0x00: Reset
    jmp __bad_isr        ; 0x04: INT0
    jmp __bad_isr        ; 0x08: INT1
    jmp __bad_isr        ; 0x0C: PCINT0
    jmp __bad_isr        ; 0x10: PCINT1
    jmp __bad_isr        ; 0x14: PCINT2
    jmp __bad_isr        ; 0x18: WDT
    jmp __bad_isr        ; 0x1C: TIMER2_COMPA
    jmp __bad_isr        ; 0x20: TIMER2_COMPB
    jmp __bad_isr        ; 0x24: TIMER2_OVF
    jmp __bad_isr        ; 0x28: TIMER1_CAPT
    jmp __bad_isr        ; 0x2C: TIMER1_COMPA
    jmp __bad_isr        ; 0x30: TIMER1_COMPB
    .weak __vector_13
    jmp __vector_13      ; 0x34: TIMER1_OVF  <-- our ISR
    jmp __bad_isr        ; 0x38: TIMER0_COMPA
    jmp __bad_isr        ; 0x3C: TIMER0_COMPB
    jmp __bad_isr        ; 0x40: TIMER0_OVF
    jmp __bad_isr        ; 0x44: SPI_STC
    jmp __bad_isr        ; 0x48: USART_RX
    jmp __bad_isr        ; 0x4C: USART_UDRE
    jmp __bad_isr        ; 0x50: USART_TX
    jmp __bad_isr        ; 0x54: ADC
    jmp __bad_isr        ; 0x58: EE_READY
    jmp __bad_isr        ; 0x5C: ANALOG_COMP
    jmp __bad_isr        ; 0x60: TWI
    jmp __bad_isr        ; 0x64: SPM_READY

.section .text
.global __start
__start:
    ldi r16, 0xFF
    out 0x3D, r16       ; SPL
    ldi r16, 0x08
    out 0x3E, r16       ; SPH
    call main
1:  jmp 1b

.global __bad_isr
__bad_isr:
    ; unexpected interrupt - hang
2:  jmp 2b

.weak __vector_13
.set __vector_13, __bad_isr
