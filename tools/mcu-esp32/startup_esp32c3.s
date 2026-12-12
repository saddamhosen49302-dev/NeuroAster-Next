.section .init, "ax"
.global _start
.type _start, @function
_start:
    la sp, __StackTop

    la t0, __data_start__
    la t1, __data_end__
    la t2, __data_load__
1:
    bgeu t0, t1, 2f
    lw t3, 0(t2)
    sw t3, 0(t0)
    addi t0, t0, 4
    addi t2, t2, 4
    j 1b
2:
    la t0, __bss_start__
    la t1, __bss_end__
3:
    bgeu t0, t1, 4f
    sw zero, 0(t0)
    addi t0, t0, 4
    j 3b
4:
    call main
5:
    j 5b
