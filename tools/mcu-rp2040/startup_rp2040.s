.syntax unified
.cpu cortex-m0plus
.thumb

.section .boot2, "ax"
.global _boot2_start
.type _boot2_start, %function
_boot2_start:
    /* Minimal RP2040 boot2 stub for linking / QSPI pass-through */
    push {lr}
    bl _boot2_end
    pop {pc}
_boot2_end:
    bx lr

.section .vectors, "ax"
.global __Vectors
__Vectors:
    .word __StackTop
    .word Reset_Handler
    .word NMI_Handler
    .word HardFault_Handler
    .space (48 - 4) * 4

.section .text
.global Reset_Handler
.type Reset_Handler, %function
Reset_Handler:
    /* Copy .data from FLASH to RAM */
    ldr r0, =__data_start__
    ldr r1, =__data_end__
    ldr r2, =__data_load__
.L_copy_data:
    cmp r0, r1
    bcs .L_copy_done
    ldr r3, [r2]
    str r3, [r0]
    adds r0, #4
    adds r2, #4
    b .L_copy_data
.L_copy_done:

    /* Zero .bss */
    ldr r0, =__bss_start__
    ldr r1, =__bss_end__
    movs r2, #0
.L_zero_bss:
    cmp r0, r1
    bcs .L_zero_done
    stmia r0!, {r2}
    b .L_zero_bss
.L_zero_done:

    bl main
.L_halt:
    wfi
    b .L_halt

.thumb_func
.global NMI_Handler
NMI_Handler:
    b .L_halt

.thumb_func
.global HardFault_Handler
HardFault_Handler:
    b .L_halt
