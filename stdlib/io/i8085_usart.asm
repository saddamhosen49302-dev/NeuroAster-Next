; std::io ? Intel 8251A USART Driver (Data @ 0x8110, Status/Ctrl @ 0x8111)
FN_ASTER_UART_INIT:
        MVI A, 4EH          ; 8N1 Async Mode, 16x Baud
        STA 8111H
        MVI A, 15H          ; Enable TX/RX
        STA 8111H
        RET

FN_ASTER_UART_WRITE_BYTE:
        LDA 80F0H           ; Load byte argument from ABI slot
        STA 8110H           ; Transmit via 8251A Data Register
        RET
