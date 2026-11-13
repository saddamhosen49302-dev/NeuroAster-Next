; AVR context switch — full register save/restore + SP swap.
;
; void __aster_context_switch(uint16_t *old_sp_ptr, uint16_t new_sp)
;
; AVR C calling convention: r25:r24 = old_sp_ptr, r23:r22 = new_sp
;
; Stack layout after saving (from SP upward):
;   SP+0  = SREG     (last pushed)
;   SP+1  = r0
;   SP+2  = r1       (zero_reg)
;   SP+3  = r2
;   ...
;   SP+32 = r31
;   SP+33 = return address low  (from original rcall)
;   SP+34 = return address high

.text
.global __aster_context_switch
.type   __aster_context_switch, @function

__aster_context_switch:
    ; Save all registers
    push r31
    push r30
    push r29
    push r28
    push r27
    push r26
    push r25
    push r24
    push r23
    push r22
    push r21
    push r20
    push r19
    push r18
    push r17
    push r16
    push r15
    push r14
    push r13
    push r12
    push r11
    push r10
    push r9
    push r8
    push r7
    push r6
    push r5
    push r4
    push r3
    push r2
    push r1
    push r0
    in   r0, 0x3F           ; SREG
    push r0

    ; Save current SP to *old_sp_ptr
    movw r30, r24           ; Z = old_sp_ptr
    in   r0, 0x3D           ; SPL
    st   Z+, r0
    in   r0, 0x3E           ; SPH
    st   Z,  r0

    ; Load new SP from r23:r22
    movw r30, r22           ; Z = &new_sp
    ld   r0, Z+
    out  0x3D, r0           ; SPL
    ld   r0, Z
    out  0x3E, r0           ; SPH

    ; Restore in reverse order
    pop  r0
    out  0x3F, r0           ; SREG
    pop  r0
    pop  r1
    pop  r2
    pop  r3
    pop  r4
    pop  r5
    pop  r6
    pop  r7
    pop  r8
    pop  r9
    pop  r10
    pop  r11
    pop  r12
    pop  r13
    pop  r14
    pop  r15
    pop  r16
    pop  r17
    pop  r18
    pop  r19
    pop  r20
    pop  r21
    pop  r22
    pop  r23
    pop  r24
    pop  r25
    pop  r26
    pop  r27
    pop  r28
    pop  r29
    pop  r30
    pop  r31
    ret
