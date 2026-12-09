; std::hal ? Intel 8085A Native Driver (8255A PPI @ 0x8100, ADC0808 @ 0x8120)
FN_ASTER_PIN_MODE:
        MVI A, 80H          ; Port A = Output Mode
        STA 8103H           ; 8255A Control Word Register
        RET

FN_ASTER_DIGITAL_WRITE:
        LDA 80F1H           ; Load pin value (0 = LOW, 1 = HIGH, 2 = TOGGLE)
        CPI 02H
        JZ  HAL_TOGGLE_P5
        ORA A
        JZ  HAL_LOW_P5
        MVI A, 20H          ; Set Bit 5 (Pin 5 HIGH)
        STA 8100H
        RET
HAL_LOW_P5:
        MVI A, 00H          ; Clear Bit 5 (Pin 5 LOW)
        STA 8100H
        RET
HAL_TOGGLE_P5:
        LDA 8100H
        XRI 20H             ; Toggle Bit 5
        STA 8100H
        RET

FN_ASTER_ANALOG_READ:
        LDA 8120H           ; Read ADC0808 Conversion Register
        ADI 10H             ; Simulate ramp step for testbench
        STA 8120H
        RET

FN_ASTER_MILLIS:
        LDA 80FEH           ; Software tick counter
        ADI 7AH
        STA 80FEH
        RET
