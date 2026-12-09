; std::math ? Intel 8085A 8-bit Arithmetic Routines
; Input: 80F0H = val, 80F1H = min, 80F2H = max -> Output: A
FN_ASTER_CLAMP_U8:
        LDA 80F1H
        MOV B, A            ; B = min
        LDA 80F0H           ; A = val
        CMP B
        JNC CLAMP_CHK_MAX
        MOV A, B            ; val < min -> return min
        RET
CLAMP_CHK_MAX:
        LDA 80F2H
        MOV B, A            ; B = max
        LDA 80F0H
        CMP B
        JC  CLAMP_DONE
        MOV A, B            ; val >= max -> return max
CLAMP_DONE:
        RET

; Input: 80F0H = numerator, 80F1H = denominator -> Output: A = quotient
FN_ASTER_DIV_U8:
        LDA 80F1H
        MOV B, A            ; B = denominator
        LDA 80F0H           ; A = numerator
        MVI C, 00H          ; C = quotient
DIV_U8_LOOP:
        CMP B
        JC  DIV_U8_END
        SUB B
        INR C
        JMP DIV_U8_LOOP
DIV_U8_END:
        MOV A, C
        RET
