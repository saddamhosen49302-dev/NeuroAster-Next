; D3 preemptive context switch. Called from within a signal-attribute
; ISR (which already saved regs + SREG + PC on the current task's stack).
;
; void __aster_ctx_swap_isr(uint16_t *old_sp_ptr, uint16_t new_sp);
;   r25:r24 = old_sp_ptr
;   r23:r22 = new_sp
;
; Only saves SP → the entire ISR frame becomes the task's saved state.
; On resume, `ret` unwinds the new task's saved chain:
;   [aster_preempt] -> [ISR epilogue] -> [reti] -> task code

.text
.global __aster_ctx_swap_isr
.type   __aster_ctx_swap_isr, @function

__aster_ctx_swap_isr:
    movw r30, r24                ; Z = old_sp_ptr
    in   r0, 0x3d                ; SPL
    st   Z+, r0
    in   r0, 0x3e                ; SPH
    st   Z, r0
    movw r30, r22                ; Z = &new_sp
    ld   r0, Z+
    out  0x3d, r0                ; SPL = new
    ld   r0, Z
    out  0x3e, r0                ; SPH = new
    ret